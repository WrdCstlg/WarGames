#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 16 (`D-035`) Multi-Speed Sub-Stepping, Doctrinal Maneuver & Live Outcome Verification Suite.

use cloud_gateway::{
    api::ApiSuccessEnvelope,
    build_gateway_router,
    coalition_engine::{apply_rflex_adjudication_override, execute_coalition_campaign},
    coalition_types::{LaunchCoalitionScenarioReq, RflexAdjudicationOverrideReq},
    live_outcome::SimulatedOutcomeRegime,
    wargame_types::CopResponseData,
    GatewayAppState,
};
use data_ingest::FrozenForceSnapshot;
use polemos_schemas::{
    AggregateEquipmentClass, CoalitionSideSpec, DataSourceTier, FrontClassCommitment,
    SessionPurposeKind, SourceConfidence, SourcedValue,
};
use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

fn sv(val: f64, lo: f64, hi: f64) -> SourcedValue {
    SourcedValue {
        value: val,
        low: lo,
        high: hi,
        source_id: "SRC-POLEMOS-CAT".to_string(),
        locator: "phase16-multiscale-test".to_string(),
        retrieved_on: "2026-11-14".to_string(),
        confidence: SourceConfidence::Likely,
        tier: DataSourceTier::AnalystAuthored,
        as_of_year: Some(2025),
        notes: None,
    }
}

fn build_side(
    snap: &FrozenForceSnapshot,
    id: &str,
    fac: u16,
    members: &[&str],
    share: f64,
) -> CoalitionSideSpec {
    let classes = [
        AggregateEquipmentClass::MainBattleTank,
        AggregateEquipmentClass::InfantryFightingVehicleApc,
        AggregateEquipmentClass::MotorizedLightInfantry,
        AggregateEquipmentClass::SelfPropelledArtillery,
        AggregateEquipmentClass::MultipleLaunchRocketSystem,
        AggregateEquipmentClass::ShortMediumRangeSam,
        AggregateEquipmentClass::LongRangeSam,
        AggregateEquipmentClass::MultiroleFighter,
        AggregateEquipmentClass::AewAndIsrAircraft,
        AggregateEquipmentClass::TankerTransportAircraft,
        AggregateEquipmentClass::ArmedUcavDroneWing,
        AggregateEquipmentClass::ConventionalTheaterMissileEw,
    ];
    let mut commitments = Vec::new();
    for m in members {
        if let Some(inv) = snap.inventories.get(*m) {
            for e in &inv.entries {
                if classes.contains(&e.equipment_class) {
                    commitments.push(FrontClassCommitment {
                        iso3: (*m).to_string(),
                        front_id: "auto_dyad".to_string(),
                        equipment_class: format!("{:?}", e.equipment_class),
                        committed_share: share,
                    });
                }
            }
        }
    }
    CoalitionSideSpec {
        side_id: id.to_string(),
        name: id.to_string(),
        faction_id: fac,
        lead_nation: members[0].to_string(),
        members: members.iter().map(|s| (*s).to_string()).collect(),
        commitments,
        interoperability_factor: sv(0.90, 0.82, 0.96),
        will_to_fight_breakpoint: sv(0.38, 0.30, 0.48),
    }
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
    let (hdr, resp_body) = raw.split_once("\r\n\r\n").expect("http split");
    let status = hdr
        .split_whitespace()
        .nth(1)
        .expect("status")
        .parse::<u16>()
        .expect("u16");
    (status, resp_body.to_string())
}

