//! Phase 9 Bit-Exact Replication Package & Zero Tier-L Leakage Endpoints (`GW-T07` / `UC-5`).

use crate::{
    api::ApiSuccessEnvelope,
    coalition_engine::validate_coalition_with_snapshot,
    coalition_spawn::spawn_coalition_units,
    coalition_types::{AssumptionLedgerEntry, RflexModifierState, ValidateCoalitionReq},
    dyad_theater_gen::generate_dyad_theater_from_snapshot,
    theater_catalog::list_theaters,
    wargame_engine::{enqueue_ai_opponent_orders, recompute_sensor_fow_tracks, record_engagements},
    wargame_types::TheaterRuntimeState,
    weapons_catalog::register_all_conventional_weapons,
    GatewayAppState, SessionRole, WsSessionQuery,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use data_ingest::LocalDatasetReceipt;
use polemos_schemas::CoalitionScenario;
use serde::{Deserialize, Serialize};
use sim_analytics::compute_boulding_lsg_multiplier;
use sim_core::DeterministicWorldEcs;
use sim_geodesy::Wgs84Coord;
use sim_invariants::is_prohibited_wmd_identifier;
use std::collections::BTreeMap;

/// Portable academic replication package (`UC-5`, `GWS-2` zero Tier L raw row bytes).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReplicationPackageDto {
    pub package_version: String,
    pub run_id: String,
    pub scenario: CoalitionScenario,
    pub campaign_ticks: u16,
    pub mc_runs: u32,
    pub enable_extended_umbrella: bool,
    pub rflex_modifiers: RflexModifierState,
    pub tier_a_overrides_json: Vec<String>,
    pub bundled_snapshot_sha256_hex: String,
    pub local_dataset_receipts: Vec<LocalDatasetReceipt>,
    pub assumption_ledger: Vec<AssumptionLedgerEntry>,
    pub expected_final_state_sha256: String,
    pub aar_markdown: String,
}

/// Verification result returned by `POST /api/v1/runs/replicate`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplicationVerifyResp {
    pub bit_identical: bool,
    pub reproduced_final_state_sha256: String,
    pub expected_final_state_sha256: String,
}

fn err_resp(status: StatusCode, code: &str, msg: impl AsRef<str>) -> Response {
    let body = serde_json::json!({ "status": "error", "code": code, "message": msg.as_ref() });
    (status, Json(body)).into_response()
}

fn ok_json<T: Serialize>(code: &str, data: T) -> Response {
    Json(ApiSuccessEnvelope {
        status: "ok".to_string(),
        code: code.to_string(),
        data,
    })
    .into_response()
}

