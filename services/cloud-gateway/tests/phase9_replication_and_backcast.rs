#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Real-socket integration suite for `GW-T07` (`UC-5` & `GWS-2`):
//! 1. Bit-for-bit ECS `SHA-256` reproduction via `/api/v1/runs/:run_id/replication-package` & `/api/v1/runs/replicate`.
//! 2. Zero Tier L raw row byte leakage when local COW NMC data is loaded (`GWS-2` / `SL-15`).
//! 3. `2021` historical backcast (`RAND RR-A2031-1`) vs `2025` baseline snapshot divergence & replay.

use cloud_gateway::{
    api::ApiSuccessEnvelope,
    build_gateway_router,
    coalition_types::CoalitionRunRecord,
    replication_api::{ReplicationPackageDto, ReplicationVerifyResp},
    GatewayAppState,
};
use data_ingest::import_cow_nmc_csv;
use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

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

fn sample_launch_json(year: u16, seed: u64) -> String {
    serde_json::json!({
        "scenario_id": format!("repl_suwalki_{year}"),
        "name": format!("Suwalki Replication & Backcast ({year})"),
        "session_purpose": "Evaluation",
        "theater_ref": "suwalki_baltic",
        "as_of_year": year,
        "is_backcast": year == 2021,
        "historical_comparison_note": if year == 2021 { Some("Gentile et al. RAND RR-A2031-1 2021 pre-war baseline") } else { None },
        "master_seed": seed,
        "campaign_ticks": 6,
        "mc_runs": 32,
        "enable_extended_umbrella": true,
        "sides": [
            {
                "side_id": "side_a",
                "name": "NATO Forward Coalition",
                "faction_id": 1,
                "lead_nation": "USA",
                "members": ["USA", "POL"],
                "commitments": [
                    { "iso3": "USA", "front_id": "suwalki_baltic", "equipment_class": "MultiroleFighter", "committed_share": 0.25 },
                    { "iso3": "POL", "front_id": "suwalki_baltic", "equipment_class": "MainBattleTank", "committed_share": 0.60 }
                ],
                "interoperability_factor": {
                    "value": 0.90, "low": 0.80, "high": 0.96,
                    "source_id": "SRC-POLEMOS-CAT", "locator": "NATO STANAG C2 baseline",
                    "retrieved_on": "2026-11-12", "confidence": "Likely", "tier": "ANALYST_AUTHORED"
                },
                "will_to_fight_breakpoint": {
                    "value": 0.40, "low": 0.30, "high": 0.55,
                    "source_id": "SRC-POLEMOS-CAT", "locator": "Conventional operational breakpoint",
                    "retrieved_on": "2026-11-12", "confidence": "Likely", "tier": "ANALYST_AUTHORED"
                }
            },
            {
                "side_id": "side_b",
                "name": "Eastern Theater Force",
                "faction_id": 2,
                "lead_nation": "RUS",
                "members": ["RUS"],
                "commitments": [
                    { "iso3": "RUS", "front_id": "suwalki_baltic", "equipment_class": "MainBattleTank", "committed_share": 0.40 },
                    { "iso3": "RUS", "front_id": "suwalki_baltic", "equipment_class": "MultipleLaunchRocketSystem", "committed_share": 0.40 }
                ],
                "interoperability_factor": {
                    "value": 0.85, "low": 0.72, "high": 0.93,
                    "source_id": "SRC-POLEMOS-CAT", "locator": "Single-command baseline",
                    "retrieved_on": "2026-11-12", "confidence": "Likely", "tier": "ANALYST_AUTHORED"
                },
                "will_to_fight_breakpoint": {
                    "value": 0.38, "low": 0.28, "high": 0.50,
                    "source_id": "SRC-POLEMOS-CAT", "locator": "Conventional operational breakpoint",
                    "retrieved_on": "2026-11-12", "confidence": "Likely", "tier": "ANALYST_AUTHORED"
                }
            }
        ],
        "neutrals": ["SWE"]
    })
    .to_string()
}

