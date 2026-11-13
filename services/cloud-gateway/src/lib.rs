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

pub mod api;
pub mod catalog_provenance_data;
pub mod config;
pub mod cors;
pub mod theater_catalog;
pub mod theater_seed;
pub mod wargame_api;
pub mod wargame_engine;
pub mod wargame_types;
pub mod weapons_catalog;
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
    pub meta: Arc<RwLock<wargame_types::TheaterRuntimeState>>,
}

impl Default for GatewayAppState {
    fn default() -> Self {
        theater_seed::build_seeded_theater_state()
    }
}

impl GatewayAppState {
    /// Initializes a full Joint Multi-Domain theater (`suwalki_baltic`, `taiwan_strait`,
    /// `korean_peninsula`, `eastern_med`) or falls back to `Self::default()` if omitted/legacy.
    pub fn from_theater_or_default(theater_id: Option<&str>) -> Self {
        if let Some(tid) = theater_id
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "legacy")
        {
            if let Some((desc, world, unit_meta)) = theater_catalog::build_joint_theater(tid) {
                let meta = wargame_types::TheaterRuntimeState::from_joint(desc, unit_meta);
                let tracks = wargame_engine::recompute_sensor_fow_tracks(&world, &meta);
                return Self {
                    world: Arc::new(RwLock::new(world)),
                    tracks: Arc::new(RwLock::new(tracks)),
                    meta: Arc::new(RwLock::new(meta)),
                };
            }
        }
        Self::default()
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
        "fow_enforcement": "strict_server_side",
        "wmd_policy": "prohibited_conventional_only"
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

/// Constructs the Axum router exposing `/healthz`, `/ws/sim/:run_id`, and `/api/v1/*`.
pub fn build_gateway_router(state: GatewayAppState) -> Router {
    Router::new()
        .route("/healthz", get(healthz_handler))
        .route("/ws/sim/:run_id", get(ws_sim_handler))
        .merge(api::build_api_router())
        .with_state(state)
        .layer(axum::middleware::from_fn(api::local_cors_middleware))
}
