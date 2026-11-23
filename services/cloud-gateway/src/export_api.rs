//! Publication Research Export REST Endpoint (`RS-T07`): `GET /api/v1/runs/:run_id/export`.
//! Enforces `SL-13` via `redact_run_record_for_role` and `GWS-2` (zero Tier L raw bytes).

use crate::{run_fow_and_compare::redact_run_record_for_role, GatewayAppState, WsSessionQuery};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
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
    let rec = {
        let store = state.coalition.read().await;
        match store.completed_runs.get(&run_id).cloned() {
            Some(r) => redact_run_record_for_role(r, role),
            None => return err_json(StatusCode::NOT_FOUND, "UNKNOWN_RUN", "Unknown run_id"),
        }
    };
    let prior_count = crate::fow_guard::count_run_model_priors(&rec);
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
