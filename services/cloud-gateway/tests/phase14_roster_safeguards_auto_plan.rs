#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 14 Real-Socket Integration Audit (`D-033` / `UX-T03`):
//! 1. `SG-5` (`ROSTER_INCOMPLETE`): `auto_belligerents = false` with an empty side returns `422 ROSTER_INCOMPLETE`
//!    and never silently substitutes auto-solved belligerents.
//! 2. `SG-8` (Order-Independent Scenario Seed): permutations of non-lead coalition members produce the exact same
//!    `master_seed`, while promoting a new lead nation produces a distinct `master_seed`.
//! 3. `SG-9` (`complete_allies = true`): completes treaty allies and buffer neutrals around user-pinned countries
//!    without moving, demoting, or removing any pinned country.

use cloud_gateway::{
    api::ApiSuccessEnvelope, build_gateway_router, tier_a_and_local_api::CoherentAutoPlanResp,
    GatewayAppState,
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

async fn call_raw(addr: SocketAddr, method_path: &str, body: serde_json::Value) -> (u16, String) {
    let payload = body.to_string();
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
    (status, resp_body.to_string())
}

async fn call_ok<T: DeserializeOwned>(
    addr: SocketAddr,
    method_path: &str,
    body: serde_json::Value,
) -> T {
    let (status, resp_body) = call_raw(addr, method_path, body).await;
    assert_eq!(status, 200, "unexpected HTTP {status}: {resp_body}");
    let env: ApiSuccessEnvelope<T> = serde_json::from_str(&resp_body).expect("valid envelope");
    assert_eq!(env.status, "ok");
    env.data
}

#[tokio::test]
async fn sg5_sg8_and_sg9_party_safeguards_hold_over_http() {
    let addr = spawn_server(GatewayAppState::default()).await;
    let endpoint = "POST /api/v1/coalitions/auto-plan?role=WhiteCellAdjudicator";

    // 1. SG-5: Manual roster with an empty side MUST return HTTP 422 ROSTER_INCOMPLETE (never auto-substitute).
    for (sa, sb) in [(vec!["USA", "POL"], vec![]), (vec![], vec!["RUS"])] {
        let (status, body) = call_raw(
            addr,
            endpoint,
            json!({
                "as_of_year": 2025,
                "focus_iso3": "USA",
                "auto_belligerents": false,
                "complete_allies": false,
                "current_side_a": sa,
                "current_side_b": sb,
                "current_neutrals": ["FIN"],
                "auto_theater": true,
                "current_theater_ref": "",
                "auto_force_branches": [],
                "auto_run_params": true
            }),
        )
        .await;
        assert_eq!(status, 422, "SG-5 expected HTTP 422, got {status}: {body}");
        let err_val: serde_json::Value = serde_json::from_str(&body).expect("err json");
        assert_eq!(err_val["code"], "ROSTER_INCOMPLETE");
    }

    // 2. SG-8: Same members in different order with the same lead MUST produce identical master_seed.
    let plan_order_1: CoherentAutoPlanResp = call_ok(
        addr,
        endpoint,
        json!({
            "as_of_year": 2025,
            "focus_iso3": "USA",
            "auto_belligerents": false,
            "current_side_a": ["USA", "POL", "LTU", "EST", "GBR"],
            "current_side_b": ["RUS", "BLR"],
            "current_neutrals": ["FIN"],
            "auto_theater": true,
            "current_theater_ref": "",
            "auto_force_branches": [],
            "auto_run_params": true
        }),
    )
    .await;

    let plan_order_2: CoherentAutoPlanResp = call_ok(
        addr,
        endpoint,
        json!({
            "as_of_year": 2025,
            "focus_iso3": "USA",
            "auto_belligerents": false,
            "current_side_a": ["USA", "GBR", "EST", "POL", "LTU"],
            "current_side_b": ["RUS", "BLR"],
            "current_neutrals": ["FIN"],
            "auto_theater": true,
            "current_theater_ref": "",
            "auto_force_branches": [],
            "auto_run_params": true
        }),
    )
    .await;
    assert_eq!(
        plan_order_1.master_seed, plan_order_2.master_seed,
        "SG-8 requires identical master_seed across non-lead member permutations"
    );

    let plan_different_lead: CoherentAutoPlanResp = call_ok(
        addr,
        endpoint,
        json!({
            "as_of_year": 2025,
            "focus_iso3": "POL",
            "auto_belligerents": false,
            "current_side_a": ["POL", "USA", "LTU", "EST", "GBR"],
            "current_side_b": ["RUS", "BLR"],
            "current_neutrals": ["FIN"],
            "auto_theater": true,
            "current_theater_ref": "",
            "auto_force_branches": [],
            "auto_run_params": true
        }),
    )
    .await;
    assert_ne!(
        plan_order_1.master_seed, plan_different_lead.master_seed,
        "Changing coalition lead nation should reflect distinct lead key"
    );

    // 3. SG-9: Complete with allies preserves pinned leads & members, adds treaty allies, and keeps disjointness.
    let completed: CoherentAutoPlanResp = call_ok(
        addr,
        endpoint,
        json!({
            "as_of_year": 2025,
            "focus_iso3": "JPN",
            "auto_belligerents": false,
            "complete_allies": true,
            "current_side_a": ["JPN", "AUS"],
            "current_side_b": ["CHN"],
            "current_neutrals": ["SGP"],
            "auto_theater": true,
            "current_theater_ref": "",
            "auto_force_branches": [],
            "auto_run_params": true
        }),
    )
    .await;

    assert_eq!(
        completed.side_a_iso3[0], "JPN",
        "pinned Side A lead preserved"
    );
    assert!(
        completed.side_a_iso3.contains(&"AUS".to_string()),
        "pinned AUS preserved on Side A"
    );
    assert!(
        completed.side_a_iso3.len() > 2,
        "SG-9 must add treaty allies to Side A, got {:?}",
        completed.side_a_iso3
    );
    assert!(
        completed.side_a_iso3.contains(&"USA".to_string()),
        "SG-9 should add US-Japan treaty ally USA to Side A, got {:?}",
        completed.side_a_iso3
    );
    assert_eq!(
        completed.side_b_iso3[0], "CHN",
        "pinned Side B lead preserved"
    );
    assert!(
        completed.neutrals_iso3.contains(&"SGP".to_string()),
        "pinned neutral SGP preserved"
    );
    for a in &completed.side_a_iso3 {
        assert!(
            !completed.side_b_iso3.contains(a),
            "A/B disjointness on {a}"
        );
        assert!(
            !completed.neutrals_iso3.contains(a),
            "A/N disjointness on {a}"
        );
    }
    for b in &completed.side_b_iso3 {
        assert!(
            !completed.neutrals_iso3.contains(b),
            "B/N disjointness on {b}"
        );
    }
}
