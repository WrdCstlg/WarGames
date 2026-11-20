//! Playable Joint Multi-Domain Wargame REST endpoints (`/api/v1/theaters`, `/api/v1/cop`,
//! `/api/v1/scenario`, `/api/v1/step`, `/api/v1/deploy`) enforcing `SL-13` and `NoWmdInvariant`.

use crate::{
    api::ApiSuccessEnvelope,
    campaign_stepper::{ensure_initial_flot_recorded, execute_campaign_steps, StepExecutionParams},
    live_outcome::compute_live_outcome_summary,
    theater_catalog::{build_joint_theater, list_global_theaters, list_theaters},
    wargame_engine::{deploy_reserve_unit, recompute_sensor_fow_tracks},
    wargame_types::{
        map_unit_dto, BdaEventDto, CatalogResponseData, CopResponseData, CopTrackDto, CopUnitDto,
        DeployReserveReq, SalvoVectorDto, ScenarioSwitchReq, StepSimReq, TheaterRuntimeState,
    },
    weapons_catalog::{conventional_weapons_catalog, reserve_unit_templates},
    GatewayAppState, SessionRole, WsSessionQuery,
};
use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};

fn hex_sha(d: &[u8; 32]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

fn err_resp(code_http: StatusCode, code: &str, msg: impl AsRef<str>) -> Response {
    let body = serde_json::json!({ "status": "error", "code": code, "message": msg.as_ref() });
    (code_http, Json(body)).into_response()
}

fn check_cmd_role(q: &WsSessionQuery) -> Result<SessionRole, (StatusCode, &'static str)> {
    let role = q
        .parse_role()
        .map_err(|_| (StatusCode::BAD_REQUEST, "INVALID_ROLE"))?;
    if role == SessionRole::GreenNeutral {
        return Err((StatusCode::FORBIDDEN, "OBSERVER_READ_ONLY"));
    }
    Ok(role)
}

async fn get_theaters_handler(
    State(state): State<GatewayAppState>,
) -> Json<ApiSuccessEnvelope<CatalogResponseData>> {
    let mut theaters = list_theaters();
    let mut global_theaters = list_global_theaters();
    let active = state.meta.read().await.descriptor.clone();
    if theaters.iter().all(|t| t.id != active.id) && active.id.starts_with("dyad:") {
        theaters.push(active.clone());
    }
    if global_theaters.iter().all(|t| t.id != active.id) {
        global_theaters.push(active);
    }
    Json(ApiSuccessEnvelope {
        status: "ok".to_string(),
        code: "CATALOG_READY".to_string(),
        data: CatalogResponseData {
            conventional_only: true,
            wmd_allowed: false,
            theaters,
            global_theaters,
            weapons: conventional_weapons_catalog(),
            reserves: reserve_unit_templates(),
        },
    })
}

async fn get_cop_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
) -> Response {
    let Ok(role) = query.parse_role() else {
        return err_resp(StatusCode::BAD_REQUEST, "INVALID_ROLE", "Invalid role");
    };
    let world = state.world.read().await;
    let tracks = state.tracks.read().await;
    let meta = state.meta.read().await;
    let viewer = role.viewer_faction_id();

    let (filter_mode, own_units, truth_units) = if role.is_white_cell() {
        let all: Vec<CopUnitDto> = world
            .iter_units()
            .filter(|(_, u)| !u.is_disaggregated_container())
            .map(|(_, u)| map_unit_dto(u, &meta))
            .collect();
        ("WhiteCellGroundTruth".to_string(), Vec::new(), Some(all))
    } else {
        let own: Vec<CopUnitDto> = world
            .iter_units()
            .filter(|(_, u)| !u.is_disaggregated_container() && u.faction_id() == viewer)
            .map(|(_, u)| map_unit_dto(u, &meta))
            .collect();
        ("FactionSensorFiltered".to_string(), own, None)
    };

    let sensor_tracks: Vec<CopTrackDto> = tracks
        .iter()
        .filter(|t| role.is_white_cell() || t.observer_faction_id == viewer)
        .map(|t| CopTrackDto {
            track_id: t.track_id,
            observer_faction_id: t.observer_faction_id,
            suspected_sidc_2525e: t.suspected_sidc_2525e.clone(),
            confidence: t.classification_confidence,
            lat_deg: t.estimated_pos.lat_deg,
            lon_deg: t.estimated_pos.lon_deg,
            alt_m: t.estimated_pos.alt_m,
            cep_m: t.semi_major_m,
            sensor_mask: t.sensor_modality_mask,
        })
        .collect();

    let bda_feed: Vec<BdaEventDto> = meta
        .bda_log
        .iter()
        .filter(|e| {
            role.is_white_cell() || e.shooter_faction == viewer || e.target_faction == viewer
        })
        .cloned()
        .collect();
    let recent_salvos: Vec<SalvoVectorDto> = meta
        .recent_salvos
        .iter()
        .filter(|s| role.is_white_cell() || s.shooter_faction == viewer)
        .cloned()
        .collect();
    let loss_src = truth_units.as_deref().unwrap_or(&own_units);
    let own_losses: u32 = loss_src
        .iter()
        .map(|u| u.initial_hulls.saturating_sub(u.hull_count))
        .sum();
    let confirmed_enemy_kills: u32 = bda_feed
        .iter()
        .filter(|e| role.is_white_cell() || e.shooter_faction == viewer)
        .map(|e| e.kills)
        .sum();

    let live_outcome = Some(compute_live_outcome_summary(&world, &meta, role));

    Json(ApiSuccessEnvelope {
        status: "ok".to_string(),
        code: "COP_READY".to_string(),
        data: CopResponseData {
            run_id: world.run_id().to_string(),
            tick_index: world.tick_index(),
            role,
            filter_mode,
            state_sha256_hex: hex_sha(&world.compute_state_sha256()),
            theater: meta.descriptor.clone(),
            own_units,
            sensor_tracks,
            truth_units,
            bda_feed,
            recent_salvos,
            own_losses,
            confirmed_enemy_kills,
            sim_elapsed_seconds: world.sim_elapsed_seconds(),
            last_step_dt_s: meta.last_step_dt_s,
            live_outcome,
        },
    })
    .into_response()
}

