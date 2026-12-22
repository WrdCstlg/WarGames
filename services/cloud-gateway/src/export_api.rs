//! Structured Research Export REST Endpoint (`RS-T07`): `GET /api/v1/runs/:run_id/export`.
//! Enforces `SL-13` via `redact_run_record_for_role` and `GWS-2` (zero Tier L raw bytes).
//! The `MODEL_PRIOR` count in each footer is taken from the run's own inputs (`PV-T05` / `D-049`).

use crate::{
    coalition_types::CoalitionRunRecord, run_fow_and_compare::redact_run_record_for_role,
    weapons_catalog::conventional_weapons_catalog, GatewayAppState, WsSessionQuery,
};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use data_ingest::FrozenForceSnapshot;
use polemos_schemas::{CountryProfile, DataSourceTier, SourcedValue};
use serde::Deserialize;
use sim_analytics::{
    export_sweep_research_parquet_bytes, format_sweep_research_csv, format_sweep_research_latex,
    format_sweep_research_markdown, ResearchExportMetadata,
};

#[derive(Debug, Default, Deserialize)]
pub struct ExportRunQuery {
    pub role: Option<String>,
    pub format: Option<String>,
}

fn err_json(status: StatusCode, code: &str, msg: &str) -> Response {
    (
        status,
        Json(serde_json::json!({ "status": "error", "code": code, "message": msg })),
    )
        .into_response()
}

/// Rebuilds the force snapshot a run used: the stored baseline for its year plus its Tier A overrides.
/// Returns `None` when the result no longer hashes to the snapshot the run recorded, which means the
/// stored force data changed after the run and its exact inputs cannot be shown any more.
fn rebuild_run_snapshot(
    rec: &CoalitionRunRecord,
    base: &FrozenForceSnapshot,
) -> Option<FrozenForceSnapshot> {
    let mut snap = base.clone();
    for raw in &rec.tier_a_overrides_json {
        snap.apply_tier_a_inventory_json(raw).ok()?;
    }
    (snap.snapshot_sha256_hex == rec.snapshot_sha256_hex).then_some(snap)
}

fn profile_values(p: &CountryProfile) -> Vec<&SourcedValue> {
    let (res, perf, mil) = (
        &p.national_resources,
        &p.national_performance,
        &p.military_capability,
    );
    let mut out = vec![
        &res.population,
        &res.gdp_usd,
        &perf.mobilization_capacity,
        &perf.c2_readiness_index,
        &mil.active_personnel,
        &mil.military_expenditure_pct_gdp,
        &p.deterrence_posture.existential_threat_threshold,
    ];
    out.extend(
        [
            &res.urban_population,
            &res.iron_steel_tons,
            &res.primary_energy_pec,
            &mil.reserve_personnel,
            &mil.military_expenditure_usd,
            &mil.cinc_score,
        ]
        .into_iter()
        .flatten(),
    );
    out
}

/// Counts the `MODEL_PRIOR`-tier sourced values among a run's inputs: every side member's country
/// profile and force inventory, each side's interoperability and will-to-fight values, and the
/// weapons catalog. `rec` must be the unredacted record. `None` means the count cannot be shown to
/// be right, so the caller reports no count at all (`SE-4`).
pub fn count_run_model_priors(
    rec: &CoalitionRunRecord,
    base: &FrozenForceSnapshot,
) -> Option<usize> {
    let snap = rebuild_run_snapshot(rec, base)?;
    let weapons = conventional_weapons_catalog();
    let mut values: Vec<&SourcedValue> = Vec::new();
    for w in &weapons {
        values.extend([&w.range_m_sourced, &w.base_pk_sourced]);
    }
    for side in &rec.scenario.sides {
        values.extend([
            &side.interoperability_factor,
            &side.will_to_fight_breakpoint,
        ]);
        for iso in &side.members {
            values.extend(
                snap.countries
                    .get(iso)
                    .map(profile_values)
                    .unwrap_or_default(),
            );
            for e in snap.inventories.get(iso).iter().flat_map(|i| &i.entries) {
                values.extend([&e.inventory_count, &e.readiness_rate]);
            }
        }
    }
    let priors = values
        .iter()
        .filter(|v| v.tier == DataSourceTier::ModelPrior);
    Some(priors.count())
}

