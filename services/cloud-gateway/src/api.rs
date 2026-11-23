//! HTTP REST status and C-BML order adjudication handlers for `cloud-gateway`.

pub use crate::cors::{is_allowed_local_origin, local_cors_middleware};
use crate::{GatewayAppState, SessionRole, WsSessionQuery};
use axum::{
    body::Bytes,
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sim_invariants::OrderValidator;

/// Canonical JSON success envelope returned by `/api/v1/*` endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiSuccessEnvelope<T> {
    pub status: String,
    pub code: String,
    pub data: T,
}

/// Role-filtered simulation status (`truth_entity_count` omitted for non-White-Cell roles per `SL-13`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionStatusData {
    pub run_id: String,
    pub tick_index: u64,
    pub role: SessionRole,
    pub filter_mode: String,
    pub state_sha256_hex: String,
    pub visible_track_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truth_entity_count: Option<usize>,
}

/// Deterministic tick outcome returned after adjudicating a sealed `ValidatedOrder`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderAdjudicatedData {
    pub tick_index: u64,
    pub state_sha256_hex: String,
    pub engagements_recorded: usize,
}

fn hex_sha256(digest: &[u8; 32]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn err_json(status: StatusCode, code: &str, msg: impl AsRef<str>) -> Response {
    let body = serde_json::json!({ "status": "error", "code": code, "message": msg.as_ref() });
    (status, Json(body)).into_response()
}

async fn get_status_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
) -> Response {
    let Ok(role) = query.parse_role() else {
        return err_json(StatusCode::BAD_REQUEST, "INVALID_ROLE", "Invalid role");
    };
    let world = state.world.read().await;
    let tracks = state.tracks.read().await;
    let viewer = role.viewer_faction_id();
    let visible_track_count = tracks
        .iter()
        .filter(|t| role.is_white_cell() || t.observer_faction_id == viewer)
        .count();
    let (filter_mode, truth_entity_count) = if role.is_white_cell() {
        let n = world
            .iter_units()
            .filter(|(_, u)| !u.is_disaggregated_container())
            .count();
        ("WhiteCellGroundTruth".to_string(), Some(n))
    } else {
        ("FactionSensorFiltered".to_string(), None)
    };
    Json(ApiSuccessEnvelope {
        status: "ok".to_string(),
        code: "SESSION_READY".to_string(),
        data: SessionStatusData {
            run_id: world.run_id().to_string(),
            tick_index: world.tick_index(),
            role,
            filter_mode,
            state_sha256_hex: hex_sha256(&world.compute_state_sha256()),
            visible_track_count,
            truth_entity_count,
        },
    })
    .into_response()
}

async fn post_orders_handler(
    Query(query): Query<WsSessionQuery>,
    State(state): State<GatewayAppState>,
    body: Bytes,
) -> Response {
    let Ok(role) = query.parse_role() else {
        return err_json(StatusCode::BAD_REQUEST, "INVALID_ROLE", "Invalid role");
    };
    if role == SessionRole::GreenNeutral {
        return err_json(StatusCode::FORBIDDEN, "OBSERVER_READ_ONLY", "Observer role");
    }
    let Ok(raw_json) = std::str::from_utf8(&body) else {
        return err_json(StatusCode::UNPROCESSABLE_ENTITY, "BAD_UTF8", "Bad UTF-8");
    };
    let validated = match OrderValidator::validate_json(raw_json) {
        Ok(v) => v,
        Err(sim_invariants::InvariantError::ProhibitedWmdWeapon(msg)) => {
            return err_json(StatusCode::UNPROCESSABLE_ENTITY, "WMD_PROHIBITED", msg);
        }
        Err(e) => {
            return err_json(StatusCode::UNPROCESSABLE_ENTITY, "BAD_CBML", e.to_string());
        }
    };
    if !role.is_white_cell() && validated.envelope().faction_id != role.viewer_faction_id() {
        return err_json(StatusCode::FORBIDDEN, "FACTION_MISMATCH", "Wrong faction");
    }
    let mut world = state.world.write().await;
    {
        let tracks = state.tracks.read().await;
        if let Err(msg) =
            crate::fow_guard::apply_role_scoped_order(&mut world, &tracks, role, validated)
        {
            return err_json(StatusCode::CONFLICT, "ORDER_CONFLICT", msg);
        }
    }
    let digest = world.step_tick_with_dt(1.0);
    let drained = world.drain_engagement_telemetry();
    let engagements_recorded = drained.len();
    {
        let mut tracks = state.tracks.write().await;
        let mut meta = state.meta.write().await;
        crate::wargame_engine::record_engagements(&world, &mut meta, drained);
        if meta.dynamic_sensors_enabled {
            *tracks = crate::wargame_engine::recompute_sensor_fow_tracks(&world, &meta);
        }
    }
    Json(ApiSuccessEnvelope {
        status: "ok".to_string(),
        code: "ORDER_ADJUDICATED".to_string(),
        data: OrderAdjudicatedData {
            tick_index: world.tick_index(),
            state_sha256_hex: hex_sha256(&digest),
            engagements_recorded,
        },
    })
    .into_response()
}

