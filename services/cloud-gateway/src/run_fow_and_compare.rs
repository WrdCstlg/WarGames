//! Strict `SL-13` Coalition Run-Record Filtering & Counterfactual COA Comparison API (`RS-T05`).
//! Closes `OBS-17-6` (preventing opposing force/loss leaks on `/api/v1/runs/:run_id` and launch responses)
//! and provides `POST /api/v1/runs/compare` for structured baseline-vs-candidate COA sensitivity diffs.

use crate::{
    api::ApiSuccessEnvelope, coalition_types::CoalitionRunRecord, GatewayAppState, SessionRole,
    WsSessionQuery,
};
use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Redacts opposing-faction ground-truth fields from `CoalitionRunRecord` for non-White-Cell roles (`SL-13`).
pub fn redact_run_record_for_role(
    mut rec: CoalitionRunRecord,
    role: SessionRole,
) -> CoalitionRunRecord {
    if role.is_white_cell() {
        return rec;
    }
    let viewer = role.viewer_faction_id();
    rec.scenario.master_seed = 0;
    rec.tier_a_overrides_json.clear();
    rec.assumption_ledger_snapshot =
        crate::fow_guard::filter_ledger_for_role(&rec.assumption_ledger_snapshot, role);
    rec.allocated_forces.retain(|a| a.faction_id == viewer);
    rec.side_posture_diagnostics
        .retain(|d| d.faction_id == viewer);
    for side in &mut rec.scenario.sides {
        if side.faction_id != viewer {
            side.commitments.clear();
        }
    }
    let sw = &mut rec.sweep_report;
    sw.regime_probabilities
        .remove("ExistentialDeterrenceStandoff");
    sw.deterrence_summary.existential_standoff_probability = 0.0;
    sw.deterrence_summary.mean_escalation_shadow_index = 0.0;
    sw.deterrence_summary.p90_escalation_shadow_index = 0.0;
    let hide_a = viewer != 1;
    let hide_b = viewer != 2;
    if hide_a {
        rec.rflex_modifiers.side_a_readiness_mult = 1.0;
        rec.rflex_modifiers.side_a_existential_override = None;
        sw.side_a_loss_ratio_p10_p50_p90 = [0.0, 0.0, 0.0];
        sw.side_a_combat_power_mode = 0.0;
        sw.side_a_branch_loss_quantiles.clear();
        sw.country_loss_quantiles.retain(|c| c.side_index != 0);
        sw.deterrence_summary.side_a_nuclear_backed = false;
        sw.deterrence_summary.side_a_existential_threshold = 0.0;
        for pt in &mut sw.timeline_quantiles {
            pt.side_a_loss_p10_p50_p90 = [0.0, 0.0, 0.0];
            pt.side_a_pgm_remaining_p50 = 0.0;
            pt.escalation_shadow_p50 = 0.0;
        }
        if let Some(c) = &mut sw.culmination_summary {
            c.side_a_culmination_probability = 0.0;
            c.side_a_pgm_exhaustion_hour_p50 = None;
        }
    }
    if hide_b {
        rec.rflex_modifiers.side_b_readiness_mult = 1.0;
        rec.rflex_modifiers.side_b_existential_override = None;
        sw.side_b_loss_ratio_p10_p50_p90 = [0.0, 0.0, 0.0];
        sw.side_b_combat_power_mode = 0.0;
        sw.side_b_branch_loss_quantiles.clear();
        sw.country_loss_quantiles.retain(|c| c.side_index != 1);
        sw.deterrence_summary.side_b_nuclear_backed = false;
        sw.deterrence_summary.side_b_existential_threshold = 0.0;
        for pt in &mut sw.timeline_quantiles {
            pt.side_b_loss_p10_p50_p90 = [0.0, 0.0, 0.0];
            pt.side_b_pgm_remaining_p50 = 0.0;
            pt.escalation_shadow_p50 = 0.0;
        }
        if let Some(c) = &mut sw.culmination_summary {
            c.side_b_culmination_probability = 0.0;
            c.side_b_pgm_exhaustion_hour_p50 = None;
        }
    }
    if hide_a && hide_b {
        sw.timeline_quantiles.clear();
        sw.culmination_summary = None;
    }
    rec.aar_markdown = format!(
        "# Role-Scoped Seminar Summary ({role:?})\n- **Run ID:** `{}` | **Theater:** `{}` | **As-Of Year:** `{}`\n- Opposing force commitments, opposing branch/country losses, and full White-Cell After-Action Report are withheld under perceptual fog-of-war (SL-13). Switch to `WhiteCellAdjudicator` for full seminar adjudication.",
        rec.run_id, rec.scenario.theater_ref, rec.scenario.as_of_year
    );
    rec
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoaCompareReq {
    pub baseline_run_id: String,
    pub candidate_run_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BranchDeltaDto {
    pub side_index: u8,
    pub branch: String,
    pub baseline_p50_loss_ratio: f64,
    pub candidate_p50_loss_ratio: f64,
    pub delta_p50_loss_ratio: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoaCompareResp {
    pub baseline_run_id: String,
    pub candidate_run_id: String,
    pub baseline_name: String,
    pub candidate_name: String,
    pub role: SessionRole,
    pub regime_probability_deltas: BTreeMap<String, f64>,
    pub conventional_probability_deltas: BTreeMap<String, f64>,
    pub side_a_p50_loss_delta: f64,
    pub side_b_p50_loss_delta: f64,
    pub escalation_shadow_p90_delta: f64,
    pub flot_p50_km_delta: f64,
    pub branch_loss_p50_deltas: Vec<BranchDeltaDto>,
    pub rdm_best_strategy_baseline: String,
    pub rdm_best_strategy_candidate: String,
    pub summary_prose: String,
}

fn diff_maps(base: &BTreeMap<String, f64>, cand: &BTreeMap<String, f64>) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for k in base.keys().chain(cand.keys()) {
        let b = base.get(k).copied().unwrap_or(0.0);
        let c = cand.get(k).copied().unwrap_or(0.0);
        out.insert(k.clone(), ((c - b) * 10_000.0).round() / 10_000.0);
    }
    out
}

fn best_rdm_id(rec: &CoalitionRunRecord) -> String {
    rec.sweep_report
        .rdm_regret_table
        .iter()
        .min_by(|a, b| a.max_regret.total_cmp(&b.max_regret))
        .map_or_else(|| "none".to_string(), |r| r.strategy_id.clone())
}

fn build_coa_compare(
    base_raw: &CoalitionRunRecord,
    cand_raw: &CoalitionRunRecord,
    role: SessionRole,
) -> CoaCompareResp {
    let base = redact_run_record_for_role(base_raw.clone(), role);
    let cand = redact_run_record_for_role(cand_raw.clone(), role);
    let viewer = role.viewer_faction_id();

    let reg_d = diff_maps(
        &base.sweep_report.regime_probabilities,
        &cand.sweep_report.regime_probabilities,
    );
    let conv_d = diff_maps(
        &base.sweep_report.conventional_outcome_probabilities,
        &cand.sweep_report.conventional_outcome_probabilities,
    );
    let loss_a_d = if role.is_white_cell() || viewer == 1 {
        cand.sweep_report.side_a_loss_ratio_p10_p50_p90[1]
            - base.sweep_report.side_a_loss_ratio_p10_p50_p90[1]
    } else {
        0.0
    };
    let loss_b_d = if role.is_white_cell() || viewer == 2 {
        cand.sweep_report.side_b_loss_ratio_p10_p50_p90[1]
            - base.sweep_report.side_b_loss_ratio_p10_p50_p90[1]
    } else {
        0.0
    };
    let esc_d = cand
        .sweep_report
        .deterrence_summary
        .p90_escalation_shadow_index
        - base
            .sweep_report
            .deterrence_summary
            .p90_escalation_shadow_index;
    let flot_base = base
        .sweep_report
        .culmination_summary
        .as_ref()
        .map_or(0.0, |c| c.flot_km_p10_p50_p90[1]);
    let flot_cand = cand
        .sweep_report
        .culmination_summary
        .as_ref()
        .map_or(0.0, |c| c.flot_km_p10_p50_p90[1]);
    let flot_d = ((flot_cand - flot_base) * 10.0).round() / 10.0;

    let mut br_deltas = Vec::new();
    for (s_idx, b_vec, c_vec) in [
        (
            0_u8,
            &base.sweep_report.side_a_branch_loss_quantiles,
            &cand.sweep_report.side_a_branch_loss_quantiles,
        ),
        (
            1_u8,
            &base.sweep_report.side_b_branch_loss_quantiles,
            &cand.sweep_report.side_b_branch_loss_quantiles,
        ),
    ] {
        for b_item in b_vec {
            if let Some(c_item) = c_vec.iter().find(|x| x.branch == b_item.branch) {
                br_deltas.push(BranchDeltaDto {
                    side_index: s_idx,
                    branch: b_item.branch.clone(),
                    baseline_p50_loss_ratio: b_item.loss_ratio_p10_p50_p90[1],
                    candidate_p50_loss_ratio: c_item.loss_ratio_p10_p50_p90[1],
                    delta_p50_loss_ratio: c_item.loss_ratio_p10_p50_p90[1]
                        - b_item.loss_ratio_p10_p50_p90[1],
                });
            }
        }
    }

    let adv_a_delta_pp = conv_d
        .get("SideAConventionalAdvantage")
        .copied()
        .unwrap_or(0.0)
        * 100.0;
    let summary_prose = match viewer {
        1 => format!(
            "Candidate '{}' vs baseline '{}': Side A conventional advantage shifted by {:+.1} percentage points; Side A median loss changed by {:+.1} pp; median FLOT changed by {:+.1} km.",
            cand.scenario.name, base.scenario.name, adv_a_delta_pp, loss_a_d * 100.0, flot_d
        ),
        2 => format!(
            "Candidate '{}' vs baseline '{}': Side B median loss changed by {:+.1} pp; median FLOT changed by {:+.1} km.",
            cand.scenario.name, base.scenario.name, loss_b_d * 100.0, flot_d
        ),
        0 => format!(
            "Candidate '{}' vs baseline '{}': Side A conventional advantage shifted by {:+.1} percentage points; Side A median loss changed by {:+.1} pp; Side B median loss changed by {:+.1} pp; P90 escalation shadow shifted by {:+.2}; median FLOT changed by {:+.1} km.",
            cand.scenario.name, base.scenario.name, adv_a_delta_pp, loss_a_d * 100.0, loss_b_d * 100.0, esc_d, flot_d
        ),
        _ => format!(
            "Candidate '{}' vs baseline '{}': opposing force loss details withheld for observer role (SL-13).",
            cand.scenario.name, base.scenario.name
        ),
    };

    let rdm_base = best_rdm_id(&base);
    let rdm_cand = best_rdm_id(&cand);
    CoaCompareResp {
        baseline_run_id: base.run_id,
        candidate_run_id: cand.run_id,
        baseline_name: base.scenario.name,
        candidate_name: cand.scenario.name,
        role,
        regime_probability_deltas: reg_d,
        conventional_probability_deltas: conv_d,
        side_a_p50_loss_delta: loss_a_d,
        side_b_p50_loss_delta: loss_b_d,
        escalation_shadow_p90_delta: esc_d,
        flot_p50_km_delta: flot_d,
        branch_loss_p50_deltas: br_deltas,
        rdm_best_strategy_baseline: rdm_base,
        rdm_best_strategy_candidate: rdm_cand,
        summary_prose,
    }
}

async fn post_compare_runs_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
    Json(req): Json<CoaCompareReq>,
) -> Response {
    let Ok(role) = query.parse_role() else {
        let body = serde_json::json!({ "status": "error", "code": "INVALID_ROLE", "message": "Invalid or missing RBAC role" });
        return (StatusCode::BAD_REQUEST, Json(body)).into_response();
    };
    let store = state.coalition.read().await;
    let Some(base) = store.completed_runs.get(&req.baseline_run_id) else {
        let body = serde_json::json!({ "status": "error", "code": "UNKNOWN_BASELINE_RUN", "message": "Unknown baseline_run_id" });
        return (StatusCode::NOT_FOUND, Json(body)).into_response();
    };
    let Some(cand) = store.completed_runs.get(&req.candidate_run_id) else {
        let body = serde_json::json!({ "status": "error", "code": "UNKNOWN_CANDIDATE_RUN", "message": "Unknown candidate_run_id" });
        return (StatusCode::NOT_FOUND, Json(body)).into_response();
    };
    Json(ApiSuccessEnvelope {
        status: "ok".to_string(),
        code: "COA_COMPARISON_READY".to_string(),
        data: build_coa_compare(base, cand, role),
    })
    .into_response()
}

pub fn build_coa_compare_router() -> Router<GatewayAppState> {
    Router::new().route("/api/v1/runs/compare", post(post_compare_runs_handler))
}