#[tokio::test]
async fn replication_package_reproduces_exact_sha256_blocks_tier_l_leaks_and_runs_2021_backcast() {
    // 1. Author host: import a synthetic Tier L COW NMC CSV containing canary value 77889911.
    let state_author = GatewayAppState::default();
    let tmp_csv = std::env::temp_dir().join("polemos_gw_t07_tier_l_canary.csv");
    std::fs::write(
        &tmp_csv,
        "stateabb,ccode,year,milex,milper,irst,pec,tpop,upop,cinc\nUSA,2,2022,77889911,1395,80500,2190000,333287,276000,0.148912\n",
    )
    .expect("write temp Tier L CSV");
    {
        let mut store = state_author.coalition.write().await;
        let snap25 = store.snapshots.get_mut(&2025).expect("2025 snapshot");
        let receipt = import_cow_nmc_csv(snap25, &tmp_csv).expect("import Tier L COW CSV");
        assert_eq!(receipt.imported_rows, 1);
    }
    let _ = std::fs::remove_file(&tmp_csv);

    let l1 = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr1 = l1.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(l1, build_gateway_router(state_author))
            .await
            .unwrap();
    });

    // 2. Launch 2025 campaign and export its replication package.
    let (code_25, body_25) = http_req(
        addr1,
        "POST /api/v1/scenarios/coalition?role=BlueCommand",
        &sample_launch_json(2025, 424242),
    )
    .await;
    assert_eq!(code_25, 200);
    let run_25: ApiSuccessEnvelope<CoalitionRunRecord> = serde_json::from_str(&body_25).unwrap();
    assert!(!run_25.data.scenario.is_backcast);

    let (pkg_code, pkg_body) = http_req(
        addr1,
        &format!(
            "GET /api/v1/runs/{}/replication-package?role=WhiteCellAdjudicator",
            run_25.data.run_id
        ),
        "",
    )
    .await;
    assert_eq!(pkg_code, 200);
    // GWS-2 / SL-15: Canary Tier L value 77889911 MUST NOT appear anywhere in exported replication JSON!
    assert!(
        !pkg_body.contains("77889911"),
        "Restricted Tier L raw numeric data leaked into portable replication package"
    );
    let pkg_env: ApiSuccessEnvelope<ReplicationPackageDto> =
        serde_json::from_str(&pkg_body).unwrap();
    assert_eq!(pkg_env.data.local_dataset_receipts.len(), 1);
    assert_eq!(
        pkg_env.data.expected_final_state_sha256,
        run_25.data.final_state_sha256
    );

    // 3. Clean student peer host (without Tier L file): bit-for-bit ECS SHA-256 reproduction!
    let l2 = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr2 = l2.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(l2, build_gateway_router(GatewayAppState::default()))
            .await
            .unwrap();
    });

    let pkg_json = serde_json::to_string(&pkg_env.data).unwrap();
    assert_eq!(
        http_req(
            addr2,
            "POST /api/v1/runs/replicate?role=GreenNeutral",
            &pkg_json
        )
        .await
        .0,
        403
    );
    let (rep_code, rep_body) = http_req(
        addr2,
        "POST /api/v1/runs/replicate?role=BlueCommand",
        &pkg_json,
    )
    .await;
    assert_eq!(rep_code, 200);
    let rep_env: ApiSuccessEnvelope<ReplicationVerifyResp> =
        serde_json::from_str(&rep_body).unwrap();
    assert!(
        rep_env.data.bit_identical,
        "Expected bit-identical replay SHA-256 ({} vs {})",
        rep_env.data.reproduced_final_state_sha256, rep_env.data.expected_final_state_sha256
    );

    // 4. Reject smuggled LOCAL_IMPORT rows inside tier_a_overrides_json (422 LICENSE_TIER_LEAK_BLOCKED).
    let mut poisoned = pkg_env.data.clone();
    poisoned
        .tier_a_overrides_json
        .push("{\"tier\":\"LOCAL_IMPORT\"}".to_string());
    let (pois_code, pois_body) = http_req(
        addr2,
        "POST /api/v1/runs/replicate?role=BlueCommand",
        &serde_json::to_string(&poisoned).unwrap(),
    )
    .await;
    assert_eq!(pois_code, 422);
    assert!(pois_body.contains("LICENSE_TIER_LEAK_BLOCKED"));

    // 5. Historical 2021 Backcast (Gentile et al. RAND RR-A2031-1) vs 2025 baseline.
    let (code_21, body_21) = http_req(
        addr2,
        "POST /api/v1/scenarios/coalition?role=WhiteCellAdjudicator",
        &sample_launch_json(2021, 424242),
    )
    .await;
    assert_eq!(code_21, 200);
    let run_21: ApiSuccessEnvelope<CoalitionRunRecord> = serde_json::from_str(&body_21).unwrap();
    assert!(run_21.data.scenario.is_backcast);
    assert_eq!(run_21.data.scenario.as_of_year, 2021);
    assert_ne!(
        run_21.data.snapshot_sha256_hex, run_25.data.snapshot_sha256_hex,
        "2021 backcast snapshot must be distinct from 2025 baseline"
    );
    assert!(run_21.data.aar_markdown.contains("2021"));
}
