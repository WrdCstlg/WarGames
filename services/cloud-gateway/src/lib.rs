#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Ring 3 Multiplayer Cloud Gateway (`cloud-gateway`).
//! Enforces server-side RBAC Perceptual Fog-of-War filtering prior to FlatBuffers serialization
//! so non-White-Cell clients never receive `EntityTruthRecord` structs or unspotted enemy coordinates.

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, Query, State,
    },
    http::StatusCode,
    response::IntoResponse,
    routing::get,
    Json, Router,
};
use polemos_schemas::wire;
use serde::{Deserialize, Serialize};
use sim_core::{DeterministicWorldEcs, SimulationScaleTier};
use sim_geodesy::{EcefVec3, Wgs84Coord};
use std::sync::Arc;
use tokio::sync::RwLock;

pub mod config;
pub use config::{execute_local_healthcheck, resolve_gateway_bind_addr, DEFAULT_GATEWAY_BIND};

fn map_wire_scale_tier(tier: SimulationScaleTier) -> wire::ScaleTier {
    match tier {
        SimulationScaleTier::Tactical => wire::ScaleTier::Tactical,
        SimulationScaleTier::Operational => wire::ScaleTier::Operational,
        SimulationScaleTier::Strategic => wire::ScaleTier::Strategic,
    }
}

/// Multiplayer RBAC session role governing perceptual Fog-of-War filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionRole {
    BlueCommand,
    RedCommand,
    GreenNeutral,
    WhiteCellAdjudicator,
}

impl SessionRole {
    /// Returns the numeric faction ID associated with this command role (0 for White Cell).
    pub const fn viewer_faction_id(self) -> u16 {
        match self {
            Self::BlueCommand => 1,
            Self::RedCommand => 2,
            Self::GreenNeutral => 3,
            Self::WhiteCellAdjudicator => 0,
        }
    }

    pub const fn is_white_cell(self) -> bool {
        matches!(self, Self::WhiteCellAdjudicator)
    }
}

/// Sensor-derived contact track eligible for transmission to an observing faction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PerceptualTrackInput {
    pub track_id: u64,
    pub observer_faction_id: u16,
    pub suspected_sidc_2525e: String,
    pub classification_confidence: f32,
    pub estimated_pos: Wgs84Coord,
    pub semi_major_m: f32,
    pub semi_minor_m: f32,
    pub orientation_deg: f32,
    pub estimated_vel_mps: EcefVec3,
    pub last_detected_tick: u64,
    pub sensor_modality_mask: u32,
}

