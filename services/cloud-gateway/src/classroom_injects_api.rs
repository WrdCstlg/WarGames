//! White-Cell Classroom Seminar Inject Handler (`UC-4`, `D-026` / `GW-T11`).

use crate::{
    api::ApiSuccessEnvelope, coalition_types::AssumptionLedgerEntry, GatewayAppState, SessionRole,
    WsSessionQuery,
};
use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use polemos_schemas::{DataSourceTier, SourceConfidence, SourcedValue};
use serde::{Deserialize, Serialize};
use sim_invariants::is_prohibited_wmd_identifier;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClassroomInjectReq {
    pub inject_code: String,
    pub target_side: String,
    pub rationale: String,
}

fn err_resp(status: StatusCode, code: &str, msg: &str) -> Response {
    let body = serde_json::json!({ "status": "error", "code": code, "message": msg });
    (status, Json(body)).into_response()
}

fn parse_role(q: &WsSessionQuery) -> Result<SessionRole, (StatusCode, &'static str, &'static str)> {
    q.parse_role().map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            "INVALID_ROLE",
            "Invalid or missing RBAC role",
        )
    })
}

pub async fn post_classroom_inject_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
    Json(req): Json<ClassroomInjectReq>,
) -> Response {
    let role = match parse_role(&query) {
        Ok(r) => r,
        Err((st, c, m)) => return err_resp(st, c, m),
    };
    if !role.is_white_cell() {
        return err_resp(
            StatusCode::FORBIDDEN,
            "WHITE_CELL_REQUIRED",
            "WhiteCell required",
        );
    }
    let bad = |code: &str, msg: &str| err_resp(StatusCode::UNPROCESSABLE_ENTITY, code, msg);
    if is_prohibited_wmd_identifier(&req.inject_code)
        || is_prohibited_wmd_identifier(&req.rationale)
    {
        return bad("WMD_PROHIBITED", "Conventional injects only");
    }
    if req.rationale.trim().len() < 6 {
        return bad("RATIONALE_REQUIRED", "Rationale (>= 6 chars) required");
    }
    let is_side_a = match req.target_side.as_str() {
        "SIDE_A" | "side_a" => true,
        "SIDE_B" | "side_b" => false,
        _ => return bad("INVALID_TARGET_SIDE", "Must be SIDE_A or SIDE_B"),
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
    Json(ApiSuccessEnvelope {
        status: "ok".to_string(),
        code: "CLASSROOM_INJECT_APPLIED".to_string(),
        data: entry,
    })
    .into_response()
}
