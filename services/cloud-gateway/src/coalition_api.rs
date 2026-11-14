//! Phase 9 Global Coalition, Open-Source Catalog & RFLEX REST Endpoints (`GW-T05b`).

use crate::{
    api::ApiSuccessEnvelope,
    coalition_engine::{
        apply_rflex_adjudication_override, execute_coalition_campaign,
        validate_coalition_with_snapshot,
    },
    coalition_types::{
        CountriesListResponse, CountriesQuery, CountryDetailResponse, LaunchCoalitionScenarioReq,
        RflexAdjudicationOverrideReq, SourcesCatalogResponse, ValidateCoalitionReq,
        ValidateCoalitionResp,
    },
    GatewayAppState, SessionRole, WsSessionQuery,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use polemos_schemas::ForceInventory;
use serde::Serialize;
use sim_analytics::compute_open_composite_index;

fn err_resp(status: StatusCode, code: &str, msg: impl AsRef<str>) -> Response {
    let body = serde_json::json!({ "status": "error", "code": code, "message": msg.as_ref() });
    (status, Json(body)).into_response()
}

fn bad_role() -> Response {
    err_resp(
        StatusCode::BAD_REQUEST,
        "INVALID_ROLE",
        "Invalid or missing RBAC role",
    )
}

fn ok_json<T: Serialize>(code: &str, data: T) -> Response {
    Json(ApiSuccessEnvelope {
        status: "ok".to_string(),
        code: code.to_string(),
        data,
    })
    .into_response()
}

fn parse_role_str(raw: Option<&str>) -> Result<SessionRole, StatusCode> {
    WsSessionQuery {
        role: raw.map(str::to_string),
    }
    .parse_role()
}

async fn get_countries_handler(
    Query(query): Query<CountriesQuery>,
    State(state): State<GatewayAppState>,
) -> Response {
    if parse_role_str(query.role.as_deref()).is_err() {
        return bad_role();
    }
    let year = query.as_of_year.unwrap_or(2025);
    let weights = query.weights();
    let store = state.coalition.read().await;
    let Some(snap) = store.snapshots.get(&year) else {
        return err_resp(
            StatusCode::UNPROCESSABLE_ENTITY,
            "UNSUPPORTED_YEAR",
            "Unsupported year",
        );
    };
    let profiles: Vec<_> = snap.countries.values().cloned().collect();
    let Ok(balance_rows) = compute_open_composite_index(&profiles, &weights) else {
        return err_resp(
            StatusCode::UNPROCESSABLE_ENTITY,
            "INVALID_WEIGHTS",
            "Invalid weights",
        );
    };
    ok_json(
        "COUNTRIES_READY",
        CountriesListResponse {
            as_of_year: year,
            available_years: snap.available_years.clone(),
            snapshot_sha256_hex: snap.snapshot_sha256_hex.clone(),
            weights_used: weights,
            countries: profiles,
            balance_rows,
            flashpoint_dyads: snap.flashpoint_dyads.clone(),
            alliance_hints: snap.alliance_hints.clone(),
        },
    )
}

async fn get_country_detail_handler(
    Path(iso3): Path<String>,
    Query(query): Query<CountriesQuery>,
    State(state): State<GatewayAppState>,
) -> Response {
    if parse_role_str(query.role.as_deref()).is_err() {
        return bad_role();
    }
    let year = query.as_of_year.unwrap_or(2025);
    let code = iso3.to_ascii_uppercase();
    let store = state.coalition.read().await;
    let Some(snap) = store.snapshots.get(&year) else {
        return err_resp(
            StatusCode::UNPROCESSABLE_ENTITY,
            "UNSUPPORTED_YEAR",
            "Unsupported year",
        );
    };
    let Some(profile) = snap.countries.get(&code).cloned() else {
        return err_resp(StatusCode::NOT_FOUND, "UNKNOWN_COUNTRY", "Unknown ISO-3");
    };
    let all_profiles: Vec<_> = snap.countries.values().cloned().collect();
    let Ok(rows) = compute_open_composite_index(&all_profiles, &query.weights()) else {
        return err_resp(
            StatusCode::UNPROCESSABLE_ENTITY,
            "INVALID_WEIGHTS",
            "Invalid weights",
        );
    };
    let balance = rows
        .into_iter()
        .find(|r| r.iso3 == code)
        .expect("country in balance");
    let inventory = snap
        .inventories
        .get(&code)
        .cloned()
        .unwrap_or(ForceInventory {
            iso3: code,
            as_of_year: year,
            entries: Vec::new(),
        });
    ok_json(
        "COUNTRY_DETAIL_READY",
        CountryDetailResponse {
            profile,
            inventory,
            balance,
        },
    )
}

async fn get_sources_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
) -> Response {
    if parse_role_str(query.role.as_deref()).is_err() {
        return bad_role();
    }
    let store = state.coalition.read().await;
    let s25 = store.snapshots.get(&2025).expect("2025 snapshot");
    let s21 = store.snapshots.get(&2021).expect("2021 snapshot");
    ok_json(
        "SOURCES_READY",
        SourcesCatalogResponse {
            selection_rule: s25.selection_rule,
            snapshot_sha256_2025: s25.snapshot_sha256_hex.clone(),
            snapshot_sha256_2021: s21.snapshot_sha256_hex.clone(),
            manifest: s25.manifest.clone(),
            local_receipts: s25.local_dataset_digests.values().cloned().collect(),
        },
    )
}

