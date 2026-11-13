//! Deterministic Suwalki/Baltic theater Order-of-Battle seed for `GatewayAppState::default()`.
//! Ensures live C4ISR demonstrations adjudicate real multi-faction C-BML maneuver and Hughes salvo
//! engagements while preserving `SL-13` byte-level ground-truth non-leakage across non-White-Cell roles.

use crate::{GatewayAppState, PerceptualTrackInput};
use sim_core::{
    DeterministicWorldEcs, SalvoWeaponProfile, SimulationScaleTier, UnitEcsComponent, UnitInitSpec,
};
use sim_geodesy::{EcefVec3, Wgs84Coord};
use std::sync::Arc;
use tokio::sync::RwLock;

/// Ground-truth latitude of Red vanguard company `#7001` (distinct from noisy sensor estimate).
pub const RED_VANGUARD_TRUTH_LAT: f64 = 54.198_512_34;
/// Ground-truth longitude of Red vanguard company `#7001` (distinct from noisy sensor estimate).
pub const RED_VANGUARD_TRUTH_LON: f64 = 22.912_456_78;
/// Ground-truth latitude of Red 2nd Motor Rifle Regiment `#201`.
pub const RED_REGT_TRUTH_LAT: f64 = 54.688_012_34;
/// Ground-truth longitude of Red 2nd Motor Rifle Regiment `#201`.
pub const RED_REGT_TRUTH_LON: f64 = 20.612_056_78;

fn coord(lat_deg: f64, lon_deg: f64, alt_m: f64) -> Wgs84Coord {
    Wgs84Coord::new(lat_deg, lon_deg, alt_m).expect("valid seeded theater WGS-84 coordinate")
}

