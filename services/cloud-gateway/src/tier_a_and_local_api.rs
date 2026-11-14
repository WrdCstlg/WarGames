//! Stage 2 Dynamic Theater REST Endpoint, Tier L Receipt Verifier (`GWS-2`),
//! and White-Cell Classroom Seminar Injects (`UC-4`, `D-026` / `GW-T11`).

use crate::{
    api::ApiSuccessEnvelope,
    coalition_types::AssumptionLedgerEntry,
    dyad_theater_gen::{generate_dyad_theater_from_snapshot, GenerateDyadTheaterReq},
    GatewayAppState, SessionRole, WsSessionQuery,
};
use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use data_ingest::{
    import_atop_alliances_csv, import_cow_nmc_csv, import_sipri_milex_csv, LocalDatasetReceipt,
};
use polemos_schemas::{DataSourceTier, SourceConfidence, SourcedValue};
use serde::{Deserialize, Serialize};
use sim_invariants::is_prohibited_wmd_identifier;
use std::path::Path;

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
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClassroomInjectReq {
    pub inject_code: String,
    pub target_side: String,
    pub rationale: String,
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

fn parse_role(q: &WsSessionQuery) -> Result<SessionRole, Response> {
    q.parse_role().map_err(|_| {
        err_json(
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
    let specs = [
        (
            "SRC-COW-NMC-V7",
            "cow_nmc.csv",
            "https://correlatesofwar.org/data-sets/national-material-capabilities/",
        ),
        (
            "SRC-SIPRI-MILEX-2025",
            "sipri_milex.csv",
            "https://www.sipri.org/databases/milex",
        ),
        (
            "SRC-ATOP-V51",
            "atop_alliances.csv",
            "http://www.atopdata.org/data.html",
        ),
    ];

    let mut store = state.coalition.write().await;
    let mut items = Vec::with_capacity(specs.len());
    for (ds_id, fname, url) in specs {
        let candidate = local_dir.join(fname);
        let receipt = if candidate.is_file() {
            let mut receipt_out: Option<LocalDatasetReceipt> = None;
            for yr in [2025_u16, 2021_u16] {
                if let Some(snap) = store.snapshots.get_mut(&yr) {
                    let res = match ds_id {
                        "SRC-COW-NMC-V7" => import_cow_nmc_csv(snap, &candidate),
                        "SRC-SIPRI-MILEX-2025" => import_sipri_milex_csv(snap, &candidate),
                        _ => import_atop_alliances_csv(snap, &candidate),
                    };
                    let rec = res.map_err(|e| ("LOCAL_IMPORT_ERR".to_string(), e.to_string()))?;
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
        items.push(LocalDatasetStatusItem {
            dataset_id: ds_id.to_string(),
            expected_filename: fname.to_string(),
            present: receipt.is_some(),
            official_download_url: url.to_string(),
            receipt,
        });
    }
    let sha_2025 = store
        .snapshots
        .get(&2025)
        .map(|s| s.snapshot_sha256_hex.clone())
        .unwrap_or_default();
    Ok(VerifyLocalSourcesResp {
        checked_directory: "data/local".to_string(),
        updated_snapshot_sha256_2025: sha_2025,
        status_items: items,
    })
}

async fn post_generate_dyad_theater_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
    Json(req): Json<GenerateDyadTheaterReq>,
) -> Response {
    if let Err(r) = parse_role(&query) {
        return r;
    }
    let year = req.as_of_year.unwrap_or(2025);
    let snap = {
        let store = state.coalition.read().await;
        let Some(s) = store.snapshots.get(&year) else {
            return err_json(
                StatusCode::UNPROCESSABLE_ENTITY,
                "UNSUPPORTED_YEAR",
                "Unsupported year",
            );
        };
        s.clone()
    };
    match generate_dyad_theater_from_snapshot(&snap, &req.side_a_iso3, &req.side_b_iso3) {
        Ok(resp) => ok_json("DYAD_THEATER_GENERATED", resp),
        Err((code, msg)) => err_json(StatusCode::UNPROCESSABLE_ENTITY, &code, msg),
    }
}

async fn post_verify_local_sources_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
) -> Response {
    if let Err(r) = parse_role(&query) {
        return r;
    }
    let local_dir = Path::new("data").join("local");
    match verify_and_ingest_local_dir(&state, &local_dir).await {
        Ok(resp) => ok_json("LOCAL_SOURCES_VERIFIED", resp),
        Err((code, msg)) => err_json(StatusCode::UNPROCESSABLE_ENTITY, &code, msg),
    }
}

async fn post_classroom_inject_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
    Json(req): Json<ClassroomInjectReq>,
) -> Response {
    let role = match parse_role(&query) {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    if !role.is_white_cell() {
        return err_json(
            StatusCode::FORBIDDEN,
            "WHITE_CELL_REQUIRED",
            "WhiteCellAdjudicator required for classroom seminar injects",
        );
    }
    let bad = |code: &str, msg: &str| err_json(StatusCode::UNPROCESSABLE_ENTITY, code, msg);
    if is_prohibited_wmd_identifier(&req.inject_code)
        || is_prohibited_wmd_identifier(&req.rationale)
    {
        return bad(
            "WMD_PROHIBITED",
            "Conventional injects only; WMD prohibited",
        );
    }
    if req.rationale.trim().len() < 6 {
        return bad(
            "RATIONALE_REQUIRED",
            "Instructor rationale (>= 6 chars) required",
        );
    }
    let is_side_a = match req.target_side.as_str() {
        "SIDE_A" | "side_a" => true,
        "SIDE_B" | "side_b" => false,
        _ => {
            return bad(
                "INVALID_TARGET_SIDE",
                "target_side must be SIDE_A or SIDE_B",
            )
        }
    };

    let mut store = state.coalition.write().await;
    let cur = if is_side_a {
        store.rflex.side_a_readiness_mult
    } else {
        store.rflex.side_b_readiness_mult
    };
    let clamp_r = |delta: f64| (cur + delta).clamp(0.25, 1.50);
    let (new_val, locator) = match req.inject_code.as_str() {
        "MUNITIONS_EMBARGO" => (clamp_r(-0.18), "UC-4 Inject: Munitions Embargo"),
        "CYBER_C2_DISRUPTION" => (clamp_r(-0.12), "UC-4 Inject: Cyber C2 Friction"),
        "RESERVE_MOBILIZATION_SURGE" => (clamp_r(0.15), "UC-4 Inject: Reserve Mobilization"),
        "ALLIANCE_DETERRENCE_SIGNAL" => (0.28, "UC-4 Inject: RAND RR-3144 Deterrence Signal"),
        other => {
            return bad(
                "UNKNOWN_INJECT_CODE",
                &format!("Unknown classroom inject `{other}`"),
            )
        }
    };

    let sv = SourcedValue {
        value: new_val,
        low: (new_val * 0.85).max(0.05),
        high: (new_val * 1.15).min(1.50),
        source_id: "polemos_seminar_analyst_v1".to_string(),
        locator: locator.to_string(),
        retrieved_on: "2026-11-13".to_string(),
        confidence: SourceConfidence::Likely,
        tier: DataSourceTier::AnalystAuthored,
        as_of_year: Some(2025),
        notes: None,
    };

    if req.inject_code == "ALLIANCE_DETERRENCE_SIGNAL" {
        if is_side_a {
            store.rflex.side_a_existential_override = Some(sv.clone());
        } else {
            store.rflex.side_b_existential_override = Some(sv.clone());
        }
    } else if is_side_a {
        store.rflex.side_a_readiness_mult = new_val;
    } else {
        store.rflex.side_b_readiness_mult = new_val;
    }

    let entry: AssumptionLedgerEntry = store.record_ledger_entry(
        "WhiteCellAdjudicator",
        "CLASSROOM_INJECT",
        &format!("{}:{}", req.target_side, req.inject_code),
        format!("{} -> {:.3}", req.inject_code, new_val),
        req.rationale,
        Some(sv),
    );
    ok_json("CLASSROOM_INJECT_APPLIED", entry)
}

pub fn build_stage2_coalition_router() -> Router<GatewayAppState> {
    let r = Router::new();
    let r = r.route(
        "/api/v1/theaters/generate",
        post(post_generate_dyad_theater_handler),
    );
    let r = r.route(
        "/api/v1/sources/verify-local",
        post(post_verify_local_sources_handler),
    );
    r.route(
        "/api/v1/adjudication/inject",
        post(post_classroom_inject_handler),
    )
}