async fn get_ledger_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
) -> Response {
    if parse_role_str(query.role.as_deref()).is_err() {
        return bad_role();
    }
    let store = state.coalition.read().await;
    ok_json("LEDGER_READY", store.assumption_ledger.clone())
}

async fn get_run_handler(
    Path(run_id): Path<String>,
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
) -> Response {
    if parse_role_str(query.role.as_deref()).is_err() {
        return bad_role();
    }
    let store = state.coalition.read().await;
    match store.completed_runs.get(&run_id).cloned() {
        Some(rec) => ok_json("COALITION_RUN_READY", rec),
        None => err_resp(StatusCode::NOT_FOUND, "UNKNOWN_RUN", "Unknown run_id"),
    }
}

async fn post_validate_coalition_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
    Json(req): Json<ValidateCoalitionReq>,
) -> Response {
    if parse_role_str(query.role.as_deref()).is_err() {
        return bad_role();
    }
    let year = req.as_of_year.unwrap_or(2025);
    let base_snap = {
        let store = state.coalition.read().await;
        let Some(s) = store.snapshots.get(&year) else {
            return err_resp(
                StatusCode::UNPROCESSABLE_ENTITY,
                "UNSUPPORTED_YEAR",
                "Unsupported year",
            );
        };
        s.clone()
    };
    match validate_coalition_with_snapshot(&base_snap, &req) {
        Ok((snap, _, pkg)) => {
            let total_allocated_units = pkg.allocations().iter().map(|a| a.allocated_units).sum();
            ok_json(
                "COALITION_VALIDATED",
                ValidateCoalitionResp {
                    valid: true,
                    as_of_year: year,
                    snapshot_sha256_hex: snap.snapshot_sha256_hex,
                    allocated_forces: pkg.allocations().to_vec(),
                    total_allocated_units,
                },
            )
        }
        Err((code, msg)) => err_resp(StatusCode::UNPROCESSABLE_ENTITY, &code, msg),
    }
}

async fn post_launch_coalition_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
    Json(req): Json<LaunchCoalitionScenarioReq>,
) -> Response {
    let Ok(role) = parse_role_str(query.role.as_deref()) else {
        return bad_role();
    };
    if role == SessionRole::GreenNeutral {
        return err_resp(
            StatusCode::FORBIDDEN,
            "OBSERVER_READ_ONLY",
            "Observer read-only",
        );
    }
    match execute_coalition_campaign(&state, req, &format!("{role:?}")).await {
        Ok(rec) => ok_json("COALITION_CAMPAIGN_COMPLETED", rec),
        Err((code, msg)) => err_resp(StatusCode::UNPROCESSABLE_ENTITY, &code, msg),
    }
}

async fn post_adjudication_override_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
    Json(req): Json<RflexAdjudicationOverrideReq>,
) -> Response {
    let Ok(role) = parse_role_str(query.role.as_deref()) else {
        return bad_role();
    };
    if !role.is_white_cell() {
        return err_resp(
            StatusCode::FORBIDDEN,
            "WHITE_CELL_REQUIRED",
            "WhiteCellAdjudicator required",
        );
    }
    match apply_rflex_adjudication_override(&state, req, "WhiteCellAdjudicator").await {
        Ok(entry) => ok_json("RFLEX_OVERRIDE_LOGGED", entry),
        Err((code, msg)) => err_resp(StatusCode::UNPROCESSABLE_ENTITY, &code, msg),
    }
}

pub fn build_coalition_router() -> Router<GatewayAppState> {
    Router::new()
        .route("/api/v1/countries", get(get_countries_handler))
        .route("/api/v1/countries/:iso3", get(get_country_detail_handler))
        .route("/api/v1/sources", get(get_sources_handler))
        .route("/api/v1/ledger", get(get_ledger_handler))
        .route("/api/v1/runs/:run_id", get(get_run_handler))
        .route(
            "/api/v1/coalitions/validate",
            post(post_validate_coalition_handler),
        )
        .route(
            "/api/v1/scenarios/coalition",
            post(post_launch_coalition_handler),
        )
        .route(
            "/api/v1/adjudication/override",
            post(post_adjudication_override_handler),
        )
        .merge(crate::replication_api::build_replication_router())
        .merge(crate::tier_a_and_local_api::build_stage2_coalition_router())
}
