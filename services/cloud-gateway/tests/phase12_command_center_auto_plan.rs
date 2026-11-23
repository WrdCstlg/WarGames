#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 12 Real-Socket Integration Audit (`GW-T18` / `D-031`):
//! 1. Coherent Multi-Axis Auto-Plan Solver (`POST /api/v1/coalitions/auto-plan`) across 171 states,
//!    24 global theaters, `CoreSecurityCompetition` vs `PeripheryExpeditionary` heavy-ground lift caps,
//!    and 4-branch (`GroundForces`, `AirForce`, `NavalForces`, `JointEnablers`) doctrine shares.
//! 2. `T+0` Initial Deployment (`campaign_ticks = 0`) onto the live COP followed by live tick-by-tick
//!    unfolding (`POST /api/v1/step` + `GET /api/v1/cop`) and bit-exact peer replication (`UC-5`).

use cloud_gateway::{
    api::ApiSuccessEnvelope,
    build_gateway_router,
    coalition_types::{CoalitionRunRecord, CountryDetailResponse, LaunchCoalitionScenarioReq},
    replication_api::{ReplicationPackageDto, ReplicationVerifyResp},
    tier_a_and_local_api::{CoherentAutoPlanReq, CoherentAutoPlanResp},
    wargame_types::CopResponseData,
    GatewayAppState,
};
use polemos_schemas::{
    AggregateEquipmentClass, CoalitionSideSpec, FrontClassCommitment, ServiceBranchKind,
    SourceConfidence, SourcedValue, TheaterEngagementPosture,
};
use serde::de::DeserializeOwned;
use serde_json::json;
use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

async fn spawn_server(state: GatewayAppState) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let router = build_gateway_router(state);
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    addr
}

async fn call_json<T: DeserializeOwned>(
    addr: SocketAddr,
    method_path: &str,
    body: Option<serde_json::Value>,
) -> T {
    let payload = body.map_or_else(String::new, |v| v.to_string());
    let req = format!(
        "{method_path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
        payload.len()
    );
    let mut s = TcpStream::connect(addr).await.expect("connect socket");
    s.write_all(req.as_bytes()).await.expect("write req");
    let mut raw = String::new();
    s.read_to_string(&mut raw).await.expect("read resp");
    let (hdr, resp_body) = raw.split_once("\r\n\r\n").expect("valid HTTP frame");
    let status = hdr
        .split_whitespace()
        .nth(1)
        .expect("status code")
        .parse::<u16>()
        .expect("u16 status");
    assert_eq!(status, 200, "unexpected HTTP {status}: {resp_body}");
    let env: ApiSuccessEnvelope<T> = serde_json::from_str(resp_body).expect("valid envelope");
    assert_eq!(env.status, "ok");
    env.data
}

fn analyst_sv(val: f64, lo: f64, hi: f64) -> SourcedValue {
    SourcedValue {
        value: val,
        low: lo,
        high: hi,
        source_id: "polemos_seminar_analyst_v1".to_string(),
        locator: "Phase 12 test".to_string(),
        retrieved_on: "2026-11-14".to_string(),
        confidence: SourceConfidence::Likely,
        tier: polemos_schemas::DataSourceTier::AnalystAuthored,
        as_of_year: Some(2025),
        notes: None,
    }
}