async fn run_dyad_multiscale_sequence(
    side_a_iso: &[&str],
    side_b_iso: &[&str],
    share_a: f64,
    share_b: f64,
    seed: u64,
    low_b_existential_thr: Option<f64>,
) -> CopResponseData {
    let state = GatewayAppState::default();
    let snap = {
        let store = state.coalition.read().await;
        store.snapshots.get(&2025).expect("2025 snapshot").clone()
    };
    if let Some(thr) = low_b_existential_thr {
        apply_rflex_adjudication_override(
            &state,
            RflexAdjudicationOverrideReq {
                target_scope: "SIDE_B_EXISTENTIAL_THRESHOLD".to_string(),
                override_value: sv(thr, (thr * 0.8).max(0.02), (thr * 1.2).min(0.95)),
                rationale: "Calibrate acute nuclear threshold for D-019 test".to_string(),
                cbml_order_json: None,
            },
            "WhiteCellAdjudicator",
        )
        .await
        .expect("rflex threshold");
    }

    execute_coalition_campaign(
        &state,
        LaunchCoalitionScenarioReq {
            scenario_id: format!("dyad_{}_{}", side_a_iso[0], side_b_iso[0]),
            name: "Phase 16 Multiscale Dyad".to_string(),
            session_purpose: SessionPurposeKind::SystemExploration,
            theater_ref: "auto_dyad".to_string(),
            as_of_year: Some(2025),
            is_backcast: Some(false),
            historical_comparison_note: None,
            master_seed: seed,
            campaign_ticks: Some(0),
            campaign_horizon_hours: None,
            mc_runs: Some(48),
            enable_extended_umbrella: Some(true),
            sides: vec![
                build_side(&snap, "side_a", 1, side_a_iso, share_a),
                build_side(&snap, "side_b", 2, side_b_iso, share_b),
            ],
            neutrals: vec![],
            tier_a_inventories_json: vec![],
        },
        "WhiteCellAdjudicator",
    )
    .await
    .expect("launch dyad");

    let addr = spawn_gateway(state).await;

    // Verify T+0 initial readiness (`> 0.80`, never spurious `0.01`)
    let (c0_code, c0_body) = http_req(addr, "GET /api/v1/cop?role=WhiteCellAdjudicator", "").await;
    assert_eq!(c0_code, 200);
    let cop0: ApiSuccessEnvelope<CopResponseData> = serde_json::from_str(&c0_body).unwrap();
    let truth0 = cop0.data.truth_units.as_ref().expect("truth_units at T+0");
    assert!(
        truth0
            .iter()
            .filter(|u| u.faction_id == 1 || u.faction_id == 2)
            .all(|u| u.readiness_pct > 0.80 && u.readiness_pct <= 1.0),
        "T+0 supplied combat formations must start with readiness > 0.80"
    );
    let out0 = cop0.data.live_outcome.as_ref().expect("T+0 live_outcome");
    assert!(out0.side_a.mean_readiness_pct > 0.80 && out0.side_b.mean_readiness_pct > 0.80);

    // Multi-hour campaign stepping: four 1800s (2.0 hr) steps + eight Auto-Adaptive steps
    let (s1_code, _) = http_req(
        addr,
        "POST /api/v1/step?role=WhiteCellAdjudicator",
        r#"{"dt_s":1800.0,"steps":4,"ai_opponent":true}"#,
    )
    .await;
    assert_eq!(s1_code, 200);

    let (s2_code, _) = http_req(
        addr,
        "POST /api/v1/step?role=WhiteCellAdjudicator",
        r#"{"dt_s":300.0,"steps":8,"ai_opponent":true,"auto_adaptive":true}"#,
    )
    .await;
    assert_eq!(s2_code, 200);

    // Verify SL-13 redaction on BlueCommand COP
    let (b_code, b_body) = http_req(addr, "GET /api/v1/cop?role=BlueCommand", "").await;
    assert_eq!(b_code, 200);
    assert!(!b_body.contains("truth_units"));
    let blue_cop: ApiSuccessEnvelope<CopResponseData> = serde_json::from_str(&b_body).unwrap();
    let blue_out = blue_cop.data.live_outcome.expect("blue live_outcome");
    assert_eq!(blue_out.side_b.initial_hulls, 0);
    assert_eq!(blue_out.side_b.active_doctrine, "SENSOR_FOW_REDACTED");

    let (wc_code, wc_body) = http_req(addr, "GET /api/v1/cop?role=WhiteCellAdjudicator", "").await;
    assert_eq!(wc_code, 200);
    let wc_cop: ApiSuccessEnvelope<CopResponseData> = serde_json::from_str(&wc_body).unwrap();
    wc_cop.data
}

