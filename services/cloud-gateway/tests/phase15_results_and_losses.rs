#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 15 (`D-034`, `UX-T08`) Real-Socket Integration Verification:
//! 1. Unmasked conventional victory/advantage probabilities (`conventional_outcome_probabilities`)
//!    alongside `D-019` nuclear escalation standoff (`regime_probabilities`), plus modal combat power.
//! 2. `WhiteCellAdjudicator` live hull losses (`own_losses`) computed from `truth_units` while
//!    preserving `SL-13` ground-truth redaction for `BlueCommand` / `RedCommand`.

use cloud_gateway::{
    build_gateway_router, coalition_engine::execute_coalition_campaign,
    coalition_types::LaunchCoalitionScenarioReq, GatewayAppState,
};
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
        locator: "phase15-test".to_string(),
        retrieved_on: "2026-11-14".to_string(),
        confidence: SourceConfidence::Likely,
        tier: DataSourceTier::AnalystAuthored,
        as_of_year: Some(2025),
        notes: None,
    }
}

async fn http_req(addr: SocketAddr, method_path: &str, body: &str) -> (u16, String) {
    let req = format!(
        "{method_path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut s = TcpStream::connect(addr).await.expect("connect test socket");
    s.write_all(req.as_bytes()).await.expect("write request");
    let mut raw = String::new();
    s.read_to_string(&mut raw).await.expect("read response");
    let (hdr, resp_body) = raw.split_once("\r\n\r\n").expect("valid HTTP response");
    let status = hdr
        .split_whitespace()
        .nth(1)
        .expect("HTTP status token")
        .parse::<u16>()
        .expect("numeric HTTP status");
    (status, resp_body.to_string())
}

#[tokio::test]
async fn d034_conventional_victory_odds_unmasked_under_d019_and_white_cell_losses_tracked() {
    let state = GatewayAppState::from_theater_or_default(Some("suwalki_baltic"));
    let snap = {
        let store = state.coalition.read().await;
        store.snapshots.get(&2025).expect("2025 snapshot").clone()
    };

    let classes = [
        AggregateEquipmentClass::MainBattleTank,
        AggregateEquipmentClass::InfantryFightingVehicleApc,
        AggregateEquipmentClass::SelfPropelledArtillery,
        AggregateEquipmentClass::MultiroleFighter,
        AggregateEquipmentClass::LongRangeSam,
    ];
    let mk_side = |id: &str, fac: u16, members: &[&str], share: f64| {
        let mut commitments = Vec::new();
        for m in members {
            if let Some(inv) = snap.inventories.get(*m) {
                for e in &inv.entries {
                    if classes.contains(&e.equipment_class) {
                        commitments.push(FrontClassCommitment {
                            iso3: (*m).to_string(),
                            front_id: "suwalki_baltic".to_string(),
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
    };

    let run = execute_coalition_campaign(
        &state,
        LaunchCoalitionScenarioReq {
            scenario_id: "d034_nato_vs_rus".to_string(),
            name: "D-034 Conventional Victory Odds & Losses".to_string(),
            session_purpose: SessionPurposeKind::SystemExploration,
            theater_ref: "suwalki_baltic".to_string(),
            as_of_year: Some(2025),
            is_backcast: Some(false),
            historical_comparison_note: None,
            master_seed: 2026_1114,
            campaign_ticks: Some(10),
            campaign_horizon_hours: None,
            mc_runs: Some(120),
            enable_extended_umbrella: Some(true),
            sides: vec![
                mk_side("side_a", 1, &["USA", "POL", "DEU", "GBR", "FRA"], 0.65),
                mk_side("side_b", 2, &["RUS", "BLR"], 0.35),
            ],
            neutrals: vec!["FIN".to_string()],
            tier_a_inventories_json: vec![],
        },
        "WhiteCellAdjudicator",
    )
    .await
    .expect("campaign executes");

    let sw = &run.sweep_report;
    let conv_sum: f64 = sw.conventional_outcome_probabilities.values().sum();
    assert!(
        (conv_sum - 1.0).abs() < 1e-9,
        "conventional outcome probabilities must sum to 1.0, got {conv_sum}"
    );
    let conv_a = sw
        .conventional_outcome_probabilities
        .get("SideAConventionalAdvantage")
        .copied()
        .unwrap_or(0.0);
    assert!(
        conv_a > 0.70,
        "unmasked Side A conventional victory/advantage probability must be > 0.70, got {conv_a}"
    );
    assert!(
        sw.side_a_combat_power_mode > sw.side_b_combat_power_mode,
        "modal combat power must reflect Side A superiority"
    );
    assert!(
        run.aar_markdown
            .contains("Conventional `SideAConventionalAdvantage`"),
        "AAR markdown must include unmasked conventional outcome odds"
    );

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        let _ = axum::serve(listener, build_gateway_router(state)).await;
    });

    // Advance tactical salvos so real hull losses accrue, then verify WhiteCellAdjudicator own_losses
    let (step_code, _) = http_req(
        addr,
        "POST /api/v1/step?role=WhiteCellAdjudicator",
        r#"{"dt_s":45.0,"steps":4,"ai_opponent":true}"#,
    )
    .await;
    assert_eq!(step_code, 200);

    let (wc_code, wc_body) = http_req(addr, "GET /api/v1/cop?role=WhiteCellAdjudicator", "").await;
    assert_eq!(wc_code, 200);
    let json_wc: serde_json::Value = serde_json::from_str(&wc_body).expect("json wc");
    let truth = json_wc["data"]["truth_units"]
        .as_array()
        .expect("WhiteCell truth_units array");
    let expected_losses: u64 = truth
        .iter()
        .map(|u| {
            let init = u["initial_hulls"].as_u64().unwrap_or(0);
            let cur = u["hull_count"].as_u64().unwrap_or(0);
            init.saturating_sub(cur)
        })
        .sum();
    assert_eq!(
        json_wc["data"]["own_losses"].as_u64().unwrap_or(0),
        expected_losses,
        "WhiteCell own_losses must equal total hull losses across truth_units"
    );

    let (blue_code, blue_body) = http_req(addr, "GET /api/v1/cop?role=BlueCommand", "").await;
    assert_eq!(blue_code, 200);
    assert!(
        !blue_body.contains("truth_units"),
        "SL-13: BlueCommand JSON must completely omit truth_units"
    );
    let json_blue: serde_json::Value = serde_json::from_str(&blue_body).expect("json blue");
    assert!(
        json_blue["data"]["truth_units"].is_null(),
        "SL-13: BlueCommand must never receive truth_units"
    );
}
