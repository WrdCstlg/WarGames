#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 24 (`PV-T05`, `D-049`): research export footers count the `MODEL_PRIOR` values a run used.
//! The expected counts below come from a generic JSON walk over the run's inputs, so a field that the
//! typed counter in `export_api.rs` forgets shows up as a mismatch.

use cloud_gateway::{
    api::ApiSuccessEnvelope, build_gateway_router, coalition_types::CoalitionRunRecord,
    weapons_catalog::conventional_weapons_catalog, GatewayAppState,
};
use data_ingest::FrozenForceSnapshot;
use serde_json::{json, Value};
use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const MEMBERS: [&str; 3] = ["USA", "POL", "RUS"];

async fn http(addr: SocketAddr, method_path: &str, body: &str) -> (u16, String) {
    let req = format!(
        "{method_path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut s = TcpStream::connect(addr).await.expect("connect");
    s.write_all(req.as_bytes()).await.expect("write");
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).await.expect("read");
    let txt = String::from_utf8_lossy(&raw).to_string();
    let (hdr, payload) = txt.split_once("\r\n\r\n").expect("http separator");
    let code = hdr
        .split_whitespace()
        .nth(1)
        .expect("code")
        .parse()
        .expect("u16");
    (code, payload.to_string())
}

async fn serve(state: GatewayAppState) -> SocketAddr {
    let l = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = l.local_addr().expect("addr");
    tokio::spawn(async move {
        let _ = axum::serve(l, build_gateway_router(state)).await;
    });
    addr
}

/// Counts every object carrying `"tier": "MODEL_PRIOR"` anywhere inside `v`.
fn count_prior_objects(v: &Value) -> usize {
    match v {
        Value::Array(items) => items.iter().map(count_prior_objects).sum(),
        Value::Object(map) => {
            let own = usize::from(map.get("tier").and_then(Value::as_str) == Some("MODEL_PRIOR"));
            own + map.values().map(count_prior_objects).sum::<usize>()
        }
        _ => 0,
    }
}

fn weapon_priors() -> usize {
    count_prior_objects(&serde_json::to_value(conventional_weapons_catalog()).expect("catalog"))
}

fn profile_priors(snap: &FrozenForceSnapshot) -> usize {
    MEMBERS
        .iter()
        .map(|iso| {
            let mut prof = serde_json::to_value(&snap.countries[*iso]).expect("profile");
            // Competing estimates are alternative figures, not inputs of the run.
            prof["competing_estimates"] = Value::Null;
            count_prior_objects(&prof)
        })
        .sum()
}

fn inventory_priors(snap: &FrozenForceSnapshot, iso: &str) -> usize {
    count_prior_objects(&serde_json::to_value(&snap.inventories[iso]).expect("inventory"))
}

fn analyst_value(value: f64, low: f64, high: f64) -> Value {
    json!({
        "value": value, "low": low, "high": high, "source_id": "SRC-T", "locator": "p24",
        "retrieved_on": "2026-12-22", "confidence": "Likely", "tier": "ANALYST_AUTHORED"
    })
}

fn launch_body(scenario_id: &str, tier_a: Vec<String>) -> String {
    json!({
        "scenario_id": scenario_id, "name": "Prior Count Audit",
        "session_purpose": "Evaluation", "theater_ref": "suwalki_baltic",
        "as_of_year": 2025, "master_seed": 202612, "campaign_ticks": 2, "mc_runs": 24,
        "sides": [
            {
                "side_id": "side_a", "name": "NATO", "faction_id": 1, "lead_nation": "USA",
                "members": ["USA", "POL"],
                "commitments": [{ "iso3": "USA", "front_id": "suwalki_baltic", "equipment_class": "MultiroleFighter", "committed_share": 0.30 }],
                "interoperability_factor": analyst_value(0.9, 0.8, 0.95),
                "will_to_fight_breakpoint": analyst_value(0.4, 0.3, 0.5)
            },
            {
                "side_id": "side_b", "name": "East", "faction_id": 2, "lead_nation": "RUS",
                "members": ["RUS"],
                "commitments": [{ "iso3": "RUS", "front_id": "suwalki_baltic", "equipment_class": "MainBattleTank", "committed_share": 0.35 }],
                "interoperability_factor": analyst_value(0.85, 0.75, 0.92),
                "will_to_fight_breakpoint": analyst_value(0.38, 0.28, 0.48)
            }
        ],
        "neutrals": [],
        "tier_a_inventories_json": tier_a
    })
    .to_string()
}

async fn launch(addr: SocketAddr, body: &str) -> String {
    let (code, resp) = http(
        addr,
        "POST /api/v1/scenarios/coalition?role=WhiteCellAdjudicator",
        body,
    )
    .await;
    assert_eq!(code, 200, "launch failed: {resp}");
    let rec: ApiSuccessEnvelope<CoalitionRunRecord> = serde_json::from_str(&resp).expect("run");
    rec.data.run_id
}