/// Serializes a `WorldStateFrame` FlatBuffers binary payload gated by `SessionRole`.
/// Whenever `role != SessionRole::WhiteCellAdjudicator`, `filter_mode` is forced to
/// `FactionSensorFiltered` and `truth_entities` is completely omitted at serialization time.
pub fn serialize_world_state_frame_for_role(
    world: &DeterministicWorldEcs,
    tracks: &[PerceptualTrackInput],
    role: SessionRole,
) -> Vec<u8> {
    let mut fbb = flatbuffers::FlatBufferBuilder::with_capacity(1024);
    let run_id_off = fbb.create_string(world.run_id());
    let state_digest = world.compute_state_sha256();
    let hash_struct = wire::Sha256Digest(state_digest);

    let (filter_mode, truth_entities_off) = if role.is_white_cell() {
        let mut truth_offsets = Vec::new();
        for (_, unit) in world.iter_units() {
            if unit.is_disaggregated_container() {
                continue;
            }
            let sidc_off = fbb.create_string(unit.sidc_2525e());
            let pos = unit.position();
            let vel = unit.velocity_ecef();
            let pos_struct = wire::GeoCoordWgs84::new(pos.lat_deg, pos.lon_deg, pos.alt_m);
            let vel_struct = wire::Vec3Ecef::new(vel.x_m, vel.y_m, vel.z_m);

            let rec = wire::EntityTruthRecord::create(
                &mut fbb,
                &wire::EntityTruthRecordArgs {
                    entity_id: unit.entity_id(),
                    faction_id: unit.faction_id(),
                    sidc_2525e: Some(sidc_off),
                    scale_tier: map_wire_scale_tier(unit.scale_tier()),
                    pos_wgs84: Some(&pos_struct),
                    vel_mps: Some(&vel_struct),
                    readiness_pct: unit.readiness_pct(),
                    cohesion_pct: unit.cohesion_pct(),
                    fuel_kg: unit.fuel_kg(),
                    suppression_pct: unit.suppression_pct(),
                    parent_formation_id: unit.parent_formation_id(),
                },
            );
            truth_offsets.push(rec);
        }
        let vec_off = fbb.create_vector(&truth_offsets);
        (
            wire::PerceptualFilterMode::WhiteCellGroundTruth,
            Some(vec_off),
        )
    } else {
        // Strict Security Invariant: Non-White-Cell roles NEVER serialize `truth_entities`
        (wire::PerceptualFilterMode::FactionSensorFiltered, None)
    };

    let viewer_faction = role.viewer_faction_id();
    let mut track_offsets = Vec::new();
    for trk in tracks {
        if !role.is_white_cell() && trk.observer_faction_id != viewer_faction {
            continue;
        }
        let sidc_off = fbb.create_string(&trk.suspected_sidc_2525e);
        let pos_struct = wire::GeoCoordWgs84::new(
            trk.estimated_pos.lat_deg,
            trk.estimated_pos.lon_deg,
            trk.estimated_pos.alt_m,
        );
        let unc_struct =
            wire::UncertaintyEllipse::new(trk.semi_major_m, trk.semi_minor_m, trk.orientation_deg);
        let vel_struct = wire::Vec3Ecef::new(
            trk.estimated_vel_mps.x_m,
            trk.estimated_vel_mps.y_m,
            trk.estimated_vel_mps.z_m,
        );
        let trk_rec = wire::PerceptualTrackRecord::create(
            &mut fbb,
            &wire::PerceptualTrackRecordArgs {
                track_id: trk.track_id,
                observer_faction_id: trk.observer_faction_id,
                suspected_sidc_2525e: Some(sidc_off),
                classification_confidence: trk.classification_confidence,
                estimated_pos: Some(&pos_struct),
                pos_uncertainty: Some(&unc_struct),
                estimated_vel_mps: Some(&vel_struct),
                last_detected_tick: trk.last_detected_tick,
                sensor_modality_mask: trk.sensor_modality_mask,
            },
        );
        track_offsets.push(trk_rec);
    }
    let tracks_off = fbb.create_vector(&track_offsets);

    let frame = wire::WorldStateFrame::create(
        &mut fbb,
        &wire::WorldStateFrameArgs {
            run_id: Some(run_id_off),
            tick_index: world.tick_index(),
            sim_epoch_ms: 1_762_780_000_000,
            scale_tier: wire::ScaleTier::Tactical,
            filter_mode,
            viewer_faction_id: viewer_faction,
            state_hash: Some(&hash_struct),
            truth_entities: truth_entities_off,
            perceptual_tracks: Some(tracks_off),
            salvos: None,
            supply_deltas: None,
            strategic_nodes: None,
        },
    );

    wire::finish_world_state_frame_buffer(&mut fbb, frame);
    fbb.finished_data().to_vec()
}

/// Shared state for the Cloud Gateway HTTP/WebSocket service.
#[derive(Debug, Clone)]
pub struct GatewayAppState {
    pub world: Arc<RwLock<DeterministicWorldEcs>>,
    pub tracks: Arc<RwLock<Vec<PerceptualTrackInput>>>,
}

impl Default for GatewayAppState {
    fn default() -> Self {
        Self {
            world: Arc::new(RwLock::new(DeterministicWorldEcs::new(
                "cloud-theater-01",
                0xABCD_1234_5678_90EF,
            ))),
            tracks: Arc::new(RwLock::new(Vec::new())),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct WsSessionQuery {
    pub role: Option<String>,
}

impl WsSessionQuery {
    /// Parses an explicit RBAC `SessionRole` and fails closed (`400 Bad Request`) if missing or unrecognized.
    pub fn parse_role(&self) -> Result<SessionRole, StatusCode> {
        match self.role.as_deref() {
            Some("BlueCommand") => Ok(SessionRole::BlueCommand),
            Some("WhiteCellAdjudicator") => Ok(SessionRole::WhiteCellAdjudicator),
            Some("RedCommand") => Ok(SessionRole::RedCommand),
            Some("GreenNeutral") => Ok(SessionRole::GreenNeutral),
            _ => Err(StatusCode::BAD_REQUEST),
        }
    }
}

async fn healthz_handler() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "service": "polemos-cloud-gateway",
        "fow_enforcement": "strict_server_side"
    }))
}

