//! Stage 2 Dynamic Theater REST Endpoint, Posture Resolver, and Tier L Receipt Verifier (`GWS-2`).

use crate::{
    api::ApiSuccessEnvelope,
    dyad_theater_gen::{generate_dyad_theater_from_snapshot, GenerateDyadTheaterReq},
    security_competition::{
        resolve_dyad_security_competition_and_posture, ResolveTheaterPostureReq,
    },
    GatewayAppState, SessionRole, WsSessionQuery,
};
use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use data_ingest::{import_local_csv_by_id, LocalDatasetReceipt, LOCAL_CSV_SPECS};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[path = "classroom_injects_api.rs"]
mod classroom_injects_api;
pub use classroom_injects_api::ClassroomInjectReq;

#[path = "coherent_auto_plan.rs"]
pub mod coherent_auto_plan;
pub use coherent_auto_plan::{solve_coherent_auto_plan, CoherentAutoPlanReq, CoherentAutoPlanResp};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalDatasetStatusItem {
    pub dataset_id: String,
    pub expected_filename: String,
    pub present: bool,
    pub official_download_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt: Option<LocalDatasetReceipt>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifyLocalSourcesResp {
    pub checked_directory: String,
    pub updated_snapshot_sha256_2025: String,
    pub status_items: Vec<LocalDatasetStatusItem>,
    #[serde(default)]
    pub extended_status_items: Vec<LocalDatasetStatusItem>,
}

fn err_json(status: StatusCode, code: &str, msg: impl AsRef<str>) -> Response {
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

type ApiErrTuple = (StatusCode, &'static str, &'static str);

fn parse_role(q: &WsSessionQuery) -> Result<SessionRole, ApiErrTuple> {
    q.parse_role().map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            "INVALID_ROLE",
            "Invalid or missing RBAC role",
        )
    })
}

/// Inspects a server-controlled `data/local` directory, importing present Tier L CSVs into memory
/// and returning SHA-256 `LocalDatasetReceipt` metadata with zero raw Tier L row bytes (`GWS-2`).
pub async fn verify_and_ingest_local_dir(
    state: &GatewayAppState,
    local_dir: &Path,
) -> Result<VerifyLocalSourcesResp, (String, String)> {
    let mut store = state.coalition.write().await;
    let mut core_items = Vec::with_capacity(3);
    let mut ext_items = Vec::with_capacity(3);
    for (ds_id, fname, url) in LOCAL_CSV_SPECS {
        let candidate = local_dir.join(fname);
        let receipt = if candidate.is_file() {
            let mut receipt_out: Option<LocalDatasetReceipt> = None;
            for yr in [2025_u16, 2021_u16] {
                if let Some(snap) = store.snapshots.get_mut(&yr) {
                    let rec = import_local_csv_by_id(snap, ds_id, &candidate)
                        .map_err(|e| ("LOCAL_IMPORT_ERR".to_string(), e.to_string()))?;
                    if yr == 2025 {
                        receipt_out = Some(rec);
                    }
                }
            }
            receipt_out
        } else {
            store
                .snapshots
                .get(&2025)
                .and_then(|s| s.local_dataset_digests.get(ds_id))
                .cloned()
        };
        let item = LocalDatasetStatusItem {
            dataset_id: ds_id.to_string(),
            expected_filename: fname.to_string(),
            present: receipt.is_some(),
            official_download_url: url.to_string(),
            receipt,
        };
        if matches!(
            ds_id,
            "SRC-COW-NMC-V7" | "SRC-SIPRI-MILEX-2025" | "SRC-ATOP-V51"
        ) {
            core_items.push(item);
        } else {
            ext_items.push(item);
        }
    }
    let sha_2025 = store
        .snapshots
        .get(&2025)
        .map(|s| s.snapshot_sha256_hex.clone())
        .unwrap_or_default();
    Ok(VerifyLocalSourcesResp {
        checked_directory: "data/local".to_string(),
        updated_snapshot_sha256_2025: sha_2025,
        status_items: core_items,
        extended_status_items: ext_items,
    })
}

async fn load_snap_for_year(
    state: &GatewayAppState,
    q: &WsSessionQuery,
    year: Option<u16>,
) -> Result<data_ingest::FrozenForceSnapshot, ApiErrTuple> {
    parse_role(q)?;
    let store = state.coalition.read().await;
    store.snapshots.get(&year.unwrap_or(2025)).cloned().ok_or((
        StatusCode::UNPROCESSABLE_ENTITY,
        "UNSUPPORTED_YEAR",
        "Unsupported year",
    ))
}

fn map_domain_res<T: Serialize>(ok_code: &str, res: Result<T, (String, String)>) -> Response {
    match res {
        Ok(v) => ok_json(ok_code, v),
        Err((c, m)) => err_json(StatusCode::UNPROCESSABLE_ENTITY, &c, m),
    }
}

async fn post_generate_dyad_theater_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
    Json(req): Json<GenerateDyadTheaterReq>,
) -> Response {
    match load_snap_for_year(&state, &query, req.as_of_year).await {
        Ok(s) => map_domain_res(
            "DYAD_THEATER_GENERATED",
            generate_dyad_theater_from_snapshot(&s, &req.side_a_iso3, &req.side_b_iso3),
        ),
        Err((st, c, m)) => err_json(st, c, m),
    }
}

async fn post_resolve_theater_posture_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
    Json(req): Json<ResolveTheaterPostureReq>,
) -> Response {
    match load_snap_for_year(&state, &query, req.as_of_year).await {
        Ok(s) => map_domain_res(
            "THEATER_POSTURE_RESOLVED",
            resolve_dyad_security_competition_and_posture(
                &s,
                &req.side_a_iso3,
                &req.side_b_iso3,
                &req.requested_theater_ref,
            ),
        ),
        Err((st, c, m)) => err_json(st, c, m),
    }
}

async fn post_verify_local_sources_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
) -> Response {
    if let Err((st, c, m)) = parse_role(&query) {
        return err_json(st, c, m);
    }
    map_domain_res(
        "LOCAL_SOURCES_VERIFIED",
        verify_and_ingest_local_dir(&state, &Path::new("data").join("local")).await,
    )
}

async fn post_coherent_auto_plan_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
    Json(req): Json<CoherentAutoPlanReq>,
) -> Response {
    match load_snap_for_year(&state, &query, req.as_of_year).await {
        Ok(s) => map_domain_res("COHERENT_PLAN_READY", solve_coherent_auto_plan(&s, &req)),
        Err((st, c, m)) => err_json(st, c, m),
    }
}

pub fn build_stage2_coalition_router() -> Router<GatewayAppState> {
    Router::new()
        .route(
            "/api/v1/coalitions/auto-plan",
            post(post_coherent_auto_plan_handler),
        )
        .route(
            "/api/v1/theaters/generate",
            post(post_generate_dyad_theater_handler),
        )
        .route(
            "/api/v1/theaters/resolve-posture",
            post(post_resolve_theater_posture_handler),
        )
        .route(
            "/api/v1/sources/verify-local",
            post(post_verify_local_sources_handler),
        )
        .route(
            "/api/v1/adjudication/inject",
            post(classroom_injects_api::post_classroom_inject_handler),
        )
}