#[tokio::test]
async fn phase12_coherent_auto_plan_and_t0_live_unfolding_work_end_to_end() {
    let host_a = spawn_server(GatewayAppState::default()).await;
    let host_b = spawn_server(GatewayAppState::default()).await;

    // 1. Flashpoint & Non-Flashpoint Coherent Auto-Plan resolution across 171 states
    for focus in ["USA", "IND", "TWN", "BRA", "ZAF"] {
        let plan: CoherentAutoPlanResp = call_json(
            host_a,
            "POST /api/v1/coalitions/auto-plan?role=WhiteCellAdjudicator",
            Some(
                serde_json::to_value(CoherentAutoPlanReq {
                    as_of_year: Some(2025),
                    focus_iso3: focus.to_string(),
                    auto_belligerents: true,
                    complete_allies: false,
                    current_side_a: vec![],
                    current_side_b: vec![],
                    current_neutrals: vec![],
                    auto_theater: true,
                    current_theater_ref: String::new(),
                    auto_force_branches: vec![
                        ServiceBranchKind::GroundForces,
                        ServiceBranchKind::AirForce,
                    ],
                    auto_run_params: true,
                })
                .expect("req"),
            ),
        )
        .await;

        assert!(plan.side_a_iso3.contains(&focus.to_string()));
        assert!(!plan.side_b_iso3.is_empty());
        for m in &plan.side_a_iso3 {
            assert!(
                !plan.side_b_iso3.contains(m),
                "disjointness violated for {focus}"
            );
        }
        assert_eq!(
            plan.resolved_posture.posture,
            TheaterEngagementPosture::CoreSecurityCompetition
        );
        assert_eq!(plan.side_a_class_shares.len(), 20);
        assert_eq!(plan.side_b_class_shares.len(), 20);
        assert_eq!(plan.side_a_branch_shares.len(), 4);
        assert!(plan
            .side_a_branch_shares
            .contains_key(&ServiceBranchKind::GroundForces));
        assert!(plan.campaign_horizon_ticks >= 10);
        assert!(plan.mc_runs >= 96);
    }

    // 2. Core vs Periphery Force Doctrine Adaptation (FRA vs RUS: Core Baltic vs Periphery Sahel)
    let core_plan: CoherentAutoPlanResp = call_json(
        host_a,
        "POST /api/v1/coalitions/auto-plan?role=WhiteCellAdjudicator",
        Some(json!({
            "as_of_year": 2025,
            "focus_iso3": "FRA",
            "auto_belligerents": false,
            "current_side_a": ["FRA", "POL"],
            "current_side_b": ["RUS"],
            "current_neutrals": [],
            "auto_theater": false,
            "current_theater_ref": "suwalki_baltic",
            "auto_force_branches": [],
            "auto_run_params": true
        })),
    )
    .await;

    let periph_plan: CoherentAutoPlanResp = call_json(
        host_a,
        "POST /api/v1/coalitions/auto-plan?role=WhiteCellAdjudicator",
        Some(json!({
            "as_of_year": 2025,
            "focus_iso3": "FRA",
            "auto_belligerents": false,
            "current_side_a": ["FRA"],
            "current_side_b": ["RUS"],
            "current_neutrals": [],
            "auto_theater": false,
            "current_theater_ref": "sahel_west_africa",
            "auto_force_branches": [],
            "auto_run_params": true
        })),
    )
    .await;

    assert_eq!(
        periph_plan.resolved_posture.posture,
        TheaterEngagementPosture::PeripheryExpeditionary
    );
    let periph_airlift =
        periph_plan.side_a_class_shares[&AggregateEquipmentClass::TankerTransportAircraft];
    let periph_sealift =
        periph_plan.side_a_class_shares[&AggregateEquipmentClass::AmphibiousSealiftShip];
    assert!(periph_airlift >= 0.80 && periph_sealift >= 0.80);

    let core_rus_mbt = core_plan.side_b_class_shares[&AggregateEquipmentClass::MainBattleTank];
    let periph_rus_mbt = periph_plan.side_b_class_shares[&AggregateEquipmentClass::MainBattleTank];
    assert!(
        periph_rus_mbt < core_rus_mbt * 0.65,
        "Periphery heavy armor share ({periph_rus_mbt}) must scale down well below continental core share ({core_rus_mbt})"
    );

    // 3. T+0 Initial Deployment (campaign_ticks = 0) + Live Tick-by-Tick Unfolding + Bit-Exact Replay
    let fra_det: CountryDetailResponse =
        call_json(host_a, "GET /api/v1/countries/FRA?role=BlueCommand", None).await;
    let rus_det: CountryDetailResponse =
        call_json(host_a, "GET /api/v1/countries/RUS?role=BlueCommand", None).await;
    let mut inv_by_iso = std::collections::BTreeMap::new();
    inv_by_iso.insert("FRA".to_string(), fra_det.inventory);
    inv_by_iso.insert("RUS".to_string(), rus_det.inventory);

    let front = periph_plan.resolved_posture.resolved_theater.id.clone();
    let mk_side =
        |id: &str,
         fac: u16,
         isos: &[String],
         shares: &std::collections::BTreeMap<AggregateEquipmentClass, f64>| {
            CoalitionSideSpec {
                side_id: id.to_string(),
                name: id.to_string(),
                faction_id: fac,
                lead_nation: isos[0].clone(),
                members: isos.to_vec(),
                commitments: isos
                    .iter()
                    .flat_map(|iso| {
                        inv_by_iso[iso]
                            .entries
                            .iter()
                            .map(|e| FrontClassCommitment {
                                iso3: iso.clone(),
                                front_id: front.clone(),
                                equipment_class: format!("{:?}", e.equipment_class),
                                committed_share: shares
                                    .get(&e.equipment_class)
                                    .copied()
                                    .unwrap_or(0.35),
                            })
                    })
                    .collect(),
                interoperability_factor: analyst_sv(0.88, 0.76, 0.96),
                will_to_fight_breakpoint: analyst_sv(0.38, 0.26, 0.52),
            }
        };

    let launch_req = LaunchCoalitionScenarioReq {
        scenario_id: "cmd_center_t0_unfold".to_string(),
        name: "FRA vs RUS Sahel Live Unfolding".to_string(),
        session_purpose: periph_plan.session_purpose,
        theater_ref: "sahel_west_africa".to_string(),
        as_of_year: Some(2025),
        is_backcast: Some(false),
        historical_comparison_note: None,
        master_seed: periph_plan.master_seed,
        campaign_ticks: Some(0),
        campaign_horizon_hours: None,
        mc_runs: Some(40),
        enable_extended_umbrella: Some(periph_plan.enable_extended_umbrella),
        sides: vec![
            mk_side(
                "side_a",
                1,
                &periph_plan.side_a_iso3,
                &periph_plan.side_a_class_shares,
            ),
            mk_side(
                "side_b",
                2,
                &periph_plan.side_b_iso3,
                &periph_plan.side_b_class_shares,
            ),
        ],
        neutrals: vec![],
        tier_a_inventories_json: vec![],
    };

    let run: CoalitionRunRecord = call_json(
        host_a,
        "POST /api/v1/scenarios/coalition?role=WhiteCellAdjudicator",
        Some(serde_json::to_value(&launch_req).expect("launch json")),
    )
    .await;
    assert_eq!(run.campaign_ticks, 0);
    assert_eq!(run.side_posture_diagnostics.len(), 2);
    for d in &run.side_posture_diagnostics {
        assert!(
            d.pre_cap_heavy_ground_units <= d.expeditionary_lift_capacity,
            "Coherent auto-plan must size heavy ground ({}) within expeditionary lift capacity ({}) for {}",
            d.pre_cap_heavy_ground_units,
            d.expeditionary_lift_capacity,
            d.side_id
        );
    }

    let cop_t0: CopResponseData =
        call_json(host_a, "GET /api/v1/cop?role=WhiteCellAdjudicator", None).await;
    assert_eq!(cop_t0.tick_index, 0);
    assert!(!cop_t0.truth_units.as_ref().expect("truth").is_empty());

    let _: serde_json::Value = call_json(
        host_a,
        "POST /api/v1/step?role=WhiteCellAdjudicator",
        Some(json!({ "dt_s": 30.0, "steps": 2, "ai_opponent": true })),
    )
    .await;
    let cop_t2: CopResponseData =
        call_json(host_a, "GET /api/v1/cop?role=WhiteCellAdjudicator", None).await;
    assert_eq!(cop_t2.tick_index, 2);

    let rep_pkg: ReplicationPackageDto = call_json(
        host_a,
        &format!(
            "GET /api/v1/runs/{}/replication-package?role=WhiteCellAdjudicator",
            run.run_id
        ),
        None,
    )
    .await;
    let rep_verify: ReplicationVerifyResp = call_json(
        host_b,
        "POST /api/v1/runs/replicate?role=BlueCommand",
        Some(serde_json::to_value(&rep_pkg).expect("rep json")),
    )
    .await;
    assert!(rep_verify.bit_identical);
}
