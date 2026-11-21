#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 20 (`RS-T07`) Real-Socket Research Export Endpoint (`csv`, `parquet`, `latex`, `markdown`) & `SL-13` Audit.

use cloud_gateway::{
    api::ApiSuccessEnvelope, build_gateway_router, coalition_types::CoalitionRunRecord,
    GatewayAppState,
};
use serde_json::json;
use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

async fn http_raw(addr: SocketAddr, method_path: &str, body: &str) -> (u16, Vec<u8>) {
    let req = format!(
        "{method_path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut s = TcpStream::connect(addr).await.expect("connect");
    s.write_all(req.as_bytes()).await.expect("write");
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).await.expect("read");
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("http separator");
    let hdr = String::from_utf8_lossy(&raw[..split]);
    let code = hdr
        .split_whitespace()
        .nth(1)
        .expect("code")
        .parse()
        .expect("u16");
    (code, raw[split + 4..].to_vec())
}

#[tokio::test]
async fn exports_csv_parquet_latex_markdown_and_enforces_sl13_redaction() {
    let l = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = l.local_addr().expect("addr");
    tokio::spawn(async move {
        let _ = axum::serve(l, build_gateway_router(GatewayAppState::default())).await;
    });

    let launch = json!({
        "scenario_id": "p20_exp_api", "name": "Export Audit Scenario",
        "session_purpose": "Evaluation", "theater_ref": "suwalki_baltic",
        "as_of_year": 2025, "master_seed": 202607, "campaign_ticks": 2, "mc_runs": 24,
        "sides": [
            {
                "side_id": "side_a", "name": "NATO", "faction_id": 1, "lead_nation": "USA",
                "members": ["USA", "POL"],
                "commitments": [{ "iso3": "USA", "front_id": "suwalki_baltic", "equipment_class": "MultiroleFighter", "committed_share": 0.30 }],
                "interoperability_factor": { "value": 0.9, "low": 0.8, "high": 0.95, "source_id": "SRC-T", "locator": "p20", "retrieved_on": "2026-11-21", "confidence": "Likely", "tier": "ANALYST_AUTHORED" },
                "will_to_fight_breakpoint": { "value": 0.4, "low": 0.3, "high": 0.5, "source_id": "SRC-T", "locator": "p20", "retrieved_on": "2026-11-21", "confidence": "Likely", "tier": "ANALYST_AUTHORED" }
            },
            {
                "side_id": "side_b", "name": "East", "faction_id": 2, "lead_nation": "RUS",
                "members": ["RUS"],
                "commitments": [{ "iso3": "RUS", "front_id": "suwalki_baltic", "equipment_class": "MainBattleTank", "committed_share": 0.35 }],
                "interoperability_factor": { "value": 0.85, "low": 0.75, "high": 0.92, "source_id": "SRC-T", "locator": "p20", "retrieved_on": "2026-11-21", "confidence": "Likely", "tier": "ANALYST_AUTHORED" },
                "will_to_fight_breakpoint": { "value": 0.38, "low": 0.28, "high": 0.48, "source_id": "SRC-T", "locator": "p20", "retrieved_on": "2026-11-21", "confidence": "Likely", "tier": "ANALYST_AUTHORED" }
            }
        ],
        "neutrals": []
    })
    .to_string();

    let (c, b) = http_raw(
        addr,
        "POST /api/v1/scenarios/coalition?role=WhiteCellAdjudicator",
        &launch,
    )
    .await;
    assert_eq!(c, 200);
    let rec: ApiSuccessEnvelope<CoalitionRunRecord> = serde_json::from_slice(&b).expect("run");
    let id = &rec.data.run_id;

    let (c_csv, b_csv) = http_raw(
        addr,
        &format!("GET /api/v1/runs/{id}/export?role=WhiteCellAdjudicator&format=csv"),
        "",
    )
    .await;
    assert_eq!(c_csv, 200);
    let csv_txt = String::from_utf8(b_csv).expect("utf8 csv");
    assert!(
        csv_txt.contains("side_a_branch,AirForce")
            && csv_txt.contains("side_b_branch,GroundForces")
    );

    // SL-13: BlueCommand export must omit side_b_branch rows!
    let (c_blue, b_blue) = http_raw(
        addr,
        &format!("GET /api/v1/runs/{id}/export?role=BlueCommand&format=csv"),
        "",
    )
    .await;
    assert_eq!(c_blue, 200);
    let blue_txt = String::from_utf8(b_blue).expect("utf8 blue csv");
    assert!(blue_txt.contains("side_a_branch") && !blue_txt.contains("side_b_branch"));

    let (c_tex, b_tex) = http_raw(
        addr,
        &format!("GET /api/v1/runs/{id}/export?role=WhiteCellAdjudicator&format=latex"),
        "",
    )
    .await;
    assert_eq!(c_tex, 200);
    assert!(String::from_utf8(b_tex).expect("tex").contains("\\toprule"));

    let (c_md, b_md) = http_raw(
        addr,
        &format!("GET /api/v1/runs/{id}/export?role=WhiteCellAdjudicator&format=markdown"),
        "",
    )
    .await;
    assert_eq!(c_md, 200);
    assert!(String::from_utf8(b_md)
        .expect("md")
        .contains("# Research Export:"));

    let (c_pq, b_pq) = http_raw(
        addr,
        &format!("GET /api/v1/runs/{id}/export?role=WhiteCellAdjudicator&format=parquet"),
        "",
    )
    .await;
    assert_eq!(c_pq, 200);
    assert!(
        b_pq.len() > 64 && &b_pq[0..4] == b"PAR1",
        "Parquet export must start with PAR1"
    );

    let (c_bad, _) = http_raw(
        addr,
        &format!("GET /api/v1/runs/{id}/export?role=WhiteCellAdjudicator&format=xlsx"),
        "",
    )
    .await;
    assert_eq!(c_bad, 400);
}
