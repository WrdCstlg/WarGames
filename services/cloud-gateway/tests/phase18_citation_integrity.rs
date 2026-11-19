#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 18 citation integrity (`OBS-17-4`) on the gateway's public surface: the exported
//! after-action report, the `UC-4` classroom inject ledger entry, and the weapons catalog.

use cloud_gateway::{
    api::ApiSuccessEnvelope,
    build_gateway_router,
    coalition_types::{AssumptionLedgerEntry, CoalitionRunRecord},
    weapons_catalog::conventional_weapons_catalog,
    GatewayAppState,
};
use polemos_schemas::SourcedValue;
use serde_json::{json, Value};
use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

async fn spawn_gateway() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let router = build_gateway_router(GatewayAppState::default());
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

fn fixture_value(value: f64, low: f64, high: f64) -> Value {
    json!({
        "value": value, "low": low, "high": high,
        "source_id": "polemos_seminar_analyst_v1", "locator": "phase18 test fixture",
        "retrieved_on": "2026-11-19", "confidence": "Likely", "tier": "ANALYST_AUTHORED"
    })
}

fn side(
    side_id: &str,
    faction_id: u16,
    members: &[&str],
    commitments: &[(&str, &str, f64)],
) -> Value {
    let commitments: Vec<Value> = commitments
        .iter()
        .map(|(iso3, class, share)| {
            json!({
                "iso3": iso3, "front_id": "baltic",
                "equipment_class": class, "committed_share": share
            })
        })
        .collect();
    json!({
        "side_id": side_id, "name": side_id, "faction_id": faction_id,
        "lead_nation": members[0], "members": members, "commitments": commitments,
        "interoperability_factor": fixture_value(0.88, 0.78, 0.95),
        "will_to_fight_breakpoint": fixture_value(0.42, 0.32, 0.52)
    })
}

/// Baltic seminar scenario whose Side B is nuclear-backed, so both report notices are exercised.
fn launch_request() -> String {
    let side_a = side(
        "SIDE-A",
        1,
        &["USA", "POL", "SWE"],
        &[
            ("USA", "MultiroleFighter", 0.30),
            ("POL", "MainBattleTank", 0.75),
            ("SWE", "MultiroleFighter", 0.60),
        ],
    );
    let side_b = side(
        "SIDE-B",
        2,
        &["RUS", "BLR"],
        &[
            ("RUS", "MainBattleTank", 0.15),
            ("BLR", "InfantryFightingVehicleApc", 0.25),
        ],
    );
    json!({
        "scenario_id": "phase18-citation-integrity",
        "name": "Phase 18 Citation Integrity Seminar",
        "session_purpose": "SystemExploration",
        "theater_ref": "suwalki_baltic",
        "as_of_year": 2025,
        "master_seed": 20_261_119,
        "campaign_ticks": 2,
        "mc_runs": 32,
        "enable_extended_umbrella": true,
        "sides": [side_a, side_b],
        "neutrals": ["FIN"]
    })
    .to_string()
}

/// Lists every required phrase missing from `text` and every forbidden phrase still present.
fn citation_violations(text: &str, required: &[&str], forbidden: &[&str]) -> Vec<String> {
    let mut violations = Vec::new();
    for &phrase in required {
        if !text.contains(phrase) {
            violations.push(format!("missing `{phrase}`"));
        }
    }
    for &phrase in forbidden {
        let hits = text.matches(phrase).count();
        if hits > 0 {
            violations.push(format!("still contains `{phrase}` ({hits}x)"));
        }
    }
    violations
}

fn locator_of(entry: &AssumptionLedgerEntry) -> String {
    entry
        .sourced_value
        .as_ref()
        .map(|sv| sv.locator.clone())
        .unwrap_or_default()
}

/// SKUs of weapons catalog entries whose base Pk provenance fails `ok`.
fn base_pk_offenders(ok: impl Fn(&SourcedValue) -> bool) -> Vec<String> {
    let catalog = conventional_weapons_catalog();
    assert!(!catalog.is_empty(), "weapons catalog must not be empty");
    catalog
        .into_iter()
        .filter(|w| !ok(&w.base_pk_sourced))
        .map(|w| w.sku)
        .collect()
}

