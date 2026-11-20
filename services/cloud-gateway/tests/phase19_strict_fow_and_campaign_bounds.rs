#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 19 (`D-042`) Verification Suite for `OBS-16-1`, `OBS-16-5`, `OBS-16-7` & `OBS-16-8`.

use cloud_gateway::{
    api::ApiSuccessEnvelope,
    build_gateway_router,
    campaign_stepper::{
        execute_campaign_steps, init_coalition_runtime_meta, plan_single_faction_c2,
        StepExecutionParams,
    },
    live_outcome::{compute_live_outcome_summary, SimulatedOutcomeRegime},
    theater_catalog::{TheaterDescriptorDto, UnitDoctrineMeta},
    wargame_types::{CopResponseData, TheaterRuntimeState},
    GatewayAppState, PerceptualTrackInput, SessionRole,
};
use indexmap::IndexMap;
use polemos_schemas::{AggregateEquipmentClass, DeterrencePostureKind, TheaterEngagementPosture};
use sim_analytics::{SideAnalyticalInputs, TriBand};
use sim_core::{DeterministicWorldEcs, SimulationScaleTier, UnitEcsComponent, UnitInitSpec};
use sim_geodesy::{EcefVec3, Wgs84Coord};
use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

fn sample_desc() -> TheaterDescriptorDto {
    TheaterDescriptorDto {
        id: "test_phase19".to_string(),
        name: "Phase 19 Test Theater".to_string(),
        subtitle: "Phase 19 invariant verification theater".to_string(),
        macro_region: "Europe".to_string(),
        center_lat: 54.0,
        center_lon: 22.0,
        default_zoom: 6,
        bases: vec![],
    }
}

fn mk_unit(
    id: u64,
    fac: u16,
    eq: AggregateEquipmentClass,
    sidc: &str,
    lat: f64,
    lon: f64,
    hulls: u32,
) -> (UnitEcsComponent, UnitDoctrineMeta) {
    let u = UnitEcsComponent::new(UnitInitSpec {
        entity_id: id,
        faction_id: fac,
        sidc_2525e: sidc.to_string(),
        position: Wgs84Coord::new(lat, lon, 80.0).expect("coord"),
        readiness_pct: 0.94,
        cohesion_pct: 0.94,
        fuel_kg: 12_000.0,
        hull_count: hulls,
        munition_rounds: 120,
    })
    .with_scale_tier(SimulationScaleTier::Operational)
    .with_equipment_class(eq);
    let m = UnitDoctrineMeta {
        entity_id: id,
        faction_id: fac,
        callsign: format!("U-{id}"),
        branch: "Armor".to_string(),
        platform: "Test".to_string(),
        domain: "Land".to_string(),
        max_speed_mps: 15.0,
        sensor_range_km: 40.0,
        primary_sku: "SKU-120MM-APFSDS".to_string(),
        secondary_sku: "SKU-FGM148-JAVELIN".to_string(),
        initial_hulls: hulls,
    };
    (u, m)
}

async fn spawn_gateway(state: GatewayAppState) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        let _ = axum::serve(listener, build_gateway_router(state)).await;
    });
    addr
}