/// Builds the `/api/v1/*` sub-router wired into `build_gateway_router`.
pub fn build_api_router() -> Router<GatewayAppState> {
    Router::new()
        .route("/api/v1/status", get(get_status_handler))
        .route("/api/v1/orders", post(post_orders_handler))
        .merge(crate::wargame_api::build_wargame_router())
        .merge(crate::coalition_api::build_coalition_router())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{build_gateway_router, PerceptualTrackInput};
    use sim_core::{DeterministicWorldEcs, UnitEcsComponent, UnitInitSpec};
    use sim_geodesy::{EcefVec3, Wgs84Coord};
    use std::{net::SocketAddr, sync::Arc};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};
    use tokio::sync::RwLock;

    async fn send(a: SocketAddr, line: &str, body: &str) -> (u16, String, String) {
        let req = format!(
            "{line}\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let mut s = TcpStream::connect(a).await.unwrap();
        s.write_all(req.as_bytes()).await.unwrap();
        let mut raw = String::new();
        s.read_to_string(&mut raw).await.unwrap();
        let (h, b) = raw.split_once("\r\n\r\n").unwrap();
        let code = h.split_whitespace().nth(1).unwrap().parse().unwrap();
        (code, h.to_ascii_lowercase(), b.into())
    }

    async fn code(a: SocketAddr, m_path: &str, body: &str) -> u16 {
        send(a, &format!("{m_path} HTTP/1.1"), body).await.0
    }

    fn mk_unit(id: u64, faction: u16, pos: Wgs84Coord) -> UnitEcsComponent {
        UnitEcsComponent::new(UnitInitSpec {
            entity_id: id,
            faction_id: faction,
            sidc_2525e: "10031000161211000000".into(),
            position: pos,
            readiness_pct: 1.0,
            cohesion_pct: 1.0,
            fuel_kg: 2_000.0,
            hull_count: 8,
            munition_rounds: 120,
        })
    }

    #[tokio::test]
    async fn gateway_api_enforces_fail_closed_rbac_fow_cbml_and_loopback_cors() {
        let mut world = DeterministicWorldEcs::new("api-test-run", 77);
        let p1 = Wgs84Coord::new(50.45, 30.52, 120.0).unwrap();
        let p2 = Wgs84Coord::new(50.46, 30.53, 125.0).unwrap();
        world.register_unit(mk_unit(101, 1, p1));
        world.register_unit(mk_unit(202, 2, p2));
        let trk = PerceptualTrackInput {
            track_id: 901,
            observer_faction_id: 1,
            suspected_sidc_2525e: "10061000000000000000".into(),
            classification_confidence: 0.8,
            estimated_pos: p2,
            semi_major_m: 150.0,
            semi_minor_m: 90.0,
            orientation_deg: 20.0,
            estimated_vel_mps: EcefVec3::ZERO,
            last_detected_tick: 0,
            sensor_modality_mask: 1,
        };
        let state = GatewayAppState {
            world: Arc::new(RwLock::new(world)),
            tracks: Arc::new(RwLock::new(vec![trk])),
            meta: Arc::new(RwLock::new(
                crate::wargame_types::TheaterRuntimeState::default(),
            )),
            coalition: Arc::default(),
        };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, build_gateway_router(state))
                .await
                .unwrap()
        });

        assert_eq!(code(addr, "GET /api/v1/status", "").await, 400);
        assert_eq!(code(addr, "GET /api/v1/status?role=Root", "").await, 400);
        assert_eq!(code(addr, "POST /api/v1/orders", "{}").await, 400);
        assert_eq!(code(addr, "POST /api/v1/orders?role=Bad", "{}").await, 400);

        let blue_req =
            "GET /api/v1/status?role=BlueCommand HTTP/1.1\r\nOrigin: http://localhost:5173";
        let (cb, hb, bb) = send(addr, blue_req, "").await;
        assert_eq!(cb, 200);
        assert!(hb.contains("access-control-allow-origin: http://localhost:5173"));
        assert!(!bb.contains("truth_entity_count"));
        let blue: ApiSuccessEnvelope<SessionStatusData> = serde_json::from_str(&bb).unwrap();
        assert_eq!(blue.data.truth_entity_count, None);
        assert_eq!(blue.data.visible_track_count, 1);
        let init_sha = blue.data.state_sha256_hex;

        let white_req =
            "GET /api/v1/status?role=WhiteCellAdjudicator HTTP/1.1\r\nOrigin: https://evil.org";
        let (cw, he, bw) = send(addr, white_req, "").await;
        assert_eq!(cw, 200);
        assert!(!he.contains("access-control-allow-origin"));
        let white: ApiSuccessEnvelope<SessionStatusData> = serde_json::from_str(&bw).unwrap();
        assert_eq!(white.data.truth_entity_count, Some(2));

        let opt_ok = "OPTIONS /api/v1/status HTTP/1.1\r\nOrigin: http://127.0.0.1:5173";
        assert_eq!(send(addr, opt_ok, "").await.0, 204);
        let opt_bad = "OPTIONS /api/v1/status HTTP/1.1\r\nOrigin: https://evil.org";
        assert_eq!(send(addr, opt_bad, "").await.0, 403);
        assert_eq!(
            code(addr, "POST /api/v1/orders?role=GreenNeutral", "{}").await,
            403
        );
        assert_eq!(
            code(addr, "POST /api/v1/orders?role=BlueCommand", r#"{"bad":1}"#).await,
            422
        );

        let (_, _, bu) = send(addr, "GET /api/v1/status?role=BlueCommand HTTP/1.1", "").await;
        let unch: ApiSuccessEnvelope<SessionStatusData> = serde_json::from_str(&bu).unwrap();
        assert_eq!(unch.data.tick_index, 0);
        assert_eq!(unch.data.state_sha256_hex, init_sha);

        let miss = r#"{"order_id":"o-409","issuer_id":"hq","faction_id":1,"target_unit_ids":[999],"issued_tick":0,"c2_channel":"Fiber","payload_type":"MoveOrder","payload":{"kind":"MoveOrder","waypoints":[{"lat_deg":50.5,"lon_deg":30.6,"alt_m":100.0}],"speed_limit_mps":12.0,"domain":"Land"}}"#;
        assert_eq!(
            code(addr, "POST /api/v1/orders?role=BlueCommand", miss).await,
            409
        );

        let eng = r#"{"order_id":"o-1","issuer_id":"hq","faction_id":1,"target_unit_ids":[101],"issued_tick":0,"c2_channel":"Fiber","payload_type":"EngageOrder","payload":{"kind":"EngageOrder","target_track_or_node_id":202,"munition_sku_id":"M829A4","salvo_count":6,"max_range_m":5000.0}}"#;
        let (cok, _, bok) = send(addr, "POST /api/v1/orders?role=BlueCommand HTTP/1.1", eng).await;
        assert_eq!(cok, 200);
        let adj: ApiSuccessEnvelope<OrderAdjudicatedData> = serde_json::from_str(&bok).unwrap();
        assert_eq!(adj.code, "ORDER_ADJUDICATED");
        assert_eq!(adj.data.tick_index, 1);
        assert_eq!(adj.data.engagements_recorded, 1);
        assert_ne!(adj.data.state_sha256_hex, init_sha);
    }
}
