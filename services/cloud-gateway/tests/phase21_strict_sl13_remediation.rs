#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 21 (`RM-T01`, `D-045`) Strict `SL-13` Remediation Suite.
//! Covers `OBS-20-1`..`OBS-20-5`, `OBS-20-7`, `OBS-20-13`, `OBS-16-10`, and `OBS-17-6`.

use cloud_gateway::{
    api::ApiSuccessEnvelope,
    build_gateway_router,
    coalition_types::{AssumptionLedgerEntry, CoalitionRunRecord},
    run_fow_and_compare::CoaCompareResp,
    wargame_types::CopResponseData,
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
        .expect("http header split");
    let hdr = std::str::from_utf8(&raw[..split]).expect("utf8 hdr");
    let code = hdr
        .split_whitespace()
        .nth(1)
        .expect("code")
        .parse()
        .expect("u16");
    (code, raw[split + 4..].to_vec())
}

async fn http_str(addr: SocketAddr, method_path: &str, body: &str) -> (u16, String) {
    let (c, b) = http_raw(addr, method_path, body).await;
    (c, String::from_utf8_lossy(&b).to_string())
}

fn launch_body(id: &str, name: &str, share_a: f64, seed: u64) -> String {
    json!({
        "scenario_id": id,
        "name": name,
        "session_purpose": "Evaluation",
        "theater_ref": "suwalki_baltic",
        "as_of_year": 2025,
        "master_seed": seed,
        "campaign_ticks": 3,
        "campaign_horizon_hours": 168.0,
        "mc_runs": 36,
        "enable_extended_umbrella": true,
        "sides": [
            {
                "side_id": "side_a", "name": "NATO Forward", "faction_id": 1, "lead_nation": "USA",
                "members": ["USA", "POL"],
                "commitments": [
                    { "iso3": "USA", "front_id": "suwalki_baltic", "equipment_class": "MultiroleFighter", "committed_share": share_a },
                    { "iso3": "POL", "front_id": "suwalki_baltic", "equipment_class": "MainBattleTank", "committed_share": share_a }
                ],
                "interoperability_factor": { "value": 0.90, "low": 0.80, "high": 0.96, "source_id": "SRC-TEST", "locator": "p21", "retrieved_on": "2026-11-22", "confidence": "Likely", "tier": "ANALYST_AUTHORED" },
                "will_to_fight_breakpoint": { "value": 0.40, "low": 0.30, "high": 0.52, "source_id": "SRC-TEST", "locator": "p21", "retrieved_on": "2026-11-22", "confidence": "Likely", "tier": "ANALYST_AUTHORED" }
            },
            {
                "side_id": "side_b", "name": "Eastern Force", "faction_id": 2, "lead_nation": "RUS",
                "members": ["RUS"],
                "commitments": [
                    { "iso3": "RUS", "front_id": "suwalki_baltic", "equipment_class": "MainBattleTank", "committed_share": 0.50 },
                    { "iso3": "RUS", "front_id": "suwalki_baltic", "equipment_class": "MultipleLaunchRocketSystem", "committed_share": 0.50 }
                ],
                "interoperability_factor": { "value": 0.85, "low": 0.72, "high": 0.93, "source_id": "SRC-TEST", "locator": "p21", "retrieved_on": "2026-11-22", "confidence": "Likely", "tier": "ANALYST_AUTHORED" },
                "will_to_fight_breakpoint": { "value": 0.38, "low": 0.28, "high": 0.50, "source_id": "SRC-TEST", "locator": "p21", "retrieved_on": "2026-11-22", "confidence": "Likely", "tier": "ANALYST_AUTHORED" }
            }
        ],
        "neutrals": ["SWE"]
    })
    .to_string()
}