#[tokio::test]
async fn test_multiscale_substepping_combat_and_outcome_determinism() {
    // 1. Dynamic dyad: USA vs CAN across multi-hour simulated time + bit-exact replay
    let usa_can_1 =
        run_dyad_multiscale_sequence(&["USA"], &["CAN"], 0.35, 0.55, 2026_1601, None).await;
    let usa_can_2 =
        run_dyad_multiscale_sequence(&["USA"], &["CAN"], 0.35, 0.55, 2026_1601, None).await;
    assert_eq!(
        usa_can_1.state_sha256_hex, usa_can_2.state_sha256_hex,
        "USA vs CAN multiscale campaign must produce bit-identical state_sha256_hex across replays"
    );
    assert!(usa_can_1.sim_elapsed_seconds >= 7_400.0);

    let out_uc = usa_can_1
        .live_outcome
        .as_ref()
        .expect("USA-CAN live_outcome");
    assert!(
        out_uc.side_a.nuclear_backed,
        "USA has independent deterrent"
    );
    assert!(
        !out_uc.side_b.nuclear_backed,
        "CAN must not inherit USA extended nuclear umbrella when fighting USA"
    );
    assert!(
        out_uc.side_a.flot_progress_km.abs() > 0.2 || out_uc.side_b.flot_progress_km.abs() > 0.2,
        "opposing forces must execute nonzero geodesic maneuver closure"
    );
    let total_lost_uc = out_uc.side_a.lost_hulls + out_uc.side_b.lost_hulls;
    assert!(
        !usa_can_1.bda_feed.is_empty() && total_lost_uc > 0,
        "multi-hour USA vs CAN campaign must record nonzero valid engagements and hull losses"
    );
    for s in [&out_uc.side_a, &out_uc.side_b] {
        assert_eq!(
            s.initial_hulls,
            s.surviving_hulls + s.lost_hulls,
            "exact hull conservation required per side"
        );
        let branch_init: u32 = s.branches.iter().map(|b| b.initial_hulls).sum();
        let branch_surv: u32 = s.branches.iter().map(|b| b.surviving_hulls).sum();
        let branch_lost: u32 = s.branches.iter().map(|b| b.lost_hulls).sum();
        assert_eq!(branch_init, s.initial_hulls);
        assert_eq!(branch_init, branch_surv + branch_lost);
        if s.surviving_hulls > 0 {
            assert!(
                s.mean_readiness_pct > 0.11 && s.mean_readiness_pct <= 0.99,
                "degraded readiness ({}) must stay coherent and never collapse to spurious 0.01",
                s.mean_readiness_pct
            );
        }
    }

    // 2. Peer nuclear-backed dyad (`IND` vs `PAK`) triggering D-019 ExistentialDeterrenceStandoff + bit-exact replay
    let ind_pak_1 =
        run_dyad_multiscale_sequence(&["IND"], &["PAK"], 0.55, 0.35, 2026_1602, Some(0.03)).await;
    let ind_pak_2 =
        run_dyad_multiscale_sequence(&["IND"], &["PAK"], 0.55, 0.35, 2026_1602, Some(0.03)).await;
    assert_eq!(
        ind_pak_1.state_sha256_hex, ind_pak_2.state_sha256_hex,
        "IND vs PAK multiscale campaign must produce bit-identical state_sha256_hex across replays"
    );
    let out_ip = ind_pak_1
        .live_outcome
        .as_ref()
        .expect("IND-PAK live_outcome");
    assert!(out_ip.side_a.nuclear_backed && out_ip.side_b.nuclear_backed);
    assert_eq!(
        out_ip.side_a.initial_hulls,
        out_ip.side_a.surviving_hulls + out_ip.side_a.lost_hulls
    );
    assert_eq!(
        out_ip.side_b.initial_hulls,
        out_ip.side_b.surviving_hulls + out_ip.side_b.lost_hulls
    );
    assert!(
        out_ip.existential_standoff_triggered
            && out_ip.simulated_outcome_regime
                == SimulatedOutcomeRegime::ExistentialDeterrenceStandoff,
        "D-019 standoff must trigger when nuclear-backed losses (side_b loss_ratio={:.3}) cross threshold ({:.3})",
        out_ip.side_b.loss_ratio,
        out_ip.side_b.existential_threshold
    );
}