async fn http_req(addr: SocketAddr, method_path: &str, body: &str) -> (u16, String) {
    let req = format!(
        "{method_path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut s = TcpStream::connect(addr).await.expect("connect");
    s.write_all(req.as_bytes()).await.expect("write");
    let mut raw = String::new();
    s.read_to_string(&mut raw).await.expect("read");
    let (hdr, resp_body) = raw.split_once("\r\n\r\n").expect("split");
    let code = hdr
        .split_whitespace()
        .nth(1)
        .expect("code")
        .parse::<u16>()
        .expect("u16");
    (code, resp_body.to_string())
}

#[tokio::test]
async fn test_obs16_8_strict_sl13_redacts_enemy_nuclear_standoff_from_faction_cells() {
    use AggregateEquipmentClass as E;
    let mut world = DeterministicWorldEcs::new("obs16-8-fow", 19_008);
    let mut unit_meta = IndexMap::new();

    // Side A intact (20/20 hulls, loss_ratio = 0.0 < 0.45 threshold)
    let (ua, ma) = mk_unit(
        101,
        1,
        E::MainBattleTank,
        "10031000161211000000",
        54.0,
        21.5,
        20,
    );
    world.register_unit(ua);
    unit_meta.insert(101, ma);

    // Side B severely attrited (8 surviving out of 20 initial -> loss_ratio = 0.60 >= 0.25 threshold)
    let (ub, mut mb) = mk_unit(
        201,
        2,
        E::MainBattleTank,
        "10061000161211000000",
        54.0,
        22.5,
        8,
    );
    mb.initial_hulls = 20;
    world.register_unit(ub);
    unit_meta.insert(201, mb);

    let mut meta = TheaterRuntimeState::from_joint(sample_desc(), unit_meta);
    meta.side_a_nuclear_backed = true;
    meta.side_b_nuclear_backed = true;
    meta.side_a_existential_threshold = 0.45;
    meta.side_b_existential_threshold = 0.25;
    world.step_tick_with_dt(300.0);

    // Direct unit check
    let wc = compute_live_outcome_summary(&world, &meta, SessionRole::WhiteCellAdjudicator);
    assert!(wc.existential_standoff_triggered);
    assert_eq!(
        wc.simulated_outcome_regime,
        SimulatedOutcomeRegime::ExistentialDeterrenceStandoff
    );
    assert!(wc.side_b.nuclear_backed && wc.side_b.existential_threshold > 0.20);

    let blue = compute_live_outcome_summary(&world, &meta, SessionRole::BlueCommand);
    assert!(
        !blue.existential_standoff_triggered,
        "Strict SL-13: BlueCommand must NOT infer enemy threshold crossing when Side A is intact"
    );
    assert_eq!(
        blue.simulated_outcome_regime,
        SimulatedOutcomeRegime::InProgress
    );
    assert!(!blue.side_b.nuclear_backed);
    assert!(blue.side_b.existential_threshold.abs() < 1e-9);
    assert!(blue.escalation_shadow_index.abs() < 1e-9);

    let red = compute_live_outcome_summary(&world, &meta, SessionRole::RedCommand);
    assert!(
        red.existential_standoff_triggered,
        "RedCommand knows its own losses crossed its own threshold"
    );
    assert_eq!(
        red.simulated_outcome_regime,
        SimulatedOutcomeRegime::ExistentialDeterrenceStandoff
    );
    assert!(!red.side_a.nuclear_backed);
    assert!(red.side_a.existential_threshold.abs() < 1e-9);

    // End-to-end HTTP check on GET /api/v1/cop and POST /api/v1/step
    let state = GatewayAppState::default();
    *state.world.write().await = world;
    *state.meta.write().await = meta;
    let addr = spawn_gateway(state).await;

    let (code, body) = http_req(addr, "GET /api/v1/cop?role=BlueCommand", "").await;
    assert_eq!(code, 200);
    let cop: ApiSuccessEnvelope<CopResponseData> = serde_json::from_str(&body).unwrap();
    let lo = cop.data.live_outcome.expect("blue live_outcome");
    assert!(!lo.existential_standoff_triggered);
    assert_eq!(
        lo.simulated_outcome_regime,
        SimulatedOutcomeRegime::InProgress
    );
    assert!(!lo.side_b.nuclear_backed);
    assert!(lo.side_b.existential_threshold.abs() < 1e-9);

    let (scode, sbody) = http_req(
        addr,
        "POST /api/v1/step?role=BlueCommand",
        r#"{"dt_s":30.0,"steps":1,"ai_opponent":false}"#,
    )
    .await;
    assert_eq!(scode, 200);
    let sval: serde_json::Value = serde_json::from_str(&sbody).unwrap();
    assert_eq!(
        sval["data"]["live_outcome"]["existential_standoff_triggered"],
        serde_json::json!(false)
    );
    assert_eq!(
        sval["data"]["live_outcome"]["side_b"]["nuclear_backed"],
        serde_json::json!(false)
    );
}

#[test]
fn test_obs16_1_and_obs16_5_campaign_stepper_honors_over_240_steps_and_18_defending_ratio() {
    let mut world = DeterministicWorldEcs::new("obs16-1-steps", 19_001);
    let mut meta = TheaterRuntimeState::from_joint(sample_desc(), IndexMap::new());
    let mut tracks = Vec::new();
    execute_campaign_steps(
        &mut world,
        &mut tracks,
        &mut meta,
        &StepExecutionParams {
            dt_s: 300.0,
            steps: 260,
            ai_opponent: false,
            auto_adaptive: false,
            ai_factions: vec![],
        },
    );
    assert_eq!(
        world.tick_index(),
        260,
        "execute_campaign_steps must honor campaign_ticks > 240 up to 2,000"
    );

    let mk_in = |pwr: f64| SideAnalyticalInputs {
        side_id: "s".to_string(),
        committed_combat_power: TriBand {
            low: pwr * 0.9,
            mode: pwr,
            high: pwr * 1.1,
        },
        readiness: TriBand {
            low: 0.85,
            mode: 0.92,
            high: 0.98,
        },
        salvo_pk: TriBand {
            low: 0.45,
            mode: 0.55,
            high: 0.65,
        },
        interoperability: TriBand {
            low: 0.85,
            mode: 0.92,
            high: 0.98,
        },
        will_to_fight_breakpoint: TriBand {
            low: 0.30,
            mode: 0.38,
            high: 0.48,
        },
        existential_threat_threshold: TriBand {
            low: 0.40,
            mode: 0.50,
            high: 0.60,
        },
        deterrence_posture: DeterrencePostureKind::ConventionalOnly,
        enable_extended_umbrella: false,
    };
    let meta_17 = init_coalition_runtime_meta(
        &world,
        sample_desc(),
        IndexMap::new(),
        TheaterEngagementPosture::CoreSecurityCompetition,
        &mk_in(100.0),
        &mk_in(170.0),
    );
    assert!(
        !meta_17.side_a_is_defending,
        "1.7:1 must NOT trigger defending flag below 1.8:1"
    );
    let meta_185 = init_coalition_runtime_meta(
        &world,
        sample_desc(),
        IndexMap::new(),
        TheaterEngagementPosture::CoreSecurityCompetition,
        &mk_in(100.0),
        &mk_in(185.0),
    );
    assert!(
        meta_185.side_a_is_defending,
        "1.85:1 must trigger defending flag at or above 1.8:1"
    );
}

#[test]
fn test_obs16_7_doctrine_bridge_estimates_enemy_power_strictly_from_perceptual_tracks() {
    use AggregateEquipmentClass as E;
    let mut world = DeterministicWorldEcs::new("obs16-7-fow-power", 19_007);
    let mut unit_meta = IndexMap::new();
    let (u1, m1) = mk_unit(
        101,
        1,
        E::MultiroleFighter,
        "10030100151101000000",
        54.0,
        21.5,
        10,
    );
    world.register_unit(u1);
    unit_meta.insert(101, m1);

    // Massive hidden enemy force in unit_meta that Side A has NOT detected on sensors
    for i in 0..8_u64 {
        let (ue, me) = mk_unit(
            200 + i,
            2,
            E::AircraftCarrier,
            "10063000151201000000",
            54.2,
            22.5,
            20,
        );
        world.register_unit(ue);
        unit_meta.insert(200 + i, me);
    }
    let meta = TheaterRuntimeState::from_joint(sample_desc(), unit_meta);

    // With zero SL-13 tracks, Side A must NOT peek at opposing unit_meta to switch to DefenseInDepthDenial
    let (doc_blind, _, _, _) = plan_single_faction_c2(&world, &meta, &[], 1, 1);
    assert_eq!(
        doc_blind, "JointMultiDomainShaping",
        "planner must ignore undetected enemy unit_meta and use SL-13 tracks only"
    );

    // Once Side A sensors detect overwhelming enemy tracks, planner dynamically adapts to DefenseInDepthDenial
    let tracks: Vec<PerceptualTrackInput> = (0..10_u64)
        .map(|i| PerceptualTrackInput {
            track_id: 200 + i,
            observer_faction_id: 1,
            suspected_sidc_2525e: "10060100181101000000".to_string(),
            classification_confidence: 0.85,
            estimated_pos: Wgs84Coord::new(54.2, 22.5, 8_500.0).expect("pos"),
            semi_major_m: 350.0,
            semi_minor_m: 200.0,
            orientation_deg: 0.0,
            estimated_vel_mps: EcefVec3::ZERO,
            last_detected_tick: 1,
            sensor_modality_mask: 4,
        })
        .collect();
    let (doc_spotted, _, _, _) = plan_single_faction_c2(&world, &meta, &tracks, 1, 2);
    assert_eq!(
        doc_spotted, "DefenseInDepthDenial",
        "overwhelming observed SL-13 enemy tracks must trigger DefenseInDepthDenial"
    );
}
