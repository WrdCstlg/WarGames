#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

use desktop_tauri::asset_protocol::serve_asset_range;
use desktop_tauri::ipc_commands::{
    advance_sim_tick, submit_cbml_order, DesktopSimHandle, TickStepResponse,
};
use http::{header, StatusCode};
use sim_invariants::OrderValidator;
use std::io::Write;

async fn submit_order_via_handle(
    handle: &DesktopSimHandle,
    raw_order_json: String,
) -> Result<String, String> {
    let validated = OrderValidator::validate_json(&raw_order_json).map_err(|e| e.to_string())?;
    let order_id = validated.envelope().order_id.clone();

    let mut world = handle.world.lock().await;
    world
        .apply_validated_order(&validated)
        .map_err(|e| e.to_string())?;
    Ok(order_id)
}

async fn step_tick_via_handle(handle: &DesktopSimHandle) -> TickStepResponse {
    let mut world = handle.world.lock().await;
    let digest = world.step_tick();
    let state_hash_hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    TickStepResponse {
        run_id: world.run_id().to_string(),
        tick_index: world.tick_index(),
        state_hash_hex,
    }
}

#[tokio::test]
async fn polemos_asset_protocol_blocks_traversal_fuzz_and_reassembles_pmtiles_chunks() {
    let outer_dir =
        std::env::temp_dir().join(format!("polemos_adv_asset_outer_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&outer_dir);
    let sandbox_dir = outer_dir.join("airgap_sandbox");
    let nested_tiles_dir = sandbox_dir.join("tiles");
    std::fs::create_dir_all(&nested_tiles_dir).expect("create sandbox directories");

    // Place a canary file outside the sandbox to verify zero out-of-sandbox byte leakage
    let outside_canary = b"CANARY_OUTSIDE_AIRGAP_SANDBOX_DO_NOT_SERVE";
    {
        let mut f =
            std::fs::File::create(outer_dir.join("secret.txt")).expect("create outside canary");
        f.write_all(outside_canary).expect("write canary");
    }

    // Build a 4,096-byte synthetic binary PMTiles v3 archive fixture
    let mut pmtiles_bytes = Vec::with_capacity(4_096);
    pmtiles_bytes.extend_from_slice(b"PMTiles\x03");
    while pmtiles_bytes.len() < 4_096 {
        let idx = pmtiles_bytes.len() as u64;
        let mixed = idx
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .rotate_left(17)
            .to_le_bytes();
        let take_n = (4_096 - pmtiles_bytes.len()).min(mixed.len());
        pmtiles_bytes.extend_from_slice(&mixed[..take_n]);
    }
    assert_eq!(pmtiles_bytes.len(), 4_096);

    {
        let mut f = std::fs::File::create(nested_tiles_dir.join("baltic_theater.pmtiles"))
            .expect("create synthetic pmtiles");
        f.write_all(&pmtiles_bytes).expect("write pmtiles bytes");
    }

    // 1. Adversarial traversal & encoding payloads must fail closed with 403 FORBIDDEN
    let forbidden_uris = [
        "/../secret.txt",
        "/tiles/../../Cargo.toml",
        r"\..\secret.txt",
        r"/\..\secret.txt",
        "/%2e%2e%2fsecret.txt",
        "/%2E%2E%2Fsecret.txt",
        "/tiles/%2e%2e/%2e%2e/secret.txt",
        "/\0/../secret.txt",
        "/",
    ];
    for uri in forbidden_uris {
        let resp = serve_asset_range(&sandbox_dir, uri, Some("bytes=0-15")).await;
        assert_eq!(
            resp.status(),
            StatusCode::FORBIDDEN,
            "traversal payload `{uri}` must be rejected with 403 FORBIDDEN"
        );
        assert!(
            !resp
                .body()
                .windows(outside_canary.len())
                .any(|w| w == outside_canary),
            "canary bytes leaked on `{uri}`"
        );
    }

    // Null-byte injection against an existing asset must never C-truncate into 200/206 success
    for nul_uri in [
        "/tiles/baltic_theater.pmtiles\0.json",
        "/tiles/baltic_theater.pmtiles\0",
    ] {
        let resp = serve_asset_range(&sandbox_dir, nul_uri, None).await;
        assert!(
            resp.status() == StatusCode::FORBIDDEN || resp.status() == StatusCode::NOT_FOUND,
            "null-byte URI `{nul_uri}` must fail closed with 403/404, got {}",
            resp.status()
        );
        assert_ne!(resp.body().as_slice(), pmtiles_bytes.as_slice());
    }

    // 2. Malformed HTTP Range headers must fail closed with 416 RANGE_NOT_SATISFIABLE
    let malformed_ranges = [
        "bytes=500-100",
        "bytes=999999-1000000",
        "units=0-10",
        "bytes=0-10,20-30",
        "bytes=-64",
        "bytes=NaN-100",
    ];
    for bad_range in malformed_ranges {
        let resp = serve_asset_range(
            &sandbox_dir,
            "/tiles/baltic_theater.pmtiles",
            Some(bad_range),
        )
        .await;
        assert_eq!(
            resp.status(),
            StatusCode::RANGE_NOT_SATISFIABLE,
            "malformed Range `{bad_range}` must return 416"
        );
        assert_eq!(
            resp.headers()
                .get(header::CONTENT_RANGE)
                .and_then(|v| v.to_str().ok()),
            Some("bytes */4096")
        );
        assert!(resp.body().is_empty());
    }

    // 3. Sequential HTTP 206 Partial Content chunks must reassemble byte-for-byte into the 4,096-byte PMTiles fixture
    let chunk_bounds: [(u64, u64, String); 6] = [
        (0, 126, "bytes=0-126".to_string()),
        (127, 511, "bytes=127-511".to_string()),
        (512, 1_535, "bytes=512-1535".to_string()),
        (1_536, 2_999, "bytes=1536-2999".to_string()),
        (3_000, 3_899, "bytes=3000-3899".to_string()),
        (3_900, 4_095, "bytes=3900-".to_string()),
    ];
    let mut reassembled = Vec::with_capacity(4_096);
    for (expected_start, expected_end, range_hdr) in &chunk_bounds {
        let resp = serve_asset_range(
            &sandbox_dir,
            "/tiles/baltic_theater.pmtiles",
            Some(range_hdr.as_str()),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(
            resp.headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok()),
            Some("application/vnd.pmtiles")
        );
        assert_eq!(
            resp.headers()
                .get(header::ACCEPT_RANGES)
                .and_then(|v| v.to_str().ok()),
            Some("bytes")
        );
        let expected_cr = format!("bytes {expected_start}-{expected_end}/4096");
        assert_eq!(
            resp.headers()
                .get(header::CONTENT_RANGE)
                .and_then(|v| v.to_str().ok()),
            Some(expected_cr.as_str())
        );
        let expected_len = (expected_end - expected_start + 1) as usize;
        assert_eq!(resp.body().len(), expected_len);
        reassembled.extend_from_slice(resp.body());
    }
    assert_eq!(
        reassembled, pmtiles_bytes,
        "sequential 206 Partial Content chunks must reassemble to exact binary PMTiles payload"
    );

    let _ = std::fs::remove_dir_all(&outer_dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn async_tokio_ipc_handle_isolates_invalid_cbml_and_preserves_state_digest() {
    // Compile-time verification that Tauri async IPC command handlers stay exported with expected signatures
    let _ = (submit_cbml_order, advance_sim_tick);

    let handle = DesktopSimHandle::default();
    let (initial_tick, initial_digest) = {
        let world = handle.world.lock().await;
        (world.tick_index(), world.compute_state_sha256())
    };
    assert_eq!(initial_tick, 0);

    let adversarial_orders = [
        "{malformed_json_syntax",
        r#"{"order_id":"BAD-EXTRA","issuer_id":"UI","faction_id":1,"target_unit_ids":[101],"issued_tick":0,"c2_channel":"Fiber","payload_type":"MoveOrder","hallucinated":true,"payload":{"kind":"MoveOrder","waypoints":[{"lat_deg":50.5,"lon_deg":30.6,"alt_m":180.0}],"speed_limit_mps":12.0,"domain":"Land"}}"#,
        r#"{"order_id":"BAD-MISMATCH","issuer_id":"UI","faction_id":1,"target_unit_ids":[101],"issued_tick":0,"c2_channel":"Fiber","payload_type":"MoveOrder","payload":{"kind":"ROEChangeOrder","weapons_free":true,"max_collateral_tier":1,"auto_intercept_salvos":true}}"#,
        r#"{"order_id":"BAD-LAT","issuer_id":"UI","faction_id":1,"target_unit_ids":[101],"issued_tick":0,"c2_channel":"Fiber","payload_type":"MoveOrder","payload":{"kind":"MoveOrder","waypoints":[{"lat_deg":94.0,"lon_deg":30.6,"alt_m":180.0}],"speed_limit_mps":12.0,"domain":"Land"}}"#,
        r#"{"order_id":"BAD-SALVO-ZERO","issuer_id":"UI","faction_id":1,"target_unit_ids":[101],"issued_tick":0,"c2_channel":"Fiber","payload_type":"EngageOrder","payload":{"kind":"EngageOrder","target_track_or_node_id":999,"munition_sku_id":"SKU-1","salvo_count":0,"max_range_m":5000.0}}"#,
        r#"{"order_id":"BAD-FACTION","issuer_id":"RED","faction_id":2,"target_unit_ids":[101],"issued_tick":0,"c2_channel":"Fiber","payload_type":"MoveOrder","payload":{"kind":"MoveOrder","waypoints":[{"lat_deg":50.5,"lon_deg":30.6,"alt_m":180.0}],"speed_limit_mps":12.0,"domain":"Land"}}"#,
        r#"{"order_id":"BAD-ENTITY","issuer_id":"UI","faction_id":1,"target_unit_ids":[99999],"issued_tick":0,"c2_channel":"Fiber","payload_type":"MoveOrder","payload":{"kind":"MoveOrder","waypoints":[{"lat_deg":50.5,"lon_deg":30.6,"alt_m":180.0}],"speed_limit_mps":12.0,"domain":"Land"}}"#,
        r#"{"order_id":"BAD-MAGAZINE","issuer_id":"UI","faction_id":1,"target_unit_ids":[101],"issued_tick":0,"c2_channel":"Fiber","payload_type":"EngageOrder","payload":{"kind":"EngageOrder","target_track_or_node_id":101,"munition_sku_id":"SKU-1","salvo_count":500,"max_range_m":5000.0}}"#,
    ];

    // Phase 1: Concurrent invalid C-BML JSON bombardment must leave tick 0 and digest untouched
    let mut reject_tasks = Vec::new();
    for idx in 0..16usize {
        let h = handle.clone();
        let payload = adversarial_orders[idx % adversarial_orders.len()].to_string();
        reject_tasks.push(tokio::spawn(async move {
            submit_order_via_handle(&h, payload).await
        }));
    }
    for task in reject_tasks {
        assert!(task.await.expect("join invalid order task").is_err());
    }
    {
        let world = handle.world.lock().await;
        assert_eq!(world.tick_index(), 0);
        assert!(world.applied_order_ids().is_empty());
        assert_eq!(world.compute_state_sha256(), initial_digest);
    }

    // Phase 2: Submit a valid MoveOrder, then interleave concurrent async tick steps with concurrent invalid C-BML orders
    let valid_move_json = r#"{"order_id":"IPC-VALID-MOVE-01","issuer_id":"DESKTOP-HQ","faction_id":1,"target_unit_ids":[101],"issued_tick":0,"c2_channel":"Fiber","payload_type":"MoveOrder","payload":{"kind":"MoveOrder","waypoints":[{"lat_deg":50.4600,"lon_deg":30.5400,"alt_m":180.0}],"speed_limit_mps":15.0,"domain":"Land"}}"#;

    let clean_ref = DesktopSimHandle::default();
    assert_eq!(
        submit_order_via_handle(&clean_ref, valid_move_json.to_string())
            .await
            .unwrap(),
        "IPC-VALID-MOVE-01"
    );
    let mut expected_steps = Vec::with_capacity(6);
    for _ in 0..6 {
        expected_steps.push(step_tick_via_handle(&clean_ref).await);
    }

    assert_eq!(
        submit_order_via_handle(&handle, valid_move_json.to_string())
            .await
            .unwrap(),
        "IPC-VALID-MOVE-01"
    );

    let mut tick_tasks = Vec::with_capacity(6);
    let mut bad_order_tasks = Vec::with_capacity(12);
    for idx in 0..12usize {
        let h_bad = handle.clone();
        let bad_json = adversarial_orders[idx % adversarial_orders.len()].to_string();
        bad_order_tasks.push(tokio::spawn(async move {
            submit_order_via_handle(&h_bad, bad_json).await
        }));
        if idx < 6 {
            let h_tick = handle.clone();
            tick_tasks.push(tokio::spawn(
                async move { step_tick_via_handle(&h_tick).await },
            ));
        }
    }

    for bad_task in bad_order_tasks {
        assert!(bad_task.await.expect("join concurrent bad order").is_err());
    }
    let mut observed_steps = Vec::with_capacity(6);
    for tick_task in tick_tasks {
        observed_steps.push(tick_task.await.expect("join concurrent tick step"));
    }
    observed_steps.sort_by_key(|r| r.tick_index);

    assert_eq!(observed_steps.len(), 6);
    for (obs, exp) in observed_steps.iter().zip(expected_steps.iter()) {
        assert_eq!(obs.run_id, exp.run_id);
        assert_eq!(obs.tick_index, exp.tick_index);
        assert_eq!(
            obs.state_hash_hex, exp.state_hash_hex,
            "concurrent rejected C-BML orders must never perturb async tick SHA-256 progression"
        );
    }

    let final_world = handle.world.lock().await;
    assert_eq!(final_world.tick_index(), 6);
    assert_eq!(final_world.applied_order_ids(), &["IPC-VALID-MOVE-01"]);
}