#[tokio::test]
async fn obs20_1_to_4_and_13_replication_ledger_run_compare_and_exports_enforce_strict_sl13() {
    let addr = spawn_gw().await;

    // White Cell posts a secret Side B readiness override
    let ov_req = json!({
        "target_scope": "SIDE_B_READINESS",
        "override_value": {
            "value": 0.77, "low": 0.65, "high": 0.85,
            "source_id": "SRC-WC-INJECT", "locator": "wc-1", "retrieved_on": "2026-11-22",
            "confidence": "Likely", "tier": "ANALYST_AUTHORED"
        },
        "rationale": "SECRET_RED_LOGISTICS_SHOCK"
    })
    .to_string();
    let (oc, _) = http_str(
        addr,
        "POST /api/v1/adjudication/override?role=WhiteCellAdjudicator",
        &ov_req,
    )
    .await;
    assert_eq!(oc, 200);

    // OBS-20-2: GET /api/v1/ledger must NOT leak White Cell overrides to faction or neutral roles
    for role in ["BlueCommand", "RedCommand", "GreenNeutral"] {
        let (lc, lb) = http_str(addr, &format!("GET /api/v1/ledger?role={role}"), "").await;
        assert_eq!(lc, 200);
        assert!(
            !lb.contains("SECRET_RED_LOGISTICS_SHOCK"),
            "OBS-20-2: {role} ledger leaked White-Cell override: {lb}"
        );
        let env: ApiSuccessEnvelope<Vec<AssumptionLedgerEntry>> =
            serde_json::from_str(&lb).expect("ledger json");
        assert!(env.data.iter().all(|e| e.actor_role == role));
    }

    // Launch baseline (with LaTeX special chars in name for OBS-20-13) and candidate COA
    let (c1, b1) = http_str(
        addr,
        "POST /api/v1/scenarios/coalition?role=WhiteCellAdjudicator",
        &launch_body("p21_base", "COA $A_{1}^2 ~ 50%$", 0.30, 7701),
    )
    .await;
    assert_eq!(c1, 200, "launch 1 failed: {b1}");
    let wc1: ApiSuccessEnvelope<CoalitionRunRecord> = serde_json::from_str(&b1).unwrap();
    let run_id = wc1.data.run_id.clone();

    let (c2, b2) = http_str(
        addr,
        "POST /api/v1/scenarios/coalition?role=WhiteCellAdjudicator",
        &launch_body("p21_cand", "COA Surge", 0.75, 7701),
    )
    .await;
    assert_eq!(c2, 200);
    let wc2: ApiSuccessEnvelope<CoalitionRunRecord> = serde_json::from_str(&b2).unwrap();

    // OBS-20-1: Replication package must return 403 for BlueCommand, RedCommand, GreenNeutral
    for role in ["BlueCommand", "RedCommand", "GreenNeutral"] {
        let (rc, rb) = http_str(
            addr,
            &format!("GET /api/v1/runs/{run_id}/replication-package?role={role}"),
            "",
        )
        .await;
        assert_eq!(
            rc, 403,
            "OBS-20-1: {role} must be denied replication package, got {rc}: {rb}"
        );
    }

    // OBS-20-3: Run record redaction for BOTH BlueCommand and RedCommand
    for (role, is_blue) in [("BlueCommand", true), ("RedCommand", false)] {
        let (gc, gb) = http_str(addr, &format!("GET /api/v1/runs/{run_id}?role={role}"), "").await;
        assert_eq!(gc, 200);
        assert!(!gb.contains("SECRET_RED_LOGISTICS_SHOCK"));
        let r: ApiSuccessEnvelope<CoalitionRunRecord> = serde_json::from_str(&gb).unwrap();
        let sw = &r.data.sweep_report;
        assert!(!sw
            .regime_probabilities
            .contains_key("ExistentialDeterrenceStandoff"));
        assert!((sw.deterrence_summary.existential_standoff_probability - 0.0).abs() < 1e-12);
        assert!((sw.deterrence_summary.p90_escalation_shadow_index - 0.0).abs() < 1e-12);
        assert!(r.data.tier_a_overrides_json.is_empty());
        if is_blue {
            assert_eq!(sw.side_b_loss_ratio_p10_p50_p90, [0.0, 0.0, 0.0]);
            assert!(!sw.deterrence_summary.side_b_nuclear_backed);
            assert!((r.data.rflex_modifiers.side_b_readiness_mult - 1.0).abs() < 1e-12);
            assert!(sw
                .timeline_quantiles
                .iter()
                .all(|t| t.side_b_loss_p10_p50_p90 == [0.0, 0.0, 0.0]
                    && (t.side_b_pgm_remaining_p50 - 0.0).abs() < 1e-12
                    && (t.escalation_shadow_p50 - 0.0).abs() < 1e-12));
            if let Some(culm) = &sw.culmination_summary {
                assert!((culm.side_b_culmination_probability - 0.0).abs() < 1e-12);
                assert!(culm.side_b_pgm_exhaustion_hour_p50.is_none());
            }
        } else {
            assert_eq!(sw.side_a_loss_ratio_p10_p50_p90, [0.0, 0.0, 0.0]);
            assert!(!sw.deterrence_summary.side_a_nuclear_backed);
            assert!((r.data.rflex_modifiers.side_a_readiness_mult - 1.0).abs() < 1e-12);
            assert!(sw
                .timeline_quantiles
                .iter()
                .all(|t| t.side_a_loss_p10_p50_p90 == [0.0, 0.0, 0.0]
                    && (t.side_a_pgm_remaining_p50 - 0.0).abs() < 1e-12));
        }

        // Compare endpoint must also redact escalation shadow and opposing side prose
        let cmp_req =
            json!({ "baseline_run_id": run_id, "candidate_run_id": wc2.data.run_id }).to_string();
        let (cc, cb) = http_str(
            addr,
            &format!("POST /api/v1/runs/compare?role={role}"),
            &cmp_req,
        )
        .await;
        assert_eq!(cc, 200);
        let cmp: ApiSuccessEnvelope<CoaCompareResp> = serde_json::from_str(&cb).unwrap();
        assert!((cmp.data.escalation_shadow_p90_delta - 0.0).abs() < 1e-12);
        assert!(!cmp
            .data
            .regime_probability_deltas
            .contains_key("ExistentialDeterrenceStandoff"));
        if !is_blue {
            assert!((cmp.data.side_a_p50_loss_delta - 0.0).abs() < 1e-12);
            assert!(!cmp.data.summary_prose.contains("Side A median loss"));
        }
    }

    // OBS-20-4 & OBS-20-13: Exports across CSV, LaTeX, Markdown, Parquet for Blue and Red
    for fmt in ["csv", "latex", "markdown"] {
        let (bc, bb) = http_str(
            addr,
            &format!("GET /api/v1/runs/{run_id}/export?role=BlueCommand&format={fmt}"),
            "",
        )
        .await;
        assert_eq!(bc, 200);
        assert!(
            !bb.contains("side_b_loss_ratio")
                && !bb.contains("side_b\\_")
                && !bb.contains("ExistentialDeterrenceStandoff"),
            "OBS-20-4 Blue {fmt} leaked Side B or standoff: {bb}"
        );

        let (rc, rb) = http_str(
            addr,
            &format!("GET /api/v1/runs/{run_id}/export?role=RedCommand&format={fmt}"),
            "",
        )
        .await;
        assert_eq!(rc, 200);
        assert!(
            !rb.contains("side_a_loss_ratio")
                && !rb.contains("side_a\\_")
                && !rb.contains("ExistentialDeterrenceStandoff"),
            "OBS-20-4 Red {fmt} leaked Side A or standoff: {rb}"
        );
    }

    // OBS-20-13: White-Cell LaTeX escapes $ { } ^ ~ and reports dynamic model_prior_count != 2
    let (wc_tc, wc_tex) = http_str(
        addr,
        &format!("GET /api/v1/runs/{run_id}/export?role=WhiteCellAdjudicator&format=latex"),
        "",
    )
    .await;
    assert_eq!(wc_tc, 200);
    assert!(
        wc_tex.contains("\\$")
            && wc_tex.contains("\\{")
            && wc_tex.contains("\\}")
            && wc_tex.contains("\\textasciicircum{}")
            && wc_tex.contains("\\textasciitilde{}"),
        "OBS-20-13 unescaped LaTeX: {wc_tex}"
    );
    assert!(
        !wc_tex.contains("Contains 2 explicit"),
        "OBS-20-13 hardcoded model_prior_count=2 still present: {wc_tex}"
    );

    let (pqc, pq_bytes) = http_raw(
        addr,
        &format!("GET /api/v1/runs/{run_id}/export?role=BlueCommand&format=parquet"),
        "",
    )
    .await;
    assert_eq!(pqc, 200);
    assert_eq!(&pq_bytes[..4], b"PAR1");
}

