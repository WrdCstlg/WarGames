#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Real-socket integration suite for Phase 11 (`D-027`..`D-029` / `GW-T13`..`GW-T15`):
//! 1. 171 sovereign states, 20-class 4-branch inventories, 10 Tier B + 6 Tier L local source specs.
//! 2. 24 Global Regional Theaters playable across `/api/v1/theaters` and `/api/v1/scenario`.
//! 3. `D-029` Core Security Competition auto-default vs Periphery Expeditionary mechanics
//!    (heavy-ground lift caps, steeper Boulding LSG, tightened breakpoints, homeland-only `D-019` stakes),
//!    plus bit-exact peer replication (`UC-5`).

use cloud_gateway::{
    api::ApiSuccessEnvelope,
    build_gateway_router,
    coalition_types::{CoalitionRunRecord, CountriesListResponse, CountryDetailResponse},
    replication_api::{ReplicationPackageDto, ReplicationVerifyResp},
    security_competition::ResolvedTheaterPostureResp,
    tier_a_and_local_api::VerifyLocalSourcesResp,
    wargame_types::CatalogResponseData,
    GatewayAppState,
};
use polemos_schemas::{ServiceBranchKind, TheaterEngagementPosture};
use std::collections::BTreeSet;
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

async fn http_req(addr: SocketAddr, method_path: &str, body: &str) -> (u16, String) {
    let req = format!(
        "{method_path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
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
    (status, resp_body.to_string())
}

#[tokio::test]
async fn phase11_171_countries_20_classes_24_global_theaters_and_periphery_mechanics() {
    let host_a = spawn_server(GatewayAppState::default()).await;
    let host_b = spawn_server(GatewayAppState::default()).await;

    // 1. 171 sovereign states & 20-class 4-branch taxonomy (`D-027` / `D-028`)
    let (st_c, raw_c) = http_req(
        addr_str(host_a),
        "GET /api/v1/countries?role=BlueCommand",
        "",
    )
    .await;
    assert_eq!(st_c, 200);
    let c_env: ApiSuccessEnvelope<CountriesListResponse> = serde_json::from_str(&raw_c).unwrap();
    assert_eq!(c_env.data.countries.len(), 171);
    assert_eq!(c_env.data.flashpoint_dyads.len(), 24);
    for sample_iso in [
        "EGY", "ETH", "NGA", "ZAF", "COL", "CHL", "MAR", "DZA", "KAZ", "AZE", "VNM", "NZL",
    ] {
        assert!(
            c_env.data.countries.iter().any(|c| c.iso3 == sample_iso),
            "Expected sovereign state {sample_iso} in 171-country catalog"
        );
    }

    let (st_fra, raw_fra) =
        http_req(host_a, "GET /api/v1/countries/FRA?role=BlueCommand", "").await;
    assert_eq!(st_fra, 200);
    let fra_env: ApiSuccessEnvelope<CountryDetailResponse> =
        serde_json::from_str(&raw_fra).unwrap();
    assert!(fra_env.data.inventory.entries.len() >= 18);
    for new_code in [
        "CLS-INF-BDE",
        "CLS-UCAV-ISR",
        "CLS-AMPHIB-LIFT",
        "CLS-CONV-SRBM-EW",
    ] {
        assert!(
            fra_env
                .data
                .inventory
                .entries
                .iter()
                .any(|e| e.equipment_class.class_code() == new_code),
            "FRA inventory must include new D-027 class {new_code}"
        );
    }
    let branches: BTreeSet<ServiceBranchKind> = fra_env
        .data
        .inventory
        .entries
        .iter()
        .map(|e| e.equipment_class.service_branch())
        .collect();
    assert_eq!(
        branches.len(),
        4,
        "All 4 ServiceBranchKind categories must be populated"
    );

    let (st_chn, raw_chn) =
        http_req(host_a, "GET /api/v1/countries/CHN?role=BlueCommand", "").await;
    assert_eq!(st_chn, 200);
    let chn_env: ApiSuccessEnvelope<CountryDetailResponse> =
        serde_json::from_str(&raw_chn).unwrap();
    assert_eq!(chn_env.data.inventory.entries.len(), 20);

    // 2. 24 Global Regional Theaters & 6 Tier L local dataset specs
    let (st_th, raw_th) = http_req(host_a, "GET /api/v1/theaters", "").await;
    assert_eq!(st_th, 200);
    let th_env: ApiSuccessEnvelope<CatalogResponseData> = serde_json::from_str(&raw_th).unwrap();
    assert_eq!(th_env.data.theaters.len(), 4);
    assert_eq!(th_env.data.global_theaters.len(), 24);

    for tid in [
        "sahel_west_africa",
        "caribbean_panama",
        "himalayan_lac",
        "persian_gulf_hormuz",
    ] {
        let (st_sw, raw_sw) = http_req(
            host_a,
            "POST /api/v1/scenario?role=BlueCommand",
            &format!(r#"{{"theater_id":"{tid}"}}"#),
        )
        .await;
        assert_eq!(
            st_sw, 200,
            "Switch to global theater {tid} failed: {raw_sw}"
        );
    }

    let (st_vl, raw_vl) = http_req(
        host_a,
        "POST /api/v1/sources/verify-local?role=BlueCommand",
        "",
    )
    .await;
    assert_eq!(st_vl, 200);
    let vl_env: ApiSuccessEnvelope<VerifyLocalSourcesResp> = serde_json::from_str(&raw_vl).unwrap();
    assert_eq!(vl_env.data.status_items.len(), 3);
    assert_eq!(vl_env.data.extended_status_items.len(), 3);

    // 3. `D-029` Core Security Competition auto-default vs Periphery Expeditionary (`FRA` vs `RUS`)
    let (st_core, raw_core) = http_req(
        host_a,
        "POST /api/v1/theaters/resolve-posture?role=BlueCommand",
        r#"{"as_of_year":2025,"side_a_iso3":["FRA"],"side_b_iso3":["RUS"],"requested_theater_ref":"auto_security_competition"}"#,
    )
    .await;
    assert_eq!(st_core, 200, "resolve-posture auto failed: {raw_core}");
    let core_env: ApiSuccessEnvelope<ResolvedTheaterPostureResp> =
        serde_json::from_str(&raw_core).unwrap();
    assert_eq!(
        core_env.data.posture,
        TheaterEngagementPosture::CoreSecurityCompetition
    );

    let (st_per, raw_per) = http_req(
        host_a,
        "POST /api/v1/theaters/resolve-posture?role=BlueCommand",
        r#"{"as_of_year":2025,"side_a_iso3":["FRA"],"side_b_iso3":["RUS"],"requested_theater_ref":"sahel_west_africa"}"#,
    )
    .await;
    assert_eq!(st_per, 200, "resolve-posture periphery failed: {raw_per}");
    let per_env: ApiSuccessEnvelope<ResolvedTheaterPostureResp> =
        serde_json::from_str(&raw_per).unwrap();
    assert_eq!(
        per_env.data.posture,
        TheaterEngagementPosture::PeripheryExpeditionary
    );
    assert_eq!(per_env.data.resolved_theater.id, "sahel_west_africa");
    assert!(
        per_env.data.boulding_lsg_by_iso3["RUS"] < 0.85,
        "Periphery Boulding LSG must penalize distant intervention"
    );

    // Launch `FRA` vs `RUS` in periphery `sahel_west_africa` with heavy armor exceeding expeditionary lift
    let sv_one = serde_json::json!({
        "value": 0.86, "low": 0.78, "high": 0.92,
        "source_id": "polemos_seminar_analyst_v1", "locator": "seminar", "retrieved_on": "2026-11-14",
        "confidence": "Likely", "tier": "ANALYST_AUTHORED"
    });
    let sv_bp = serde_json::json!({
        "value": 0.40, "low": 0.30, "high": 0.50,
        "source_id": "polemos_seminar_analyst_v1", "locator": "seminar", "retrieved_on": "2026-11-14",
        "confidence": "Likely", "tier": "ANALYST_AUTHORED"
    });
    let periph_launch = serde_json::json!({
        "scenario_id": "sahel_periphery_2025",
        "name": "Sahel Periphery Expeditionary Seminar",
        "session_purpose": "SystemExploration",
        "theater_ref": "sahel_west_africa",
        "as_of_year": 2025,
        "master_seed": 20261114,
        "campaign_ticks": 6,
        "mc_runs": 48,
        "enable_extended_umbrella": true,
        "sides": [
            {
                "side_id": "side_a", "name": "Expeditionary Force A (FRA)", "faction_id": 1,
                "lead_nation": "FRA", "members": ["FRA"],
                "commitments": [
                    { "iso3": "FRA", "front_id": "sahel_west_africa", "equipment_class": "MotorizedLightInfantry", "committed_share": 0.50 },
                    { "iso3": "FRA", "front_id": "sahel_west_africa", "equipment_class": "MainBattleTank", "committed_share": 0.90 },
                    { "iso3": "FRA", "front_id": "sahel_west_africa", "equipment_class": "ArmedUcavDroneWing", "committed_share": 0.60 },
                    { "iso3": "FRA", "front_id": "sahel_west_africa", "equipment_class": "TankerTransportAircraft", "committed_share": 0.25 }
                ],
                "interoperability_factor": sv_one,
                "will_to_fight_breakpoint": sv_bp
            },
            {
                "side_id": "side_b", "name": "Expeditionary Force B (RUS)", "faction_id": 2,
                "lead_nation": "RUS", "members": ["RUS"],
                "commitments": [
                    { "iso3": "RUS", "front_id": "sahel_west_africa", "equipment_class": "MainBattleTank", "committed_share": 0.85 },
                    { "iso3": "RUS", "front_id": "sahel_west_africa", "equipment_class": "InfantryFightingVehicleApc", "committed_share": 0.80 },
                    { "iso3": "RUS", "front_id": "sahel_west_africa", "equipment_class": "MultiroleFighter", "committed_share": 0.15 }
                ],
                "interoperability_factor": sv_one,
                "will_to_fight_breakpoint": sv_bp
            }
        ],
        "neutrals": ["NGA"],
        "tier_a_inventories_json": []
    })
    .to_string();

    let (st_run, raw_run) = http_req(
        host_a,
        "POST /api/v1/scenarios/coalition?role=WhiteCellAdjudicator",
        &periph_launch,
    )
    .await;
    assert_eq!(st_run, 200, "Periphery campaign launch failed: {raw_run}");
    let run_env: ApiSuccessEnvelope<CoalitionRunRecord> = serde_json::from_str(&raw_run).unwrap();
    let rec = run_env.data;
    assert_eq!(
        rec.theater_posture,
        Some(TheaterEngagementPosture::PeripheryExpeditionary)
    );
    assert_eq!(rec.side_posture_diagnostics.len(), 2);
    // Distant RUS heavy ground (~thousands of MBT + IFV) must be capped down to expeditionary lift capacity!
    assert!(
        rec.side_posture_diagnostics[1].post_cap_heavy_ground_units
            < rec.side_posture_diagnostics[1].pre_cap_heavy_ground_units,
        "Periphery expeditionary lift cap must constrain distant heavy continental armor"
    );
    // Neither nuclear-armed state has homeland in Sahel -> D-019 homeland deterrence is inactive in periphery!
    assert!(!rec.side_posture_diagnostics[0].homeland_deterrence_active);
    assert!(!rec.side_posture_diagnostics[1].homeland_deterrence_active);
    assert!(!rec.sweep_report.deterrence_summary.side_a_nuclear_backed);
    assert!(!rec.sweep_report.deterrence_summary.side_b_nuclear_backed);

    // 4. Bit-exact UC-5 peer replication of PeripheryExpeditionary campaign
    let (st_pkg, raw_pkg) = http_req(
        host_a,
        &format!(
            "GET /api/v1/runs/{}/replication-package?role=WhiteCellAdjudicator",
            rec.run_id
        ),
        "",
    )
    .await;
    assert_eq!(st_pkg, 200);
    let pkg_env: ApiSuccessEnvelope<ReplicationPackageDto> =
        serde_json::from_str(&raw_pkg).unwrap();
    let (st_rep, raw_rep) = http_req(
        host_b,
        "POST /api/v1/runs/replicate?role=BlueCommand",
        &serde_json::to_string(&pkg_env.data).unwrap(),
    )
    .await;
    assert_eq!(st_rep, 200, "Periphery replication failed: {raw_rep}");
    let rep_env: ApiSuccessEnvelope<ReplicationVerifyResp> =
        serde_json::from_str(&raw_rep).unwrap();
    assert!(rep_env.data.bit_identical);
}

const fn addr_str(a: SocketAddr) -> SocketAddr {
    a
}
