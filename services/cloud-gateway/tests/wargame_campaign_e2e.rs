#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! End-to-end integration & adversarial verification suite for the Joint Multi-Domain
//! Conventional Wargaming System (`D-014`):
//! 1. Conventional-only catalog (`wmd_allowed == false`), 4 theaters, Air/Navy/Sub/Infantry/Armor/Arty/SAM.
//! 2. `SL-13` Perceptual Fog-of-War on `/api/v1/cop` (`truth_units` omitted & zero raw enemy coords).
//! 3. `HTTP 422 WMD_PROHIBITED` rejection of nuclear/chemical/biological orders on `/api/v1/orders`.
//! 4. Joint reserve force deployment (`/api/v1/deploy`) & cross-faction `403 FACTION_MISMATCH`.
//! 5. Live simulation clock stepping with `HtnDoctrinePlanner` AI opponent (`/api/v1/step`) and
//!    scenario switching (`/api/v1/scenario`) across Taiwan Strait, Korea, Eastern Med, and Baltic.

use cloud_gateway::{
    api::ApiSuccessEnvelope,
    build_gateway_router,
    wargame_types::{CatalogResponseData, CopResponseData},
    GatewayAppState,
};
use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

async fn http_req(addr: SocketAddr, method_path: &str, body: &str) -> (u16, String) {
    let req = format!(
        "{method_path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut s = TcpStream::connect(addr).await.expect("connect test socket");
    s.write_all(req.as_bytes()).await.expect("write request");
    let mut raw = String::new();
    s.read_to_string(&mut raw).await.expect("read response");
    let (hdr, resp_body) = raw.split_once("\r\n\r\n").expect("valid HTTP response");
    let status = hdr
        .split_whitespace()
        .nth(1)
        .expect("HTTP status token")
        .parse::<u16>()
        .expect("numeric HTTP status");
    (status, resp_body.to_string())
}

#[tokio::test]
async fn joint_wargame_enforces_no_wmd_sl13_fow_joint_deployments_and_multi_theater_ai_campaign() {
    let state = GatewayAppState::from_theater_or_default(Some("suwalki_baltic"));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, build_gateway_router(state))
            .await
            .unwrap();
    });

    // 1. Verify catalog exposes 4 theaters, 15 conventional weapons, 14 reserve templates, and zero WMD
    let (cat_code, cat_body) = http_req(addr, "GET /api/v1/theaters", "").await;
    assert_eq!(cat_code, 200);
    let cat: ApiSuccessEnvelope<CatalogResponseData> = serde_json::from_str(&cat_body).unwrap();
    assert!(cat.data.conventional_only);
    assert!(!cat.data.wmd_allowed);
    assert_eq!(cat.data.theaters.len(), 4);
    assert_eq!(cat.data.weapons.len(), 15);
    assert!(cat.data.reserves.len() >= 14);

    // 2. Verify SL-13 Perceptual Fog-of-War on /api/v1/cop (BlueCommand vs WhiteCellAdjudicator)
    let (wc_code, wc_body) = http_req(addr, "GET /api/v1/cop?role=WhiteCellAdjudicator", "").await;
    assert_eq!(wc_code, 200);
    let wc: ApiSuccessEnvelope<CopResponseData> = serde_json::from_str(&wc_body).unwrap();
    let truth_units = wc
        .data
        .truth_units
        .expect("WhiteCellAdjudicator receives truth_units");
    assert_eq!(truth_units.len(), 20);
    let has_af = truth_units.iter().any(|u| u.branch == "AirForce");
    let has_navy = truth_units.iter().any(|u| u.branch == "Navy");
    let has_sub = truth_units.iter().any(|u| u.branch == "Subsurface");
    let has_inf = truth_units.iter().any(|u| u.branch == "Infantry");
    assert!(has_af && has_navy && has_sub && has_inf);

    let (blue_code, blue_body) = http_req(addr, "GET /api/v1/cop?role=BlueCommand", "").await;
    assert_eq!(blue_code, 200);
    assert!(
        !blue_body.contains("truth_units"),
        "BlueCommand JSON must completely omit truth_units field per SL-13"
    );
    let blue: ApiSuccessEnvelope<CopResponseData> = serde_json::from_str(&blue_body).unwrap();
    assert!(blue.data.truth_units.is_none());
    assert!(blue.data.own_units.iter().all(|u| u.faction_id == 1));
    assert!(!blue.data.sensor_tracks.is_empty());

    // Ensure noisy sensor track coordinates never match exact Red ground-truth coordinates
    for trk in &blue.data.sensor_tracks {
        if let Some(red_truth) = truth_units.iter().find(|u| u.entity_id == trk.track_id) {
            let d_lat = (trk.lat_deg - red_truth.lat_deg).abs();
            let d_lon = (trk.lon_deg - red_truth.lon_deg).abs();
            assert!(
                d_lat > 1e-6 || d_lon > 1e-6,
                "Sensor track {} leaked exact ground-truth coordinates",
                trk.track_id
            );
        }
    }

    // 3. Verify Ring 1A -> Ring 3 HTTP 422 WMD_PROHIBITED gate across nuclear & chemical SKUs
    for prohibited_sku in [
        "SKU-B61-12-THERMONUCLEAR",
        "SKU-VX-CHEMICAL-SHELL",
        "SKU-POSEIDON-NUCLEAR-TORPEDO",
    ] {
        let wmd_order = format!(
            r#"{{"order_id":"ORD-WMD-1","issuer_id":"Blue-HQ","faction_id":1,"target_unit_ids":[102],"issued_tick":0,"c2_channel":"Satcom","payload_type":"EngageOrder","payload":{{"kind":"EngageOrder","target_track_or_node_id":202,"munition_sku_id":"{prohibited_sku}","salvo_count":1,"max_range_m":150000.0}}}}"#
        );
        let (wmd_status, wmd_resp) =
            http_req(addr, "POST /api/v1/orders?role=BlueCommand", &wmd_order).await;
        assert_eq!(wmd_status, 422, "WMD SKU {prohibited_sku} must be rejected");
        assert!(
            wmd_resp.contains("WMD_PROHIBITED"),
            "Expected WMD_PROHIBITED error code, got: {wmd_resp}"
        );
    }

    // 4. Verify conventional BVR/Cruise Air Force strike succeeds (HTTP 200 ORDER_ADJUDICATED)
    let conv_order = r#"{"order_id":"ORD-CONV-1","issuer_id":"Blue-AOC","faction_id":1,"target_unit_ids":[102],"issued_tick":0,"c2_channel":"VhfTactical","payload_type":"EngageOrder","payload":{"kind":"EngageOrder","target_track_or_node_id":203,"munition_sku_id":"SKU-AGM158B-JASSM","salvo_count":6,"max_range_m":460000.0}}"#;
    let (conv_status, conv_resp) =
        http_req(addr, "POST /api/v1/orders?role=BlueCommand", conv_order).await;
    assert_eq!(conv_status, 200, "Conventional strike failed: {conv_resp}");
    assert!(conv_resp.contains("ORDER_ADJUDICATED"));

    // 5. Deploy Air Force, Navy, and Mechanized Infantry reserves; reject opposing-faction deploy
    for (tpl_id, lat, lon) in [
        ("blue_af_f35", 55.55, 22.80),
        ("blue_navy_ddg", 55.05, 18.95),
        ("blue_inf_mech", 54.12, 22.65),
    ] {
        let dep_body = format!(r#"{{"template_id":"{tpl_id}","lat_deg":{lat},"lon_deg":{lon}}}"#);
        let (dep_code, dep_resp) =
            http_req(addr, "POST /api/v1/deploy?role=BlueCommand", &dep_body).await;
        assert_eq!(dep_code, 200, "Deploy {tpl_id} failed: {dep_resp}");
        assert!(dep_resp.contains("UNIT_DEPLOYED"));
    }
    let bad_dep = r#"{"template_id":"red_af_flanker","lat_deg":54.8,"lon_deg":20.5}"#;
    let (bad_dep_code, _) = http_req(addr, "POST /api/v1/deploy?role=BlueCommand", bad_dep).await;
    assert_eq!(bad_dep_code, 403);

    // 6. Step simulation clock with AI opponent enabled
    let (step_code, step_resp) = http_req(
        addr,
        "POST /api/v1/step?role=BlueCommand",
        r#"{"dt_s":45.0,"steps":2,"ai_opponent":true}"#,
    )
    .await;
    assert_eq!(step_code, 200);
    assert!(step_resp.contains("SIM_STEPPED"));

    // 7. Switch scenarios across Taiwan Strait, Korean Peninsula, and Eastern Med
    for tid in ["taiwan_strait", "korean_peninsula", "eastern_med"] {
        let sc_body = format!(r#"{{"theater_id":"{tid}"}}"#);
        let (sc_code, sc_resp) =
            http_req(addr, "POST /api/v1/scenario?role=BlueCommand", &sc_body).await;
        assert_eq!(sc_code, 200, "Scenario {tid} failed: {sc_resp}");
        assert!(sc_resp.contains("THEATER_LOADED"));
    }
}