// Given a nuclear-backed coalition run, When White Cell exports the after-action report, Then it
// keeps the exploratory label, cites CB-399, prints the deterrence note as an assumption of this
// tool, and cites no MR-1750, RR-3144, RR3144 or Mazarr.
#[tokio::test]
async fn given_a_coalition_run_when_aar_is_exported_then_it_cites_cb_399_not_mr_1750_or_rr_3144() {
    let addr = spawn_gateway().await;
    let (code, body) = http_req(
        addr,
        "POST /api/v1/scenarios/coalition?role=WhiteCellAdjudicator",
        &launch_request(),
    )
    .await;
    assert_eq!(code, 200, "coalition campaign failed: {body}");
    let run: ApiSuccessEnvelope<CoalitionRunRecord> =
        serde_json::from_str(&body).expect("parse coalition run record");

    let violations = citation_violations(
        &run.data.aar_markdown,
        &[
            "EXPLORATORY MODELING ONLY",
            "CB-399",
            "assumption of this tool",
        ],
        &["MR-1750", "RR-3144", "RR3144", "Mazarr"],
    );
    assert!(
        violations.is_empty(),
        "after-action report markdown citation violations: {violations:?}"
    );
}

// Given a White Cell session, When ALLIANCE_DETERRENCE_SIGNAL is injected, Then its locator names
// no publication, both in the inject response and in the ledger read-back.
#[tokio::test]
async fn given_white_cell_when_deterrence_signal_is_injected_then_locator_names_no_publication() {
    let addr = spawn_gateway().await;
    let inject = json!({
        "inject_code": "ALLIANCE_DETERRENCE_SIGNAL",
        "target_side": "SIDE_B",
        "rationale": "Seminar Turn 3 alliance signalling inject"
    })
    .to_string();
    let (code, body) = http_req(
        addr,
        "POST /api/v1/adjudication/inject?role=WhiteCellAdjudicator",
        &inject,
    )
    .await;
    assert_eq!(code, 200, "classroom inject failed: {body}");
    let applied: ApiSuccessEnvelope<AssumptionLedgerEntry> =
        serde_json::from_str(&body).expect("parse inject ledger entry");

    let (ledger_code, ledger_body) =
        http_req(addr, "GET /api/v1/ledger?role=WhiteCellAdjudicator", "").await;
    assert_eq!(ledger_code, 200, "ledger read failed: {ledger_body}");
    let ledger: ApiSuccessEnvelope<Vec<AssumptionLedgerEntry>> =
        serde_json::from_str(&ledger_body).expect("parse ledger");

    let mut locators = vec![locator_of(&applied.data)];
    let injects = ledger
        .data
        .iter()
        .filter(|entry| entry.category == "CLASSROOM_INJECT");
    locators.extend(injects.map(locator_of));
    assert_eq!(
        locators, ["UC-4 Inject: Alliance Deterrence Signal"; 2],
        "ALLIANCE_DETERRENCE_SIGNAL locator (inject response, then ledger read-back)"
    );
}

// Given the weapons catalog, When each base Pk provenance is read, Then no locator cites RAND
// MG-888 for bounds that this tool computes as fixed offsets.
#[test]
fn given_the_weapons_catalog_when_base_pk_is_read_then_no_locator_cites_mg_888() {
    let offenders = base_pk_offenders(|pk| !pk.locator.contains("MG-888"));
    assert!(
        offenders.is_empty(),
        "base_pk_sourced.locator still cites MG-888 for {} SKUs: {offenders:?}",
        offenders.len()
    );
}

// Given the weapons catalog, When each base Pk provenance is read, Then every note states that
// the bounds have not been checked against a source.
#[test]
fn given_the_weapons_catalog_when_base_pk_is_read_then_every_note_says_not_been_checked() {
    let offenders = base_pk_offenders(|pk| {
        pk.notes
            .as_deref()
            .is_some_and(|note| note.contains("not been checked"))
    });
    assert!(
        offenders.is_empty(),
        "base_pk_sourced.notes lack `not been checked` for {} SKUs: {offenders:?}",
        offenders.len()
    );
}
