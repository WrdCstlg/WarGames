//! Phase 9 Bit-Exact Replication Package & Zero Tier-L Leakage Endpoints (`GW-T07` / `UC-5`).

use crate::{
    api::ApiSuccessEnvelope,
    campaign_stepper::{
        build_both_analytical_sides, execute_campaign_steps, init_coalition_runtime_meta,
        StepExecutionParams,
    },
    coalition_engine::validate_coalition_with_snapshot,
    coalition_spawn::spawn_coalition_units,
    coalition_types::{AssumptionLedgerEntry, RflexModifierState, ValidateCoalitionReq},
    security_competition::{
        apply_periphery_expeditionary_posture, resolve_dyad_security_competition_and_posture,
    },
    wargame_engine::recompute_sensor_fow_tracks,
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
use sim_core::DeterministicWorldEcs;
use sim_invariants::is_prohibited_wmd_identifier;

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
    #[serde(default)]
    pub snapshot_sha256_matched: bool,
    #[serde(default)]
    pub expected_snapshot_sha256: String,
    #[serde(default)]
    pub actual_snapshot_sha256: String,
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
    let Ok(role) = query.parse_role() else {
        return err_resp(
            StatusCode::BAD_REQUEST,
            "INVALID_ROLE",
            "Invalid or missing RBAC role",
        );
    };
    if !role.is_white_cell() {
        return err_resp(
            StatusCode::FORBIDDEN,
            "WHITE_CELL_ONLY",
            "Full unredacted replication packages require WhiteCellAdjudicator role (SL-13)",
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
    let (snap, coalition, raw_pkg) = match validate_coalition_with_snapshot(&base_snap, &val_req) {
        Ok(v) => v,
        Err((code, msg)) => return err_resp(StatusCode::UNPROCESSABLE_ENTITY, &code, msg),
    };

    let resolved_posture = match resolve_dyad_security_competition_and_posture(
        &snap,
        &coalition.sides()[0].members,
        &coalition.sides()[1].members,
        &pkg.scenario.theater_ref,
    ) {
        Ok(r) => r,
        Err((code, msg)) => return err_resp(StatusCode::UNPROCESSABLE_ENTITY, &code, msg),
    };
    let (force_pkg, side_diags) = apply_periphery_expeditionary_posture(
        resolved_posture.posture,
        &raw_pkg,
        &resolved_posture.members,
        coalition.sides(),
    );
    let desc = resolved_posture.resolved_theater;
    let lsg_by_iso3 = resolved_posture.boulding_lsg_by_iso3;

    let mut world = DeterministicWorldEcs::new(&pkg.run_id, pkg.scenario.master_seed);
    register_all_conventional_weapons(&mut world);
    let unit_meta = spawn_coalition_units(
        &mut world,
        &desc,
        &force_pkg,
        coalition.neutrals(),
        &lsg_by_iso3,
    );
    let (side_a_in, side_b_in) = build_both_analytical_sides(
        &snap,
        coalition.sides(),
        force_pkg.allocations(),
        &lsg_by_iso3,
        &pkg.rflex_modifiers,
        pkg.enable_extended_umbrella,
        &side_diags,
    );
    let mut meta = init_coalition_runtime_meta(
        &world,
        desc,
        unit_meta,
        resolved_posture.posture,
        &side_a_in,
        &side_b_in,
    );
    let mut tracks = recompute_sensor_fow_tracks(&world, &meta);
    let ticks = pkg.campaign_ticks.min(2_000);
    if ticks > 0 {
        execute_campaign_steps(
            &mut world,
            &mut tracks,
            &mut meta,
            &StepExecutionParams {
                dt_s: 300.0,
                steps: u32::from(ticks),
                ai_opponent: true,
                auto_adaptive: false,
                ai_factions: vec![1, 2],
            },
        );
    }
    let reproduced = hex32(&world.compute_state_sha256());
    let snap_matched = pkg.bundled_snapshot_sha256_hex == snap.snapshot_sha256_hex;
    ok_json(
        "REPLICATION_VERIFIED",
        ReplicationVerifyResp {
            bit_identical: reproduced == pkg.expected_final_state_sha256,
            reproduced_final_state_sha256: reproduced,
            expected_final_state_sha256: pkg.expected_final_state_sha256,
            snapshot_sha256_matched: snap_matched,
            expected_snapshot_sha256: pkg.bundled_snapshot_sha256_hex,
            actual_snapshot_sha256: snap.snapshot_sha256_hex,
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