async fn get_export_run_handler(
    Path(run_id): Path<String>,
    Query(query): Query<ExportRunQuery>,
    State(state): State<GatewayAppState>,
) -> Response {
    let Ok(role) = (WsSessionQuery { role: query.role }).parse_role() else {
        return err_json(
            StatusCode::BAD_REQUEST,
            "INVALID_ROLE",
            "Invalid or missing RBAC role",
        );
    };
    let fmt = query
        .format
        .unwrap_or_else(|| "csv".to_string())
        .to_ascii_lowercase();
    // Count on the unredacted record: the count describes shared input data, not one side's forces.
    let (full, counted) = {
        let store = state.coalition.read().await;
        let Some(full) = store.completed_runs.get(&run_id).cloned() else {
            return err_json(StatusCode::NOT_FOUND, "UNKNOWN_RUN", "Unknown run_id");
        };
        let base = store.snapshots.get(&full.scenario.as_of_year);
        let counted = base.and_then(|b| count_run_model_priors(&full, b));
        (full, counted)
    };
    let Some(prior_count) = counted else {
        return err_json(
            StatusCode::CONFLICT,
            "SNAPSHOT_CHANGED",
            "Force data for this run's year changed after the run. Re-run the scenario before exporting.",
        );
    };
    let rec = redact_run_record_for_role(full, role);
    let meta = ResearchExportMetadata {
        run_id: rec.run_id.clone(),
        scenario_name: rec.scenario.name.clone(),
        theater_ref: rec.scenario.theater_ref.clone(),
        as_of_year: rec.scenario.as_of_year,
        master_seed: rec.scenario.master_seed,
        snapshot_sha256_hex: rec.snapshot_sha256_hex.clone(),
        final_state_sha256: rec.final_state_sha256.clone(),
        model_prior_count: prior_count,
    };
    let (content_type, ext, bytes): (&str, &str, Vec<u8>) = match fmt.as_str() {
        "csv" => (
            "text/csv; charset=utf-8",
            "csv",
            format_sweep_research_csv(&meta, &rec.sweep_report).into_bytes(),
        ),
        "latex" | "tex" => (
            "application/x-tex; charset=utf-8",
            "tex",
            format_sweep_research_latex(&meta, &rec.sweep_report).into_bytes(),
        ),
        "markdown" | "md" => (
            "text/markdown; charset=utf-8",
            "md",
            format_sweep_research_markdown(&meta, &rec.sweep_report).into_bytes(),
        ),
        "parquet" => match export_sweep_research_parquet_bytes(&meta, &rec.sweep_report) {
            Ok(b) => ("application/octet-stream", "parquet", b),
            Err(e) => {
                return err_json(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "PARQUET_EXPORT_FAILED",
                    &e.to_string(),
                )
            }
        },
        _ => {
            return err_json(
                StatusCode::BAD_REQUEST,
                "INVALID_EXPORT_FORMAT",
                "format must be one of csv, parquet, latex, markdown",
            )
        }
    };

    let mut resp = Response::new(axum::body::Body::from(bytes));
    *resp.status_mut() = StatusCode::OK;
    let headers = resp.headers_mut();
    if let Ok(ct) = HeaderValue::from_str(content_type) {
        headers.insert(header::CONTENT_TYPE, ct);
    }
    let safe_name: String = rec
        .run_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if let Ok(cd) = HeaderValue::from_str(&format!(
        "attachment; filename=\"{safe_name}-research.{ext}\""
    )) {
        headers.insert(header::CONTENT_DISPOSITION, cd);
    }
    resp
}

pub fn build_export_router() -> Router<GatewayAppState> {
    Router::new().route("/api/v1/runs/:run_id/export", get(get_export_run_handler))
}