/// Reads `N` out of the Markdown footer "Includes N explicit `MODEL_PRIOR` tool assumptions".
async fn footer_count(addr: SocketAddr, run_id: &str, role: &str) -> usize {
    let (code, md) = http(
        addr,
        &format!("GET /api/v1/runs/{run_id}/export?role={role}&format=markdown"),
        "",
    )
    .await;
    assert_eq!(code, 200, "export failed: {md}");
    let tail = md.split("Includes ").nth(1).expect("footer sentence");
    tail.split_whitespace()
        .next()
        .expect("count token")
        .parse()
        .expect("numeric prior count")
}

#[tokio::test]
async fn given_a_bundled_run_when_exported_then_footer_counts_the_priors_the_run_used() {
    let snap = FrozenForceSnapshot::from_embedded_bundled(2025).expect("bundled 2025");
    let inventory: usize = MEMBERS.iter().map(|iso| inventory_priors(&snap, iso)).sum();
    let expected = profile_priors(&snap) + inventory + weapon_priors();
    assert!(
        expected > 100,
        "bundled inputs for three states hold well over 100 priors, got {expected}"
    );

    let addr = serve(GatewayAppState::default()).await;
    let run_id = launch(addr, &launch_body("p24_baseline", vec![])).await;

    let white = footer_count(addr, &run_id, "WhiteCellAdjudicator").await;
    assert_eq!(
        white, expected,
        "footer must equal the priors among the run inputs"
    );
    assert_ne!(
        white,
        MEMBERS.len() + 15,
        "members + 15 heuristic is still in use"
    );
    // The count describes shared input data, so it does not vary with the viewing role.
    assert_eq!(footer_count(addr, &run_id, "BlueCommand").await, expected);

    let (code, csv) = http(
        addr,
        &format!("GET /api/v1/runs/{run_id}/export?role=WhiteCellAdjudicator&format=csv"),
        "",
    )
    .await;
    assert_eq!(code, 200);
    assert!(
        csv.contains(&format!("model_priors={expected}")),
        "CSV provenance row must carry the same count: {csv}"
    );
}

#[tokio::test]
async fn given_a_tier_a_override_when_exported_then_replaced_priors_leave_the_count() {
    let snap = FrozenForceSnapshot::from_embedded_bundled(2025).expect("bundled 2025");
    let rus_priors = inventory_priors(&snap, "RUS");
    assert!(rus_priors > 0);
    let baseline: usize = profile_priors(&snap)
        + MEMBERS
            .iter()
            .map(|iso| inventory_priors(&snap, iso))
            .sum::<usize>()
        + weapon_priors();

    // An analyst replaces the whole RUS inventory with cited (non-prior) figures.
    let mut rus = serde_json::to_value(&snap.inventories["RUS"]).expect("rus inventory");
    for entry in rus["entries"].as_array_mut().expect("entries") {
        for field in ["inventory_count", "readiness_rate"] {
            entry[field]["tier"] = json!("ANALYST_AUTHORED");
            entry[field]["confidence"] = json!("Likely");
            entry[field]["source_id"] = json!("SRC-T");
            entry[field]["locator"] = json!("p24 analyst entry");
        }
    }
    assert_eq!(count_prior_objects(&rus), 0);

    let addr = serve(GatewayAppState::default()).await;
    let run_id = launch(addr, &launch_body("p24_tier_a", vec![rus.to_string()])).await;

    assert_eq!(
        footer_count(addr, &run_id, "WhiteCellAdjudicator").await,
        baseline - rus_priors,
        "priors replaced by a Tier A override must not be counted"
    );
    // Faction roles never receive the override payload, yet the count must describe the same run.
    assert_eq!(
        footer_count(addr, &run_id, "RedCommand").await,
        baseline - rus_priors
    );
}

#[tokio::test]
async fn given_force_data_changed_after_a_run_when_exported_then_no_count_is_reported() {
    let state = GatewayAppState::default();
    let addr = serve(state.clone()).await;
    let run_id = launch(addr, &launch_body("p24_drift", vec![])).await;

    {
        let mut store = state.coalition.write().await;
        let snap = store.snapshots.get_mut(&2025).expect("2025 snapshot");
        snap.inventories.remove("POL");
        snap.recompute_sha256();
    }

    for fmt in ["csv", "latex", "markdown", "parquet"] {
        let (code, body) = http(
            addr,
            &format!("GET /api/v1/runs/{run_id}/export?role=WhiteCellAdjudicator&format={fmt}"),
            "",
        )
        .await;
        assert_eq!(code, 409, "{fmt} export must refuse a stale count: {body}");
        assert!(
            body.contains("SNAPSHOT_CHANGED") && !body.contains("MODEL_PRIOR"),
            "{fmt} export must name the reason and print no count: {body}"
        );
    }
}
