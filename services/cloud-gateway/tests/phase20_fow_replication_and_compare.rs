#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 20 (`RS-T05`, `OBS-17-6`, `OBS-17-9`, `OBS-18-6`) Strict Run-Record FoW,
//! Snapshot-Verified Replication & Counterfactual COA Comparison Audit.

use cloud_gateway::{
    api::ApiSuccessEnvelope,
    build_gateway_router,
    coalition_types::CoalitionRunRecord,
    replication_api::{ReplicationPackageDto, ReplicationVerifyResp},
    run_fow_and_compare::CoaCompareResp,
    GatewayAppState,
};
use serde_json::json;
use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

async fn spawn_gw() -> SocketAddr {
    let l = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = l.local_addr().expect("addr");
    tokio::spawn(async move {
        let _ = axum::serve(l, build_gateway_router(GatewayAppState::default())).await;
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
    let (hdr, resp_body) = raw.split_once("\r\n\r\n").expect("http frame");
    let code = hdr
        .split_whitespace()
        .nth(1)
        .expect("code")
        .parse()
        .expect("u16");
    (code, resp_body.to_string())
}

fn launch_body(scenario_id: &str, name: &str, side_a_share: f64, seed: u64) -> String {
    json!({
        "scenario_id": scenario_id,
        "name": name,
        "session_purpose": "Evaluation",
        "theater_ref": "suwalki_baltic",
        "as_of_year": 2025,
        "master_seed": seed,
        "campaign_ticks": 4,
        "campaign_horizon_hours": 168.0,
        "mc_runs": 48,
        "enable_extended_umbrella": true,
        "sides": [
            {
                "side_id": "side_a", "name": "NATO Forward", "faction_id": 1, "lead_nation": "USA",
                "members": ["USA", "POL"],
                "commitments": [
                    { "iso3": "USA", "front_id": "suwalki_baltic", "equipment_class": "MultiroleFighter", "committed_share": side_a_share },
                    { "iso3": "POL", "front_id": "suwalki_baltic", "equipment_class": "MainBattleTank", "committed_share": side_a_share }
                ],
                "interoperability_factor": { "value": 0.90, "low": 0.80, "high": 0.96, "source_id": "SRC-TEST", "locator": "p20", "retrieved_on": "2026-11-21", "confidence": "Likely", "tier": "ANALYST_AUTHORED" },
                "will_to_fight_breakpoint": { "value": 0.40, "low": 0.30, "high": 0.52, "source_id": "SRC-TEST", "locator": "p20", "retrieved_on": "2026-11-21", "confidence": "Likely", "tier": "ANALYST_AUTHORED" }
            },
            {
                "side_id": "side_b", "name": "Eastern Theater", "faction_id": 2, "lead_nation": "RUS",
                "members": ["RUS"],
                "commitments": [
                    { "iso3": "RUS", "front_id": "suwalki_baltic", "equipment_class": "MainBattleTank", "committed_share": 0.40 },
                    { "iso3": "RUS", "front_id": "suwalki_baltic", "equipment_class": "MultipleLaunchRocketSystem", "committed_share": 0.40 }
                ],
                "interoperability_factor": { "value": 0.85, "low": 0.72, "high": 0.93, "source_id": "SRC-TEST", "locator": "p20", "retrieved_on": "2026-11-21", "confidence": "Likely", "tier": "ANALYST_AUTHORED" },
                "will_to_fight_breakpoint": { "value": 0.38, "low": 0.28, "high": 0.50, "source_id": "SRC-TEST", "locator": "p20", "retrieved_on": "2026-11-21", "confidence": "Likely", "tier": "ANALYST_AUTHORED" }
            }
        ],
        "neutrals": ["SWE"]
    })
    .to_string()
}

#[tokio::test]
async fn verifies_sl13_run_filtering_snapshot_verified_replication_coa_compare_and_plain_posture() {
    let addr = spawn_gw().await;

    // 1. Launch baseline COA as WhiteCellAdjudicator
    let (c1, b1) = http_req(
        addr,
        "POST /api/v1/scenarios/coalition?role=WhiteCellAdjudicator",
        &launch_body("coa_base", "Baseline Defense", 0.25, 202601),
    )
    .await;
    assert_eq!(c1, 200, "baseline launch failed: {b1}");
    let wc_base: ApiSuccessEnvelope<CoalitionRunRecord> =
        serde_json::from_str(&b1).expect("wc base");
    assert!(wc_base
        .data
        .allocated_forces
        .iter()
        .any(|a| a.faction_id == 1));
    assert!(wc_base
        .data
        .allocated_forces
        .iter()
        .any(|a| a.faction_id == 2));
    // OBS-17-9: plain-language posture rationale without raw internal codes
    assert!(!wc_base.data.posture_rationale.contains("alpha=0.0"));
    assert!(!wc_base.data.posture_rationale.contains("D-019"));

    // 2. OBS-17-6: BlueCommand & RedCommand reading GET /api/v1/runs/:run_id must NOT see opposing commitments/allocations/branches
    let (cb, bb) = http_req(
        addr,
        &format!("GET /api/v1/runs/{}?role=BlueCommand", wc_base.data.run_id),
        "",
    )
    .await;
    assert_eq!(cb, 200);
    let blue_rec: ApiSuccessEnvelope<CoalitionRunRecord> =
        serde_json::from_str(&bb).expect("blue rec");
    assert!(blue_rec
        .data
        .allocated_forces
        .iter()
        .all(|a| a.faction_id == 1));
    assert!(
        blue_rec.data.scenario.sides[1].commitments.is_empty(),
        "Blue must not see Side B commitments"
    );
    assert!(blue_rec
        .data
        .sweep_report
        .side_b_branch_loss_quantiles
        .is_empty());
    assert!(blue_rec
        .data
        .sweep_report
        .country_loss_quantiles
        .iter()
        .all(|c| c.side_index == 0));
    assert!(blue_rec.data.aar_markdown.contains("SL-13"));

    let (cg, bg) = http_req(
        addr,
        &format!("GET /api/v1/runs/{}?role=GreenNeutral", wc_base.data.run_id),
        "",
    )
    .await;
    assert_eq!(cg, 200);
    let obs_rec: ApiSuccessEnvelope<CoalitionRunRecord> =
        serde_json::from_str(&bg).expect("obs rec");
    assert!(obs_rec.data.allocated_forces.is_empty());
    assert!(obs_rec
        .data
        .sweep_report
        .side_a_branch_loss_quantiles
        .is_empty());
    assert!(obs_rec
        .data
        .sweep_report
        .side_b_branch_loss_quantiles
        .is_empty());

    // 3. Launch stronger candidate COA & test POST /api/v1/runs/compare
    let (c2, b2) = http_req(
        addr,
        "POST /api/v1/scenarios/coalition?role=WhiteCellAdjudicator",
        &launch_body("coa_surge", "Reinforced Surge", 0.70, 202601),
    )
    .await;
    assert_eq!(c2, 200);
    let wc_cand: ApiSuccessEnvelope<CoalitionRunRecord> =
        serde_json::from_str(&b2).expect("wc cand");

    let cmp_req = json!({
        "baseline_run_id": wc_base.data.run_id,
        "candidate_run_id": wc_cand.data.run_id
    })
    .to_string();
    let (cc, bc) = http_req(
        addr,
        "POST /api/v1/runs/compare?role=WhiteCellAdjudicator",
        &cmp_req,
    )
    .await;
    assert_eq!(cc, 200, "compare failed: {bc}");
    let cmp: ApiSuccessEnvelope<CoaCompareResp> = serde_json::from_str(&bc).expect("parse compare");
    assert!(
        cmp.data.side_a_p50_loss_delta < 0.0,
        "surge COA must reduce Side A median loss"
    );
    assert!(!cmp.data.branch_loss_p50_deltas.is_empty());

    // BlueCommand compare must redact Side B deltas (SL-13)
    let (ccb, bcb) = http_req(addr, "POST /api/v1/runs/compare?role=BlueCommand", &cmp_req).await;
    assert_eq!(ccb, 200);
    let cmp_blue: ApiSuccessEnvelope<CoaCompareResp> =
        serde_json::from_str(&bcb).expect("blue cmp");
    assert!((cmp_blue.data.side_b_p50_loss_delta - 0.0).abs() < 1e-12);
    assert!(cmp_blue
        .data
        .branch_loss_p50_deltas
        .iter()
        .all(|d| d.side_index == 0));

    // 4. OBS-18-6: Replication verifies bundled_snapshot_sha256_hex parity
    let (pkc, pkb) = http_req(
        addr,
        &format!(
            "GET /api/v1/runs/{}/replication-package?role=WhiteCellAdjudicator",
            wc_base.data.run_id
        ),
        "",
    )
    .await;
    assert_eq!(pkc, 200);
    let pkg_env: ApiSuccessEnvelope<ReplicationPackageDto> =
        serde_json::from_str(&pkb).expect("pkg");
    let (rc1, rb1) = http_req(
        addr,
        "POST /api/v1/runs/replicate?role=WhiteCellAdjudicator",
        &serde_json::to_string(&pkg_env.data).unwrap(),
    )
    .await;
    assert_eq!(rc1, 200);
    let rep_ok: ApiSuccessEnvelope<ReplicationVerifyResp> =
        serde_json::from_str(&rb1).expect("rep ok");
    assert!(rep_ok.data.bit_identical && rep_ok.data.snapshot_sha256_matched);

    let mut tampered = pkg_env.data;
    tampered.bundled_snapshot_sha256_hex = "f".repeat(64);
    let (rc2, rb2) = http_req(
        addr,
        "POST /api/v1/runs/replicate?role=WhiteCellAdjudicator",
        &serde_json::to_string(&tampered).unwrap(),
    )
    .await;
    assert_eq!(rc2, 200);
    let rep_mismatch: ApiSuccessEnvelope<ReplicationVerifyResp> =
        serde_json::from_str(&rb2).expect("rep mis");
    assert!(
        !rep_mismatch.data.snapshot_sha256_matched,
        "tampered snapshot hash must report mismatch"
    );
}
