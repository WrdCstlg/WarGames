#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Real-socket integration suite for Stage 2 (`D-026` / `GW-T11`):
//! 1. Dynamic WGS-84 geodesic theater generation (`POST /api/v1/theaters/generate` & `auto_dyad`)
//!    across global non-preset dyads (`IND` vs `PAK`, `BRA` vs `ARG`) + bit-exact peer replication.
//! 2. Zero Tier L raw row byte leakage (`GWS-2`) in `verify_and_ingest_local_dir` & `/api/v1/sources/verify-local`.
//! 3. White-Cell RBAC & `NoWmdInvariant` enforcement on `POST /api/v1/adjudication/inject` (`UC-4`).

use cloud_gateway::{
    api::ApiSuccessEnvelope,
    build_gateway_router,
    coalition_types::CoalitionRunRecord,
    dyad_theater_gen::GeneratedDyadTheaterResp,
    replication_api::{ReplicationPackageDto, ReplicationVerifyResp},
    tier_a_and_local_api::{verify_and_ingest_local_dir, VerifyLocalSourcesResp},
    GatewayAppState,
};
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
async fn stage2_auto_dyad_theaters_launch_and_replicate_bit_for_bit() {
    let host_a = spawn_server(GatewayAppState::default()).await;
    let host_b = spawn_server(GatewayAppState::default()).await;

    // 1. Generate Southern Cone (`BRA` vs `ARG`) and South Asia (`IND` vs `PAK`) geodesic theaters
    let (st_sc, raw_sc) = http_req(
        host_a,
        "POST /api/v1/theaters/generate?role=BlueCommand",
        r#"{"as_of_year":2025,"side_a_iso3":["BRA"],"side_b_iso3":["ARG"]}"#,
    )
    .await;
    assert_eq!(st_sc, 200, "Southern Cone dyad generate failed: {raw_sc}");
    let sc_env: ApiSuccessEnvelope<GeneratedDyadTheaterResp> =
        serde_json::from_str(&raw_sc).expect("parse BRA-ARG theater");
    assert_eq!(sc_env.data.theater.id, "dyad:bra_arg");
    assert!(
        (2_200.0..=2_500.0).contains(&sc_env.data.geodesic_distance_km),
        "Brasilia-Buenos Aires span expected ~2340 km, got {}",
        sc_env.data.geodesic_distance_km
    );
    assert_eq!(sc_env.data.theater.bases.len(), 4);

    // 2. Launch `IND` vs `PAK` campaign using `theater_ref: "auto_dyad"`
    let launch_body = serde_json::json!({
        "scenario_id": "south_asia_seminar_2025",
        "name": "South Asia Conventional Deterrence Seminar",
        "session_purpose": "SystemExploration",
        "theater_ref": "auto_dyad",
        "as_of_year": 2025,
        "master_seed": 20261113,
        "campaign_ticks": 6,
        "mc_runs": 48,
        "enable_extended_umbrella": true,
        "sides": [
            {
                "side_id": "side_a",
                "name": "Side A (IND)",
                "faction_id": 1,
                "lead_nation": "IND",
                "members": ["IND"],
                "commitments": [
                    { "iso3": "IND", "front_id": "auto_dyad", "equipment_class": "MultiroleFighter", "committed_share": 0.35 },
                    { "iso3": "IND", "front_id": "auto_dyad", "equipment_class": "MainBattleTank", "committed_share": 0.30 }
                ],
                "interoperability_factor": {
                    "value": 0.88, "low": 0.80, "high": 0.94,
                    "source_id": "polemos_seminar_analyst_v1", "locator": "seminar", "retrieved_on": "2026-11-13",
                    "confidence": "Likely", "tier": "ANALYST_AUTHORED"
                },
                "will_to_fight_breakpoint": {
                    "value": 0.40, "low": 0.30, "high": 0.50,
                    "source_id": "polemos_seminar_analyst_v1", "locator": "seminar", "retrieved_on": "2026-11-13",
                    "confidence": "Likely", "tier": "ANALYST_AUTHORED"
                }
            },
            {
                "side_id": "side_b",
                "name": "Side B (PAK)",
                "faction_id": 2,
                "lead_nation": "PAK",
                "members": ["PAK"],
                "commitments": [
                    { "iso3": "PAK", "front_id": "auto_dyad", "equipment_class": "MultiroleFighter", "committed_share": 0.40 },
                    { "iso3": "PAK", "front_id": "auto_dyad", "equipment_class": "MainBattleTank", "committed_share": 0.35 }
                ],
                "interoperability_factor": {
                    "value": 0.86, "low": 0.78, "high": 0.92,
                    "source_id": "polemos_seminar_analyst_v1", "locator": "seminar", "retrieved_on": "2026-11-13",
                    "confidence": "Likely", "tier": "ANALYST_AUTHORED"
                },
                "will_to_fight_breakpoint": {
                    "value": 0.40, "low": 0.30, "high": 0.50,
                    "source_id": "polemos_seminar_analyst_v1", "locator": "seminar", "retrieved_on": "2026-11-13",
                    "confidence": "Likely", "tier": "ANALYST_AUTHORED"
                }
            }
        ],
        "neutrals": ["SGP"],
        "tier_a_inventories_json": []
    })
    .to_string();

    let (st_run, raw_run) = http_req(
        host_a,
        "POST /api/v1/scenarios/coalition?role=WhiteCellAdjudicator",
        &launch_body,
    )
    .await;
    assert_eq!(st_run, 200, "auto_dyad launch failed: {raw_run}");
    let run_env: ApiSuccessEnvelope<CoalitionRunRecord> =
        serde_json::from_str(&raw_run).expect("parse run record");
    assert_eq!(run_env.data.scenario.theater_ref, "dyad:ind_pak");
    assert!(
        run_env
            .data
            .sweep_report
            .deterrence_summary
            .side_a_nuclear_backed
    );
    assert!(
        run_env
            .data
            .sweep_report
            .deterrence_summary
            .side_b_nuclear_backed
    );

    // Active generated theater appears in `/api/v1/theaters` for Tactical COP rendering
    let (st_cat, raw_cat) = http_req(host_a, "GET /api/v1/theaters", "").await;
    assert_eq!(st_cat, 200);
    assert!(raw_cat.contains("dyad:ind_pak"));

    // Export replication package and reproduce bit-identically on clean peer `host_b`
    let (st_pkg, raw_pkg) = http_req(
        host_a,
        &format!(
            "GET /api/v1/runs/{}/replication-package?role=WhiteCellAdjudicator",
            run_env.data.run_id
        ),
        "",
    )
    .await;
    assert_eq!(st_pkg, 200);
    let pkg_env: ApiSuccessEnvelope<ReplicationPackageDto> =
        serde_json::from_str(&raw_pkg).expect("parse replication pkg");
    let pkg_json = serde_json::to_string(&pkg_env.data).expect("serialize pkg");

    let (st_rep, raw_rep) = http_req(
        host_b,
        "POST /api/v1/runs/replicate?role=BlueCommand",
        &pkg_json,
    )
    .await;
    assert_eq!(st_rep, 200, "dyad replication failed: {raw_rep}");
    let rep_env: ApiSuccessEnvelope<ReplicationVerifyResp> =
        serde_json::from_str(&raw_rep).expect("parse verify resp");
    assert!(rep_env.data.bit_identical);
}

