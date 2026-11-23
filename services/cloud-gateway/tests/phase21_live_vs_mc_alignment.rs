#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 21 (`RM-T03`, `OBS-17-1`, `OBS-20-10`) Live Playthrough vs Operational MC Alignment Audit.
//! Runs both the coupled `H+2h` operational campaign Monte Carlo and a 2-hour (`24 x 300s`) live
//! Ring 1B `DeterministicWorldEcs` playthrough on the same scenario and checks directional & loss coherence.

use cloud_gateway::{
    api::ApiSuccessEnvelope, build_gateway_router, coalition_types::CoalitionRunRecord,
    wargame_types::CopResponseData, GatewayAppState,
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

async fn http_str(addr: SocketAddr, method_path: &str, body: &str) -> (u16, String) {
    let req = format!(
        "{method_path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut s = TcpStream::connect(addr).await.expect("connect");
    s.write_all(req.as_bytes()).await.expect("write");
    let mut raw = String::new();
    s.read_to_string(&mut raw).await.expect("read");
    let (hdr, resp) = raw.split_once("\r\n\r\n").expect("split");
    let code = hdr
        .split_whitespace()
        .nth(1)
        .expect("code")
        .parse()
        .expect("u16");
    (code, resp.to_string())
}

#[tokio::test]
async fn obs17_1_and_obs20_10_h2h_operational_mc_and_live_playthrough_agree_in_direction_and_scale()
{
    let addr = spawn_gw().await;

    // Launch a 2-hour (`24` steps x `300s` = `7200s`) asymmetric conventional engagement matched to `campaign_horizon_hours: 2.0`
    let req = json!({
        "scenario_id": "p21_live_mc_align",
        "name": "H+2h Live vs MC Alignment",
        "session_purpose": "Evaluation",
        "theater_ref": "suwalki_baltic",
        "as_of_year": 2025,
        "master_seed": 2026_1122,
        "campaign_ticks": 24,
        "campaign_horizon_hours": 2.0,
        "mc_runs": 64,
        "enable_extended_umbrella": false,
        "sides": [
            {
                "side_id": "side_a", "name": "Side A Superior", "faction_id": 1, "lead_nation": "USA",
                "members": ["USA", "POL"],
                "commitments": [
                    { "iso3": "USA", "front_id": "suwalki_baltic", "equipment_class": "MultiroleFighter", "committed_share": 0.45 },
                    { "iso3": "USA", "front_id": "suwalki_baltic", "equipment_class": "StrikeBomberConventional", "committed_share": 0.50 },
                    { "iso3": "USA", "front_id": "suwalki_baltic", "equipment_class": "AewAndIsrAircraft", "committed_share": 0.50 },
                    { "iso3": "POL", "front_id": "suwalki_baltic", "equipment_class": "LongRangeSam", "committed_share": 0.65 },
                    { "iso3": "POL", "front_id": "suwalki_baltic", "equipment_class": "ArmedUcavDroneWing", "committed_share": 0.55 }
                ],
                "interoperability_factor": { "value": 0.92, "low": 0.86, "high": 0.96, "source_id": "SRC-TEST", "locator": "p21", "retrieved_on": "2026-11-22", "confidence": "High", "tier": "ANALYST_AUTHORED" },
                "will_to_fight_breakpoint": { "value": 0.40, "low": 0.32, "high": 0.48, "source_id": "SRC-TEST", "locator": "p21", "retrieved_on": "2026-11-22", "confidence": "High", "tier": "ANALYST_AUTHORED" }
            },
            {
                "side_id": "side_b", "name": "Side B Outnumbered", "faction_id": 2, "lead_nation": "BLR",
                "members": ["BLR"],
                "commitments": [
                    { "iso3": "BLR", "front_id": "suwalki_baltic", "equipment_class": "MultiroleFighter", "committed_share": 0.65 },
                    { "iso3": "BLR", "front_id": "suwalki_baltic", "equipment_class": "LongRangeSam", "committed_share": 0.60 },
                    { "iso3": "BLR", "front_id": "suwalki_baltic", "equipment_class": "ShortMediumRangeSam", "committed_share": 0.60 },
                    { "iso3": "BLR", "front_id": "suwalki_baltic", "equipment_class": "ArmedUcavDroneWing", "committed_share": 0.55 }
                ],
                "interoperability_factor": { "value": 0.82, "low": 0.74, "high": 0.88, "source_id": "SRC-TEST", "locator": "p21", "retrieved_on": "2026-11-22", "confidence": "High", "tier": "ANALYST_AUTHORED" },
                "will_to_fight_breakpoint": { "value": 0.36, "low": 0.28, "high": 0.44, "source_id": "SRC-TEST", "locator": "p21", "retrieved_on": "2026-11-22", "confidence": "High", "tier": "ANALYST_AUTHORED" }
            }
        ],
        "neutrals": []
    })
    .to_string();

    let (c, b) = http_str(
        addr,
        "POST /api/v1/scenarios/coalition?role=WhiteCellAdjudicator",
        &req,
    )
    .await;
    assert_eq!(c, 200, "launch failed: {b}");
    let run_env: ApiSuccessEnvelope<CoalitionRunRecord> = serde_json::from_str(&b).unwrap();
    let sw = &run_env.data.sweep_report;

    let (_, cop_b) = http_str(addr, "GET /api/v1/cop?role=WhiteCellAdjudicator", "").await;
    let cop: ApiSuccessEnvelope<CopResponseData> = serde_json::from_str(&cop_b).unwrap();
    let live = cop.data.live_outcome.expect("live outcome");
    assert!(
        (live.sim_elapsed_seconds - 7_200.0).abs() < 1.0,
        "24 steps of 300s must reach H+2:00 (7200s)"
    );

    // Directional agreement: Side A suffers lower loss ratio than Side B in BOTH operational MC and live playthrough
    let mc_a_med = sw.side_a_loss_ratio_p10_p50_p90[1];
    let mc_b_med = sw.side_b_loss_ratio_p10_p50_p90[1];
    assert!(
        mc_a_med < mc_b_med,
        "MC at H+2h must favor Side A ({mc_a_med:.4} vs {mc_b_med:.4})"
    );
    assert!(
        live.side_a.loss_ratio < live.side_b.loss_ratio,
        "Live playthrough at H+2h must also favor Side A ({:.4} vs {:.4})",
        live.side_a.loss_ratio,
        live.side_b.loss_ratio
    );
    // H+2h opening engagement MC median loss must remain bounded (< 25% for dominant side), not a full-war wipeout
    assert!(
        mc_a_med < 0.25,
        "H+2h MC loss for dominant Side A must reflect a 2-hour opening engagement, got {mc_a_med:.4}"
    );
}