fn hex32(d: &[u8; 32]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

async fn get_replication_package_handler(
    Path(run_id): Path<String>,
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
) -> Response {
    if query.parse_role().is_err() {
        return err_resp(
            StatusCode::BAD_REQUEST,
            "INVALID_ROLE",
            "Invalid or missing RBAC role",
        );
    }
    let store = state.coalition.read().await;
    let Some(rec) = store.completed_runs.get(&run_id) else {
        return err_resp(StatusCode::NOT_FOUND, "UNKNOWN_RUN", "Unknown run_id");
    };
    let pkg = ReplicationPackageDto {
        package_version: "1.0.0".to_string(),
        run_id: rec.run_id.clone(),
        scenario: rec.scenario.clone(),
        campaign_ticks: rec.campaign_ticks,
        mc_runs: rec.mc_runs,
        enable_extended_umbrella: rec.enable_extended_umbrella,
        rflex_modifiers: rec.rflex_modifiers.clone(),
        tier_a_overrides_json: rec.tier_a_overrides_json.clone(),
        bundled_snapshot_sha256_hex: rec.snapshot_sha256_hex.clone(),
        local_dataset_receipts: rec.local_dataset_receipts.clone(),
        assumption_ledger: rec.assumption_ledger_snapshot.clone(),
        expected_final_state_sha256: rec.final_state_sha256.clone(),
        aar_markdown: rec.aar_markdown.clone(),
    };
    ok_json("REPLICATION_PACKAGE_READY", pkg)
}

async fn post_replicate_run_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
    Json(pkg): Json<ReplicationPackageDto>,
) -> Response {
    let Ok(role) = query.parse_role() else {
        return err_resp(
            StatusCode::BAD_REQUEST,
            "INVALID_ROLE",
            "Invalid or missing RBAC role",
        );
    };
    if role == SessionRole::GreenNeutral {
        return err_resp(
            StatusCode::FORBIDDEN,
            "OBSERVER_READ_ONLY",
            "Observer role cannot execute replication runs",
        );
    }
    if is_prohibited_wmd_identifier(&pkg.run_id)
        || is_prohibited_wmd_identifier(&pkg.scenario.scenario_id)
        || is_prohibited_wmd_identifier(&pkg.scenario.name)
    {
        return err_resp(
            StatusCode::UNPROCESSABLE_ENTITY,
            "WMD_PROHIBITED",
            "Prohibited WMD identifier in replication package",
        );
    }
    for raw_ov in &pkg.tier_a_overrides_json {
        if raw_ov.contains("\"LOCAL_IMPORT\"")
            || raw_ov.contains("\"INSTITUTION_IMPORT\"")
            || raw_ov.contains("NON_COMMERCIAL_RESTRICTED")
        {
            return err_resp(
                StatusCode::UNPROCESSABLE_ENTITY,
                "LICENSE_TIER_LEAK_BLOCKED",
                "Tier L restricted dataset rows are prohibited inside portable replication packages (GWS-2)",
            );
        }
    }

    let year = pkg.scenario.as_of_year;
    let base_snap = {
        let store = state.coalition.read().await;
        let Some(s) = store.snapshots.get(&year) else {
            return err_resp(
                StatusCode::UNPROCESSABLE_ENTITY,
                "UNSUPPORTED_YEAR",
                "Unsupported as_of_year in replication package",
            );
        };
        s.clone()
    };

    let val_req = ValidateCoalitionReq {
        as_of_year: Some(year),
        sides: pkg.scenario.sides.clone(),
        neutrals: pkg.scenario.neutrals.clone(),
        tier_a_inventories_json: pkg.tier_a_overrides_json.clone(),
    };
    let (snap, coalition, force_pkg) = match validate_coalition_with_snapshot(&base_snap, &val_req)
    {
        Ok(v) => v,
        Err((code, msg)) => return err_resp(StatusCode::UNPROCESSABLE_ENTITY, &code, msg),
    };

    let tref = pkg.scenario.theater_ref.as_str();
    let desc = if tref == "auto_dyad" || tref.starts_with("dyad:") {
        match generate_dyad_theater_from_snapshot(
            &snap,
            &coalition.sides()[0].members,
            &coalition.sides()[1].members,
        ) {
            Ok(g) => g.theater,
            Err((code, msg)) => return err_resp(StatusCode::UNPROCESSABLE_ENTITY, &code, msg),
        }
    } else if let Some(d) = list_theaters().into_iter().find(|t| t.id == tref) {
        d
    } else {
        return err_resp(
            StatusCode::UNPROCESSABLE_ENTITY,
            "UNKNOWN_THEATER",
            "Unknown theater_ref in replication package",
        );
    };

    let th_center = Wgs84Coord::new(desc.center_lat, desc.center_lon, 0.0).expect("theater center");
    let mut lsg_by_iso3 = BTreeMap::new();
    for iso in coalition.sides().iter().flat_map(|s| s.members.iter()) {
        if let Some(cp) = snap.countries.get(iso) {
            if let Ok(cap) = Wgs84Coord::new(cp.capital_lat_deg, cp.capital_lon_deg, 0.0) {
                if let Ok((_, mult)) = compute_boulding_lsg_multiplier(cap, th_center, 0.045) {
                    lsg_by_iso3.insert(iso.clone(), mult);
                }
            }
        }
    }

    let mut world = DeterministicWorldEcs::new(&pkg.run_id, pkg.scenario.master_seed);
    register_all_conventional_weapons(&mut world);
    let unit_meta = spawn_coalition_units(
        &mut world,
        &desc,
        &force_pkg,
        coalition.neutrals(),
        &lsg_by_iso3,
    );
    let mut meta = TheaterRuntimeState::from_joint(desc, unit_meta);
    let mut tracks = recompute_sensor_fow_tracks(&world, &meta);
    let ticks = pkg.campaign_ticks.clamp(1, 60);
    for _ in 0..ticks {
        for fac in [1u16, 2u16] {
            enqueue_ai_opponent_orders(&mut world, &mut meta, &tracks, fac);
        }
        world.step_tick_with_dt(30.0);
        let drained = world.drain_engagement_telemetry();
        record_engagements(&world, &mut meta, drained);
        tracks = recompute_sensor_fow_tracks(&world, &meta);
    }
    let reproduced = hex32(&world.compute_state_sha256());
    ok_json(
        "REPLICATION_VERIFIED",
        ReplicationVerifyResp {
            bit_identical: reproduced == pkg.expected_final_state_sha256,
            reproduced_final_state_sha256: reproduced,
            expected_final_state_sha256: pkg.expected_final_state_sha256,
        },
    )
}

pub fn build_replication_router() -> Router<GatewayAppState> {
    Router::new()
        .route(
            "/api/v1/runs/:run_id/replication-package",
            get(get_replication_package_handler),
        )
        .route("/api/v1/runs/replicate", post(post_replicate_run_handler))
}
