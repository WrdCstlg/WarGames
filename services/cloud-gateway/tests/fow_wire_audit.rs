#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Perceptual Fog-of-War (`SL-13`) FlatBuffers wire serialization & fail-closed RBAC audit suite.

use axum::http::StatusCode;
use cloud_gateway::{
    serialize_world_state_frame_for_role, PerceptualTrackInput, SessionRole, WsSessionQuery,
};
use polemos_schemas::wire;
use sim_core::{DeterministicWorldEcs, SimulationScaleTier, UnitEcsComponent, UnitInitSpec};
use sim_geodesy::{EcefVec3, Wgs84Coord};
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
    let white_bytes =
        serialize_world_state_frame_for_role(&world, &tracks, SessionRole::WhiteCellAdjudicator);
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

    let blue_bytes = serialize_world_state_frame_for_role(&world, &[], SessionRole::BlueCommand);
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