#[tokio::test]
async fn verify_local_sources_emits_zero_tier_l_canary_bytes_and_injects_enforce_rbac() {
    let state = GatewayAppState::default();
    let tmp_dir =
        std::env::temp_dir().join(format!("polemos_tier_l_verify_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).expect("mkdir temp local dir");
    let sipri_csv = tmp_dir.join("sipri_milex.csv");
    std::fs::write(
        &sipri_csv,
        "iso3,year,milex_usd_m,milex_pct_gdp\nUSA,2024,88776655.44,3.42\n",
    )
    .expect("write synthetic Tier L CSV");

    let verify_resp = verify_and_ingest_local_dir(&state, &tmp_dir)
        .await
        .expect("verify local dir");
    let serialized = serde_json::to_string(&verify_resp).expect("serialize verify_resp");
    assert!(
        !serialized.contains("88776655"),
        "GWS-2 violation: raw Tier L value leaked in VerifyLocalSourcesResp"
    );
    let sipri_status = verify_resp
        .status_items
        .iter()
        .find(|i| i.dataset_id == "SRC-SIPRI-MILEX-2025")
        .expect("SIPRI status item");
    assert!(sipri_status.present);
    assert_eq!(
        sipri_status
            .receipt
            .as_ref()
            .expect("receipt")
            .imported_rows,
        1
    );
    let _ = std::fs::remove_dir_all(&tmp_dir);

    let addr = spawn_server(state).await;

    // Missing role on `/api/v1/sources/verify-local` fails closed with 400
    let (st_no_role, _) = http_req(addr, "POST /api/v1/sources/verify-local", "").await;
    assert_eq!(st_no_role, 400);

    let (st_ok, raw_ok) = http_req(
        addr,
        "POST /api/v1/sources/verify-local?role=BlueCommand",
        "",
    )
    .await;
    assert_eq!(st_ok, 200);
    let env_ok: ApiSuccessEnvelope<VerifyLocalSourcesResp> =
        serde_json::from_str(&raw_ok).expect("parse verify-local");
    assert_eq!(env_ok.data.status_items.len(), 3);
    assert!(!raw_ok.contains("88776655"));

    // Classroom injects (`UC-4`): non-White-Cell -> 403, WMD inject -> 422, valid inject -> 200
    let valid_inject = r#"{"inject_code":"MUNITIONS_EMBARGO","target_side":"SIDE_B","rationale":"Seminar Turn 2 maritime interdiction embargo"}"#;
    let (st_blue, _) = http_req(
        addr,
        "POST /api/v1/adjudication/inject?role=BlueCommand",
        valid_inject,
    )
    .await;
    assert_eq!(st_blue, 403);

    let wmd_inject = r#"{"inject_code":"NUCLEAR_RELEASE","target_side":"SIDE_B","rationale":"Illegal WMD escalation attempt"}"#;
    let (st_wmd, raw_wmd) = http_req(
        addr,
        "POST /api/v1/adjudication/inject?role=WhiteCellAdjudicator",
        wmd_inject,
    )
    .await;
    assert_eq!(st_wmd, 422);
    assert!(raw_wmd.contains("WMD_PROHIBITED"));

    let (st_inj, raw_inj) = http_req(
        addr,
        "POST /api/v1/adjudication/inject?role=WhiteCellAdjudicator",
        valid_inject,
    )
    .await;
    assert_eq!(st_inj, 200, "valid classroom inject failed: {raw_inj}");
    assert!(raw_inj.contains("CLASSROOM_INJECT"));
}