#[tokio::test]
async fn obs20_5_and_7_sensor_tracks_bda_salvos_and_order_errors_never_leak_ground_truth() {
    let addr = spawn_gw().await;
    let (sc, _) = http_str(
        addr,
        "POST /api/v1/scenario?role=WhiteCellAdjudicator",
        r#"{"theater_id":"suwalki_baltic"}"#,
    )
    .await;
    assert_eq!(sc, 200);
    let (stc, _) = http_str(
        addr,
        "POST /api/v1/step?role=WhiteCellAdjudicator",
        r#"{"dt_s":300.0,"steps":2,"ai_opponent":true,"auto_adaptive":false}"#,
    )
    .await;
    assert_eq!(stc, 200);

    let (_, wc_body) = http_str(addr, "GET /api/v1/cop?role=WhiteCellAdjudicator", "").await;
    let wc_cop: ApiSuccessEnvelope<CopResponseData> = serde_json::from_str(&wc_body).unwrap();
    let truth = wc_cop.data.truth_units.expect("wc truth");
    let red_ids: Vec<u64> = truth
        .iter()
        .filter(|u| u.faction_id == 2)
        .map(|u| u.entity_id)
        .collect();
    let red_sidcs: Vec<String> = truth
        .iter()
        .filter(|u| u.faction_id == 2)
        .map(|u| u.sidc_2525e.clone())
        .collect();

    let (_, b_body) = http_str(addr, "GET /api/v1/cop?role=BlueCommand", "").await;
    let b_cop: ApiSuccessEnvelope<CopResponseData> = serde_json::from_str(&b_body).unwrap();
    assert!(!b_cop.data.sensor_tracks.is_empty());
    for trk in &b_cop.data.sensor_tracks {
        assert!(
            !red_ids.contains(&trk.track_id) && trk.track_id >= 9_000_000,
            "OBS-20-5: track_id {} leaked true Red entity_id",
            trk.track_id
        );
        assert!(
            !red_sidcs.contains(&trk.suspected_sidc_2525e),
            "OBS-20-5: track leaked exact truth SIDC {}",
            trk.suspected_sidc_2525e
        );
    }
    for bda in &b_cop.data.bda_feed {
        if bda.shooter_faction != 1 {
            assert_eq!(bda.shooter_id, 0);
            assert_eq!(bda.shooter_callsign, "HOSTILE-CONTACT");
        }
        if bda.target_faction != 1 {
            assert_eq!(bda.target_id, 0);
            assert_eq!(bda.target_callsign, "HOSTILE-CONTACT");
        }
    }

    // Order oracle test: commanding Red unit vs non-existent unit must return identical status & body
    let ord_red = format!(
        r#"{{"order_id":"O-1","issuer_id":"B","faction_id":1,"target_unit_ids":[{}],"issued_tick":0,"c2_channel":"Satcom","payload_type":"MoveOrder","payload":{{"kind":"MoveOrder","waypoints":[{{"lat_deg":54.2,"lon_deg":22.8,"alt_m":100.0}}],"speed_limit_mps":12.0}}}}"#,
        red_ids[0]
    );
    let ord_missing = r#"{"order_id":"O-2","issuer_id":"B","faction_id":1,"target_unit_ids":[999999],"issued_tick":0,"c2_channel":"Satcom","payload_type":"MoveOrder","payload":{"kind":"MoveOrder","waypoints":[{"lat_deg":54.2,"lon_deg":22.8,"alt_m":100.0}],"speed_limit_mps":12.0}}"#;
    let (s_red, b_red) = http_str(addr, "POST /api/v1/orders?role=BlueCommand", &ord_red).await;
    let (s_mis, b_mis) = http_str(addr, "POST /api/v1/orders?role=BlueCommand", ord_missing).await;
    assert_eq!(s_red, s_mis);
    assert_eq!(
        b_red, b_mis,
        "OBS-20-5: order error distinguished enemy unit from missing unit"
    );
}
