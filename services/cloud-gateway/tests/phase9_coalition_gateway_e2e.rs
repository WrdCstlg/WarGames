#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Real-socket integration & adversarial verification suite for `GW-T05b`:
//! `UC-1`..`UC-4`, `D-019` existential nuclear deterrence war-termination, `NoWmdInvariant` (`SSN` vs `SSBN`),
//! White-Cell `RFLEX` override RBAC gate, and `SL-13` Fog-of-War on multi-country coalitions.

use cloud_gateway::{
    api::ApiSuccessEnvelope,
    build_gateway_router,
    coalition_types::{
        AssumptionLedgerEntry, CoalitionRunRecord, CountriesListResponse, CountryDetailResponse,
        SourcesCatalogResponse, ValidateCoalitionResp,
    },
    serialize_world_state_frame_for_role,
    wargame_types::CopResponseData,
    GatewayAppState, SessionRole,
};
use polemos_schemas::wire;
use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

async fn http_req(addr: SocketAddr, method_path: &str, body: &str) -> (u16, String) {
    let req = format!(
        "{method_path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut s = TcpStream::connect(addr).await.expect("connect socket");
    s.write_all(req.as_bytes()).await.expect("write req");
    let mut raw = String::new();
    s.read_to_string(&mut raw).await.expect("read resp");
    let (hdr, resp_body) = raw.split_once("\r\n\r\n").expect("valid HTTP frame");
    let status = hdr
        .split_whitespace()
        .nth(1)
        .expect("status code")
        .parse::<u16>()
        .expect("u16 status");
    (status, resp_body.to_string())
}

#[tokio::test]
async fn coalition_gateway_enforces_uc1_uc4_d019_deterrence_rflex_rbac_wmd_and_sl13_fow() {
    let state = GatewayAppState::default();
    let app_state_ref = state.clone();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, build_gateway_router(state))
            .await
            .unwrap();
    });

    // 1. Fail-closed RBAC check on missing/invalid role
    assert_eq!(http_req(addr, "GET /api/v1/countries", "").await.0, 400);
    assert_eq!(
        http_req(addr, "GET /api/v1/sources?role=Admin", "").await.0,
        400
    );

    // 2. UC-1 Static Balance & Sources Catalog
    let (c_code, c_body) = http_req(
        addr,
        "GET /api/v1/countries?role=BlueCommand&as_of_year=2025&w_gdp=0.25&w_mex=0.25",
        "",
    )
    .await;
    assert_eq!(c_code, 200);
    let c_env: ApiSuccessEnvelope<CountriesListResponse> = serde_json::from_str(&c_body).unwrap();
    assert!(c_env.data.countries.len() >= 45);
    assert_eq!(c_env.data.available_years, vec![2021, 2025]);
    assert_eq!(c_env.data.balance_rows.len(), c_env.data.countries.len());

    let (usa_code, usa_body) =
        http_req(addr, "GET /api/v1/countries/USA?role=BlueCommand", "").await;
    assert_eq!(usa_code, 200);
    let usa_env: ApiSuccessEnvelope<CountryDetailResponse> =
        serde_json::from_str(&usa_body).unwrap();
    assert_eq!(usa_env.data.profile.iso3, "USA");
    assert!(usa_env
        .data
        .inventory
        .entries
        .iter()
        .any(|e| e.equipment_class.class_code() == "CLS-SSN"));

    let (src_code, src_body) = http_req(addr, "GET /api/v1/sources?role=GreenNeutral", "").await;
    assert_eq!(src_code, 200);
    let src_env: ApiSuccessEnvelope<SourcesCatalogResponse> =
        serde_json::from_str(&src_body).unwrap();
    assert_ne!(
        src_env.data.snapshot_sha256_2025,
        src_env.data.snapshot_sha256_2021
    );

    // 3. NoWmdInvariant: CLS-SSN passes validation, SSBN / ICBM rejected with 422 WMD_PROHIBITED
    let sv_interop = r#"{"value":0.88,"low":0.78,"high":0.95,"source_id":"SRC-RAND-RR1253","locator":"RAND RR-1253 NATO C2","retrieved_on":"2026-11-12","confidence":"Likely","tier":"BUNDLED"}"#;
    let sv_brk = r#"{"value":0.42,"low":0.32,"high":0.52,"source_id":"SRC-RAND-MR638","locator":"Davis MR-638 breakpoint","retrieved_on":"2026-11-12","confidence":"Likely","tier":"BUNDLED"}"#;

    let ssn_valid_req = format!(
        r#"{{"as_of_year":2025,"sides":[
            {{"side_id":"SIDE-A","name":"NATO North","faction_id":1,"lead_nation":"USA","members":["USA","POL","SWE"],"commitments":[
                {{"iso3":"USA","front_id":"baltic","equipment_class":"CLS-SSN","committed_share":0.25}},
                {{"iso3":"POL","front_id":"baltic","equipment_class":"MainBattleTank","committed_share":0.60}},
                {{"iso3":"SWE","front_id":"baltic","equipment_class":"MultiroleFighter","committed_share":0.50}}
            ],"interoperability_factor":{sv_interop},"will_to_fight_breakpoint":{sv_brk}}},
            {{"side_id":"SIDE-B","name":"Eastern Group","faction_id":2,"lead_nation":"RUS","members":["RUS","BLR"],"commitments":[
                {{"iso3":"RUS","front_id":"baltic","equipment_class":"MainBattleTank","committed_share":0.35}},
                {{"iso3":"RUS","front_id":"baltic","equipment_class":"LongRangeSam","committed_share":0.30}},
                {{"iso3":"BLR","front_id":"baltic","equipment_class":"InfantryFightingVehicleApc","committed_share":0.50}}
            ],"interoperability_factor":{sv_interop},"will_to_fight_breakpoint":{sv_brk}}}
        ],"neutrals":["FIN"]}}"#
    );
    let (v_ok_code, v_ok_body) = http_req(
        addr,
        "POST /api/v1/coalitions/validate?role=BlueCommand",
        &ssn_valid_req,
    )
    .await;
    assert_eq!(
        v_ok_code, 200,
        "SSN coalition validation failed: {v_ok_body}"
    );
    let v_ok: ApiSuccessEnvelope<ValidateCoalitionResp> = serde_json::from_str(&v_ok_body).unwrap();
    assert!(v_ok.data.valid && v_ok.data.total_allocated_units > 0);

    let ssbn_bad_req = ssn_valid_req.replace("CLS-SSN", "SSBN");
    let (ssbn_code, ssbn_body) = http_req(
        addr,
        "POST /api/v1/coalitions/validate?role=BlueCommand",
        &ssbn_bad_req,
    )
    .await;
    assert_eq!(ssbn_code, 422);
    assert!(ssbn_body.contains("WMD_PROHIBITED"), "got: {ssbn_body}");

    // 4. UC-4 Classroom RFLEX Adjudication Override RBAC Gate (WhiteCellAdjudicator ONLY)
    let rflex_payload = r#"{"target_scope":"SIDE_B_EXISTENTIAL_THRESHOLD","override_value":{"value":0.22,"low":0.18,"high":0.28,"source_id":"SRC-RAND-RR3144","locator":"Mazarr RR-3144 seminar sensitivity override","retrieved_on":"2026-11-12","confidence":"Likely","tier":"ANALYST_AUTHORED"},"rationale":"Seminar inject: heightened existential sensitivity on core territorial loss"}"#;
    for non_wc in ["BlueCommand", "RedCommand", "GreenNeutral"] {
        let (forbid_code, forbid_body) = http_req(
            addr,
            &format!("POST /api/v1/adjudication/override?role={non_wc}"),
            rflex_payload,
        )
        .await;
        assert_eq!(
            forbid_code, 403,
            "Non-White-Cell role {non_wc} must be rejected on RFLEX override"
        );
        assert!(forbid_body.contains("WHITE_CELL_REQUIRED"));
    }

    let (wc_ov_code, wc_ov_body) = http_req(
        addr,
        "POST /api/v1/adjudication/override?role=WhiteCellAdjudicator",
        rflex_payload,
    )
    .await;
    assert_eq!(
        wc_ov_code, 200,
        "White Cell RFLEX override failed: {wc_ov_body}"
    );
    let ov_env: ApiSuccessEnvelope<AssumptionLedgerEntry> =
        serde_json::from_str(&wc_ov_body).unwrap();
    assert_eq!(ov_env.data.category, "RFLEX_ADJUDICATION");

    // 5. UC-2 + UC-3 + D-019 Existential Deterrence Campaign + SL-13 Fog-of-War
    let launch_req = format!(
        r#"{{"scenario_id":"baltic-2025-seminar","name":"Baltic Coalition Deterrence Seminar","session_purpose":"SystemExploration","theater_ref":"suwalki_baltic","as_of_year":2025,"master_seed":20261112,"campaign_ticks":6,"mc_runs":120,"enable_extended_umbrella":true,"sides":[
            {{"side_id":"SIDE-A","name":"NATO Coalition","faction_id":1,"lead_nation":"USA","members":["USA","POL","SWE"],"commitments":[
                {{"iso3":"USA","front_id":"baltic","equipment_class":"CLS-SSN","committed_share":0.35}},
                {{"iso3":"USA","front_id":"baltic","equipment_class":"MultiroleFighter","committed_share":0.30}},
                {{"iso3":"POL","front_id":"baltic","equipment_class":"MainBattleTank","committed_share":0.75}},
                {{"iso3":"SWE","front_id":"baltic","equipment_class":"MultiroleFighter","committed_share":0.60}}
            ],"interoperability_factor":{sv_interop},"will_to_fight_breakpoint":{sv_brk}}},
            {{"side_id":"SIDE-B","name":"Eastern Grouping","faction_id":2,"lead_nation":"RUS","members":["RUS","BLR"],"commitments":[
                {{"iso3":"RUS","front_id":"baltic","equipment_class":"MainBattleTank","committed_share":0.15}},
                {{"iso3":"BLR","front_id":"baltic","equipment_class":"InfantryFightingVehicleApc","committed_share":0.25}}
            ],"interoperability_factor":{sv_interop},"will_to_fight_breakpoint":{sv_brk}}}
        ],"neutrals":["FIN"]}}"#
    );
    assert_eq!(
        http_req(
            addr,
            "POST /api/v1/scenarios/coalition?role=GreenNeutral",
            &launch_req
        )
        .await
        .0,
        403
    );

    let (run_code, run_body) = http_req(
        addr,
        "POST /api/v1/scenarios/coalition?role=WhiteCellAdjudicator",
        &launch_req,
    )
    .await;
    assert_eq!(run_code, 200, "Coalition campaign failed: {run_body}");
    let run_env: ApiSuccessEnvelope<CoalitionRunRecord> = serde_json::from_str(&run_body).unwrap();
    let rec = run_env.data;
    assert_eq!(rec.final_state_sha256.len(), 64);
    assert!(
        rec.boulding_lsg_by_iso3["POL"] > rec.boulding_lsg_by_iso3["USA"],
        "Boulding LSG must penalize transoceanic USA deployment relative to adjacent POL"
    );
    assert!(rec.sweep_report.deterrence_summary.side_b_nuclear_backed);
    assert!(
        rec.sweep_report.deterrence_summary.existential_standoff_probability > 0.0,
        "D-019 ExistentialDeterrenceStandoff must trigger when nuclear-backed Side B crosses existential threshold"
    );
    assert!(rec.sweep_report.tornado_bars.len() >= 4);
    assert_eq!(rec.sweep_report.rdm_regret_table.len(), 3);
    assert!(rec.aar_markdown.contains("D-019"));
    assert!(rec.aar_markdown.contains("EXPLORATORY MODELING ONLY"));

    // 6. Verify SL-13 Fog-of-War on live COP JSON & FlatBuffers wire frames after coalition spawn
    let (cop_b_code, cop_b_body) = http_req(addr, "GET /api/v1/cop?role=BlueCommand", "").await;
    assert_eq!(cop_b_code, 200);
    assert!(!cop_b_body.contains("truth_units"));
    let cop_b: ApiSuccessEnvelope<CopResponseData> = serde_json::from_str(&cop_b_body).unwrap();
    assert!(cop_b.data.truth_units.is_none());
    assert!(cop_b.data.own_units.iter().all(|u| u.faction_id == 1));

    let world_guard = app_state_ref.world.read().await;
    let tracks_guard = app_state_ref.tracks.read().await;
    for r in [
        SessionRole::BlueCommand,
        SessionRole::RedCommand,
        SessionRole::GreenNeutral,
    ] {
        let fb = serialize_world_state_frame_for_role(&world_guard, &tracks_guard, r);
        let wf = wire::root_as_world_state_frame(&fb).unwrap();
        assert!(
            wf.truth_entities().is_none(),
            "SL-13 wire violation for {r:?}"
        );
    }
    let wc_fb = serialize_world_state_frame_for_role(
        &world_guard,
        &tracks_guard,
        SessionRole::WhiteCellAdjudicator,
    );
    let wc_wf = wire::root_as_world_state_frame(&wc_fb).unwrap();
    assert!(wc_wf.truth_entities().unwrap().len() >= 7);
}