async fn ws_sim_handler(
    Path(_run_id): Path<String>,
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
    ws: WebSocketUpgrade,
) -> axum::response::Response {
    let role = match query.parse_role() {
        Ok(role) => role,
        Err(status) => {
            return (status, "Missing or unrecognized RBAC session role").into_response();
        }
    };
    ws.on_upgrade(move |socket| handle_ws_session(socket, state, role))
}

async fn handle_ws_session(mut socket: WebSocket, state: GatewayAppState, role: SessionRole) {
    let payload = {
        let world = state.world.read().await;
        let tracks = state.tracks.read().await;
        serialize_world_state_frame_for_role(&world, &tracks, role)
    };
    let _ = socket.send(Message::Binary(payload)).await;
}

/// Constructs the Axum router exposing `/healthz` and `/ws/sim/:run_id`.
pub fn build_gateway_router(state: GatewayAppState) -> Router {
    Router::new()
        .route("/healthz", get(healthz_handler))
        .route("/ws/sim/:run_id", get(ws_sim_handler))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{UnitEcsComponent, UnitInitSpec};
    use sim_invariants::MorsConservationVerifier;

    fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
        haystack
            .windows(needle.len())
            .any(|window| window == needle)
    }

    #[test]
    fn blue_command_serializer_strips_truth_entities_and_raw_red_coordinates_at_byte_level() {
        let mut world = DeterministicWorldEcs::new("fow-audit-run", 42);
        let hidden_red_lat = 54.71042134f64;
        let hidden_red_lon = 20.51013789f64;
        let hidden_red_alt = 41.25f64;

        let red_pos =
            Wgs84Coord::new(hidden_red_lat, hidden_red_lon, hidden_red_alt).expect("valid red pos");
        world.register_unit(UnitEcsComponent::new(UnitInitSpec {
            entity_id: 9999,
            faction_id: 2, // Red Faction
            sidc_2525e: "10061000161211000000".to_string(),
            position: red_pos,
            readiness_pct: 0.95,
            cohesion_pct: 0.90,
            fuel_kg: 1800.0,
            hull_count: 10,
            munition_rounds: 400,
        }));

        let blue_track_pos = Wgs84Coord::new(54.5000, 20.2000, 15.0).expect("valid track pos");
        let tracks = vec![PerceptualTrackInput {
            track_id: 7001,
            observer_faction_id: 1, // Observed by Blue
            suspected_sidc_2525e: "10061000000000000000".to_string(),
            classification_confidence: 0.65,
            estimated_pos: blue_track_pos,
            semi_major_m: 450.0,
            semi_minor_m: 220.0,
            orientation_deg: 35.0,
            estimated_vel_mps: EcefVec3::ZERO,
            last_detected_tick: 12,
            sensor_modality_mask: 1,
        }];

        // 1. Serialize for BlueCommand
        let blue_bytes =
            serialize_world_state_frame_for_role(&world, &tracks, SessionRole::BlueCommand);
        let blue_frame =
            wire::root_as_world_state_frame(&blue_bytes).expect("valid Blue WorldStateFrame");

        assert_eq!(
            blue_frame.filter_mode(),
            wire::PerceptualFilterMode::FactionSensorFiltered
        );
        assert!(
            blue_frame.truth_entities().is_none(),
            "truth_entities vector must be completely absent for BlueCommand"
        );
        assert_eq!(blue_frame.perceptual_tracks().unwrap().len(), 1);
        assert_eq!(
            blue_frame.perceptual_tracks().unwrap().get(0).track_id(),
            7001
        );

        // Verify raw Red coordinates do not exist anywhere in the serialized byte buffer
        let red_lat_bytes = hidden_red_lat.to_le_bytes();
        let red_lon_bytes = hidden_red_lon.to_le_bytes();
        assert!(
            !contains_subslice(&blue_bytes, &red_lat_bytes),
            "raw Red latitude leaked in BlueCommand FlatBuffers bytes"
        );
        assert!(
            !contains_subslice(&blue_bytes, &red_lon_bytes),
            "raw Red longitude leaked in BlueCommand FlatBuffers bytes"
        );

        // 2. Serialize for WhiteCellAdjudicator and confirm ground truth IS present there
        let white_bytes = serialize_world_state_frame_for_role(
            &world,
            &tracks,
            SessionRole::WhiteCellAdjudicator,
        );
        let white_frame =
            wire::root_as_world_state_frame(&white_bytes).expect("valid WhiteCell WorldStateFrame");
        assert_eq!(
            white_frame.filter_mode(),
            wire::PerceptualFilterMode::WhiteCellGroundTruth
        );
        assert_eq!(white_frame.truth_entities().unwrap().len(), 1);
        assert!(contains_subslice(&white_bytes, &red_lat_bytes));
    }

    #[test]
    fn ws_session_query_fails_closed_on_missing_or_unknown_role() {
        assert_eq!(
            WsSessionQuery {
                role: Some("BlueCommand".to_string())
            }
            .parse_role(),
            Ok(SessionRole::BlueCommand)
        );
        assert_eq!(
            WsSessionQuery {
                role: Some("WhiteCellAdjudicator".to_string())
            }
            .parse_role(),
            Ok(SessionRole::WhiteCellAdjudicator)
        );
        assert_eq!(
            WsSessionQuery { role: None }.parse_role(),
            Err(StatusCode::BAD_REQUEST)
        );
        assert_eq!(
            WsSessionQuery {
                role: Some("AdminRoot".to_string())
            }
            .parse_role(),
            Err(StatusCode::BAD_REQUEST)
        );
    }

    #[test]
    fn disaggregated_red_subformations_never_leak_into_blue_command_frame_while_white_cell_sees_active_children(
    ) {
        let mut world = DeterministicWorldEcs::new("fow-multiscale-run", 0x9988_7766_5544_3322);
        let red_bn_pos = Wgs84Coord::new(54.812_345_67, 21.134_567_89, 68.0).unwrap();
        let red_bn = UnitEcsComponent::new(UnitInitSpec {
            entity_id: 8000,
            faction_id: 2,
            sidc_2525e: "10061000161211000000".to_string(),
            position: red_bn_pos,
            readiness_pct: 0.94,
            cohesion_pct: 0.91,
            fuel_kg: 55_000.0,
            hull_count: 45,
            munition_rounds: 1_765,
        })
        .with_scale_tier(SimulationScaleTier::Operational);
        let parent_snap = red_bn.conserved_mass_snapshot();
        world.register_unit(red_bn);

        let plan = MorsConservationVerifier
            .plan_equal_disaggregation(8000, parent_snap, 4)
            .expect("valid disaggregation plan");
        let child_ids = world
            .disaggregate_formation(8001, 3_500.0, &plan)
            .expect("disaggregate Red battalion into 4 tactical companies");
        assert_eq!(child_ids, vec![8001, 8002, 8003, 8004]);

        let blue_bytes =
            serialize_world_state_frame_for_role(&world, &[], SessionRole::BlueCommand);
        let blue_frame = wire::root_as_world_state_frame(&blue_bytes).unwrap();
        assert!(blue_frame.truth_entities().is_none());
        assert!(!contains_subslice(
            &blue_bytes,
            &red_bn_pos.lat_deg.to_le_bytes()
        ));

        for &cid in &child_ids {
            let cpos = world.get_unit(cid).unwrap().position();
            assert!(
                !contains_subslice(&blue_bytes, &cpos.lat_deg.to_le_bytes()),
                "disaggregated Red child {cid} latitude leaked into BlueCommand frame"
            );
            assert!(
                !contains_subslice(&blue_bytes, &cpos.lon_deg.to_le_bytes()),
                "disaggregated Red child {cid} longitude leaked into BlueCommand frame"
            );
        }

        let white_bytes =
            serialize_world_state_frame_for_role(&world, &[], SessionRole::WhiteCellAdjudicator);
        let white_frame = wire::root_as_world_state_frame(&white_bytes).unwrap();
        let truth = white_frame
            .truth_entities()
            .expect("WhiteCell receives truth");
        assert_eq!(
            truth.len(),
            4,
            "inactive disaggregated parent container 8000 must be excluded while 4 active children appear"
        );
        for idx in 0..truth.len() {
            let rec = truth.get(idx);
            assert_eq!(rec.parent_formation_id(), 8000);
            assert_eq!(rec.scale_tier(), wire::ScaleTier::Tactical);
        }
    }
}