/// Builds the canonical `cloud-theater-01` gateway state with 6 multi-domain units and 4 sensor tracks.
pub fn build_seeded_theater_state() -> GatewayAppState {
    let mut world = DeterministicWorldEcs::new("cloud-theater-01", 0xABCD_1234_5678_90EF);

    world.register_weapon_profile(SalvoWeaponProfile {
        munition_sku_id: "SKU-120MM-APFSDS".to_string(),
        max_range_m: 6_000.0,
        base_pk: 0.72,
        defender_intercept_pk: 0.10,
        defender_intercepts_per_hull: 1,
        suppression_per_leaker: 0.09,
    });
    world.register_weapon_profile(SalvoWeaponProfile {
        munition_sku_id: "SKU-152MM-KRASNOPOL".to_string(),
        max_range_m: 260_000.0,
        base_pk: 0.62,
        defender_intercept_pk: 0.22,
        defender_intercepts_per_hull: 1,
        suppression_per_leaker: 0.08,
    });
    world.register_weapon_profile(SalvoWeaponProfile {
        munition_sku_id: "SKU-AIM120D".to_string(),
        max_range_m: 140_000.0,
        base_pk: 0.78,
        defender_intercept_pk: 0.25,
        defender_intercepts_per_hull: 1,
        suppression_per_leaker: 0.12,
    });

    world.register_unit(
        UnitEcsComponent::new(UnitInitSpec {
            entity_id: 101,
            faction_id: 1,
            sidc_2525e: "10031000161211000000".to_string(),
            position: coord(54.1824, 22.8912, 148.0),
            readiness_pct: 0.96,
            cohesion_pct: 0.94,
            fuel_kg: 52_000.0,
            hull_count: 44,
            munition_rounds: 1_760,
        })
        .with_scale_tier(SimulationScaleTier::Operational),
    );
    world.register_unit(
        UnitEcsComponent::new(UnitInitSpec {
            entity_id: 102,
            faction_id: 1,
            sidc_2525e: "10030100151101000000".to_string(),
            position: coord(54.3410, 22.6150, 7_850.0),
            readiness_pct: 0.98,
            cohesion_pct: 0.97,
            fuel_kg: 14_000.0,
            hull_count: 4,
            munition_rounds: 24,
        })
        .with_scale_tier(SimulationScaleTier::Tactical),
    );
    world.register_unit(
        UnitEcsComponent::new(UnitInitSpec {
            entity_id: 401,
            faction_id: 1,
            sidc_2525e: "10030500251100000000".to_string(),
            position: coord(54.9000, 21.3000, 515_000.0),
            readiness_pct: 0.99,
            cohesion_pct: 0.99,
            fuel_kg: 420.0,
            hull_count: 1,
            munition_rounds: 0,
        })
        .with_scale_tier(SimulationScaleTier::Strategic),
    );
    world.register_unit(
        UnitEcsComponent::new(UnitInitSpec {
            entity_id: 7001,
            faction_id: 2,
            sidc_2525e: "10061000151211000000".to_string(),
            position: coord(RED_VANGUARD_TRUTH_LAT, RED_VANGUARD_TRUTH_LON, 152.5),
            readiness_pct: 0.91,
            cohesion_pct: 0.89,
            fuel_kg: 18_500.0,
            hull_count: 14,
            munition_rounds: 560,
        })
        .with_scale_tier(SimulationScaleTier::Tactical),
    );
    world.register_unit(
        UnitEcsComponent::new(UnitInitSpec {
            entity_id: 201,
            faction_id: 2,
            sidc_2525e: "10061000171210000000".to_string(),
            position: coord(RED_REGT_TRUTH_LAT, RED_REGT_TRUTH_LON, 52.0),
            readiness_pct: 0.93,
            cohesion_pct: 0.90,
            fuel_kg: 110_000.0,
            hull_count: 92,
            munition_rounds: 3_600,
        })
        .with_scale_tier(SimulationScaleTier::Operational),
    );
    world.register_unit(
        UnitEcsComponent::new(UnitInitSpec {
            entity_id: 301,
            faction_id: 3,
            sidc_2525e: "10043000181200000000".to_string(),
            position: coord(55.4100, 18.9200, 0.0),
            readiness_pct: 0.95,
            cohesion_pct: 0.95,
            fuel_kg: 85_000.0,
            hull_count: 6,
            munition_rounds: 0,
        })
        .with_scale_tier(SimulationScaleTier::Strategic),
    );

    let tracks = vec![
        PerceptualTrackInput {
            track_id: 7001,
            observer_faction_id: 1,
            suspected_sidc_2525e: "10061000151211000000".to_string(),
            classification_confidence: 0.68,
            estimated_pos: coord(54.2010, 22.9160, 150.0),
            semi_major_m: 420.0,
            semi_minor_m: 210.0,
            orientation_deg: 38.0,
            estimated_vel_mps: EcefVec3::ZERO,
            last_detected_tick: 0,
            sensor_modality_mask: 3,
        },
        PerceptualTrackInput {
            track_id: 7002,
            observer_faction_id: 1,
            suspected_sidc_2525e: "10013500001100000000".to_string(),
            classification_confidence: 0.54,
            estimated_pos: coord(55.1205, 19.4420, -65.0),
            semi_major_m: 950.0,
            semi_minor_m: 540.0,
            orientation_deg: 115.0,
            estimated_vel_mps: EcefVec3::ZERO,
            last_detected_tick: 0,
            sensor_modality_mask: 8,
        },
        PerceptualTrackInput {
            track_id: 8001,
            observer_faction_id: 2,
            suspected_sidc_2525e: "10031000161211000000".to_string(),
            classification_confidence: 0.71,
            estimated_pos: coord(54.1800, 22.8880, 145.0),
            semi_major_m: 510.0,
            semi_minor_m: 260.0,
            orientation_deg: 215.0,
            estimated_vel_mps: EcefVec3::ZERO,
            last_detected_tick: 0,
            sensor_modality_mask: 2,
        },
        PerceptualTrackInput {
            track_id: 9001,
            observer_faction_id: 3,
            suspected_sidc_2525e: "10043000181200000000".to_string(),
            classification_confidence: 0.92,
            estimated_pos: coord(55.4120, 18.9250, 0.0),
            semi_major_m: 65.0,
            semi_minor_m: 40.0,
            orientation_deg: 90.0,
            estimated_vel_mps: EcefVec3::ZERO,
            last_detected_tick: 0,
            sensor_modality_mask: 1,
        },
    ];

    GatewayAppState {
        world: Arc::new(RwLock::new(world)),
        tracks: Arc::new(RwLock::new(tracks)),
        meta: Arc::new(RwLock::new(
            crate::wargame_types::TheaterRuntimeState::default(),
        )),
        coalition: Arc::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        api::{ApiSuccessEnvelope, OrderAdjudicatedData},
        build_gateway_router, serialize_world_state_frame_for_role, SessionRole,
    };
    use polemos_schemas::wire;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    fn has_bytes(haystack: &[u8], needle: &[u8]) -> bool {
        haystack.windows(needle.len()).any(|w| w == needle)
    }

    #[tokio::test]
    async fn seeded_theater_enforces_byte_level_fow_and_exposes_six_white_cell_units() {
        let state = GatewayAppState::default();
        let world = state.world.read().await;
        let tracks = state.tracks.read().await;

        for role in [
            SessionRole::BlueCommand,
            SessionRole::RedCommand,
            SessionRole::GreenNeutral,
        ] {
            let bytes = serialize_world_state_frame_for_role(&world, &tracks, role);
            let frame = wire::root_as_world_state_frame(&bytes).unwrap();
            assert!(frame.truth_entities().is_none());
            assert!(!has_bytes(&bytes, &RED_VANGUARD_TRUTH_LAT.to_le_bytes()));
            assert!(!has_bytes(&bytes, &RED_REGT_TRUTH_LON.to_le_bytes()));
        }

        let white = serialize_world_state_frame_for_role(
            &world,
            &tracks,
            SessionRole::WhiteCellAdjudicator,
        );
        let wf = wire::root_as_world_state_frame(&white).unwrap();
        assert_eq!(wf.truth_entities().unwrap().len(), 6);
        assert_eq!(wf.perceptual_tracks().unwrap().len(), 4);
    }

    #[tokio::test]
    async fn seeded_theater_adjudicates_live_cbml_salvo_and_maneuver_orders() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, build_gateway_router(GatewayAppState::default()))
                .await
                .unwrap();
        });

        let eng = r#"{"order_id":"ORD-DEMO-1","issuer_id":"BlueCommand-C2","faction_id":1,"target_unit_ids":[101],"issued_tick":0,"c2_channel":"VhfTactical","payload_type":"EngageOrder","payload":{"kind":"EngageOrder","target_track_or_node_id":7001,"munition_sku_id":"SKU-120MM-APFSDS","salvo_count":16,"max_range_m":6000.0}}"#;
        let req = format!(
            "POST /api/v1/orders?role=BlueCommand HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{eng}",
            eng.len()
        );
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream.write_all(req.as_bytes()).await.unwrap();
        let mut raw = String::new();
        stream.read_to_string(&mut raw).await.unwrap();
        let (hdr, body) = raw.split_once("\r\n\r\n").unwrap();
        assert!(hdr.starts_with("HTTP/1.1 200"));
        let env: ApiSuccessEnvelope<OrderAdjudicatedData> = serde_json::from_str(body).unwrap();
        assert_eq!(env.code, "ORDER_ADJUDICATED");
        assert_eq!(env.data.tick_index, 1);
        assert_eq!(env.data.engagements_recorded, 1);
    }
}