async fn post_scenario_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
    Json(req): Json<ScenarioSwitchReq>,
) -> Response {
    if let Err((st, cd)) = check_cmd_role(&query) {
        return err_resp(st, cd, cd);
    }
    let Some((desc, new_world, unit_meta)) = build_joint_theater(&req.theater_id) else {
        return err_resp(
            StatusCode::UNPROCESSABLE_ENTITY,
            "UNKNOWN_THEATER",
            "Unknown theater_id",
        );
    };
    let mut new_meta = TheaterRuntimeState::from_joint(desc, unit_meta);
    ensure_initial_flot_recorded(&new_world, &mut new_meta);
    let new_tracks = recompute_sensor_fow_tracks(&new_world, &new_meta);
    let sha = hex_sha(&new_world.compute_state_sha256());
    *state.world.write().await = new_world;
    *state.tracks.write().await = new_tracks;
    *state.meta.write().await = new_meta;
    Json(serde_json::json!({
        "status": "ok", "code": "THEATER_LOADED",
        "data": { "theater_id": req.theater_id, "tick_index": 0, "state_sha256_hex": sha }
    }))
    .into_response()
}

async fn post_step_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
    Json(req): Json<StepSimReq>,
) -> Response {
    let role = match check_cmd_role(&query) {
        Ok(r) => r,
        Err((st, cd)) => return err_resp(st, cd, cd),
    };
    let ai_factions: Vec<u16> = if !req.ai_opponent {
        Vec::new()
    } else if role.is_white_cell() {
        vec![1, 2]
    } else if role == SessionRole::BlueCommand {
        vec![2]
    } else {
        vec![1]
    };
    let mut world = state.world.write().await;
    let mut tracks = state.tracks.write().await;
    let mut meta = state.meta.write().await;
    let outcome = execute_campaign_steps(
        &mut world,
        &mut tracks,
        &mut meta,
        &StepExecutionParams {
            dt_s: req.dt_s,
            steps: req.steps.clamp(1, 240),
            ai_opponent: req.ai_opponent,
            auto_adaptive: req.auto_adaptive,
            ai_factions,
        },
    );
    let live_outcome = compute_live_outcome_summary(&world, &meta, role);
    let sha = hex_sha(&world.compute_state_sha256());
    Json(serde_json::json!({
        "status": "ok", "code": "SIM_STEPPED",
        "data": {
            "tick_index": world.tick_index(),
            "state_sha256_hex": sha,
            "engagements_recorded": outcome.engagements_recorded,
            "effective_dt_s": outcome.effective_dt_s,
            "sim_elapsed_seconds": world.sim_elapsed_seconds(),
            "live_outcome": live_outcome
        }
    }))
    .into_response()
}

async fn post_deploy_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
    Json(req): Json<DeployReserveReq>,
) -> Response {
    let role = match check_cmd_role(&query) {
        Ok(r) => r,
        Err((st, cd)) => return err_resp(st, cd, cd),
    };
    let Some(tpl) = reserve_unit_templates()
        .into_iter()
        .find(|t| t.template_id == req.template_id)
    else {
        return err_resp(
            StatusCode::UNPROCESSABLE_ENTITY,
            "UNKNOWN_TEMPLATE",
            "Unknown template",
        );
    };
    if !role.is_white_cell() && tpl.faction_id != role.viewer_faction_id() {
        return err_resp(StatusCode::FORBIDDEN, "FACTION_MISMATCH", "Wrong faction");
    }
    let mut world = state.world.write().await;
    let mut tracks = state.tracks.write().await;
    let mut meta = state.meta.write().await;
    let Ok(entity_id) = deploy_reserve_unit(
        &mut world,
        &mut meta,
        &req.template_id,
        req.lat_deg,
        req.lon_deg,
    ) else {
        return err_resp(
            StatusCode::UNPROCESSABLE_ENTITY,
            "BAD_COORDS",
            "Invalid coordinates",
        );
    };
    *tracks = recompute_sensor_fow_tracks(&world, &meta);
    let sha = hex_sha(&world.compute_state_sha256());
    Json(serde_json::json!({
        "status": "ok", "code": "UNIT_DEPLOYED",
        "data": { "entity_id": entity_id, "state_sha256_hex": sha }
    }))
    .into_response()
}

pub fn build_wargame_router() -> Router<GatewayAppState> {
    Router::new()
        .route("/api/v1/theaters", get(get_theaters_handler))
        .route("/api/v1/cop", get(get_cop_handler))
        .route("/api/v1/scenario", post(post_scenario_handler))
        .route("/api/v1/step", post(post_step_handler))
        .route("/api/v1/deploy", post(post_deploy_handler))
}
