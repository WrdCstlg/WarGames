#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

use desktop_tauri::gateway_sidecar::{
    ensure_local_gateway_running, is_loopback_gateway_reachable, resolve_sibling_gateway_binary,
    resolve_workspace_root,
};
use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::time::Duration;

#[test]
fn polemos_c4isr_icons_and_loopback_csp_contract_hold() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let icons_dir = manifest_dir.join("icons");

    let expected_pngs: [(&str, u32); 4] = [
        ("32x32.png", 32),
        ("128x128.png", 128),
        ("128x128@2x.png", 256),
        ("icon.png", 512),
    ];
    for (filename, dim) in expected_pngs {
        let bytes = std::fs::read(icons_dir.join(filename)).expect("read generated PNG icon");
        assert!(
            bytes.len() > 1_200,
            "{filename} must be a full RGBA icon (> 1200 B), got {} B",
            bytes.len()
        );
        assert_eq!(&bytes[0..8], b"\x89PNG\r\n\x1a\n", "{filename} PNG magic");
        assert_eq!(&bytes[12..16], b"IHDR", "{filename} IHDR chunk");
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        assert_eq!((w, h), (dim, dim), "{filename} dimensions");
    }

    let ico = std::fs::read(icons_dir.join("icon.ico")).expect("read generated icon.ico");
    assert!(
        ico.len() > 10_000,
        "icon.ico must carry multi-res RGBA frames"
    );
    assert_eq!(&ico[0..4], &[0, 0, 1, 0], "ICO reserved + type=1 header");
    let frame_count = u16::from_le_bytes([ico[4], ico[5]]);
    assert_eq!(
        frame_count, 4,
        "ICO must embed 16, 32, 48, and 256 px frames"
    );
    assert_eq!(
        [ico[6], ico[22], ico[38], ico[54]],
        [16, 32, 48, 0],
        "ICO frame widths (0 encodes 256 px)"
    );

    let conf_raw =
        std::fs::read_to_string(manifest_dir.join("tauri.conf.json")).expect("read tauri.conf");
    let conf: serde_json::Value = serde_json::from_str(&conf_raw).expect("parse tauri.conf");
    let csp = conf["app"]["security"]["csp"]
        .as_str()
        .expect("CSP string present");

    let connect_directive = csp
        .split(';')
        .map(str::trim)
        .find(|d| d.starts_with("connect-src "))
        .expect("connect-src directive present");
    assert!(connect_directive.contains("http://127.0.0.1:18088"));
    assert!(connect_directive.contains("ws://127.0.0.1:18088"));
    assert!(
        !connect_directive.contains('*'),
        "connect-src must never permit wildcard origins: {connect_directive}"
    );
    for token in connect_directive.split_whitespace().skip(1) {
        let allowed = matches!(
            token,
            "'self'"
                | "polemos-asset:"
                | "ipc:"
                | "http://ipc.localhost"
                | "https://ipc.localhost"
                | "http://127.0.0.1:18088"
                | "ws://127.0.0.1:18088"
                | "http://127.0.0.1:8080"
                | "ws://127.0.0.1:8080"
        );
        assert!(
            allowed,
            "non-loopback connect-src token prohibited: {token}"
        );
    }
}

#[test]
fn gateway_sidecar_reuses_live_loopback_listener_and_rejects_remote_bind() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral loopback");
    let addr = listener.local_addr().expect("ephemeral addr");
    assert!(is_loopback_gateway_reachable(
        addr,
        Duration::from_millis(100)
    ));

    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("repo root");
    let fake_exe = repo_root
        .join("target")
        .join("release")
        .join(if cfg!(windows) {
            "desktop-tauri.exe"
        } else {
            "desktop-tauri"
        });

    assert_eq!(resolve_workspace_root(&fake_exe), repo_root);
    let sibling = resolve_sibling_gateway_binary(&fake_exe);
    assert!(sibling.to_string_lossy().contains("cloud-gateway"));

    let guard = ensure_local_gateway_running(addr, &fake_exe, repo_root);
    assert!(
        !guard.was_spawned_by_shell(),
        "must reuse existing listener without spawning duplicate sidecar"
    );

    let non_loopback: SocketAddr = "192.0.2.10:18088".parse().expect("TEST-NET-1 addr");
    assert!(!is_loopback_gateway_reachable(
        non_loopback,
        Duration::from_millis(20)
    ));
    let remote_guard = ensure_local_gateway_running(non_loopback, &fake_exe, repo_root);
    assert!(!remote_guard.was_spawned_by_shell());
}

#[test]
fn multi_domain_cartography_img_src_csp_allowlist_and_atlas_hold() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("repo root");

    let conf_raw =
        std::fs::read_to_string(manifest_dir.join("tauri.conf.json")).expect("read tauri.conf");
    let conf: serde_json::Value = serde_json::from_str(&conf_raw).expect("parse tauri.conf");
    let csp = conf["app"]["security"]["csp"]
        .as_str()
        .expect("CSP string present");

    let img_directive = csp
        .split(';')
        .map(str::trim)
        .find(|d| d.starts_with("img-src "))
        .expect("img-src directive present");

    let required_tile_hosts = [
        "https://tile.openstreetmap.org",
        "https://server.arcgisonline.com",
        "https://services.arcgisonline.com",
        "https://tiles.maps.eox.at",
        "https://*.tile.opentopomap.org",
        "https://basemap.nationalmap.gov",
        "https://tiles.openseamap.org",
    ];
    assert!(
        !img_directive.contains("cartocdn.com"),
        "watermarked keyless CARTO origin must remain removed under D-033: {img_directive}"
    );
    for host in required_tile_hosts {
        assert!(
            img_directive.split_whitespace().any(|tok| tok == host),
            "missing required multi-domain HTTPS tile origin in img-src: {host}"
        );
    }

    for token in img_directive.split_whitespace().skip(1) {
        assert_ne!(
            token, "*",
            "bare wildcard img-src prohibited under SE-4: {img_directive}"
        );
        assert!(
            !token.starts_with("http://"),
            "cleartext HTTP external tile origin prohibited in img-src: {token}"
        );
        let allowed = matches!(token, "'self'" | "polemos-asset:" | "data:" | "blob:")
            || required_tile_hosts.contains(&token);
        assert!(allowed, "unapproved img-src origin token: {token}");
    }

    let atlas_path = repo_root
        .join("packages")
        .join("ui-client")
        .join("public")
        .join("wargame-geo.json");
    let atlas_raw = std::fs::read_to_string(&atlas_path).expect("read bundled wargame-geo.json");
    let atlas: serde_json::Value =
        serde_json::from_str(&atlas_raw).expect("parse bundled wargame-geo.json");
    assert_eq!(atlas["source_id"].as_str(), Some("SRC-NE-110M"));
    assert_eq!(atlas["license"].as_str(), Some("PUBLIC_DOMAIN_CC0"));
    let polys = atlas["landPolygons"]
        .as_array()
        .expect("landPolygons array present");
    assert!(
        polys.len() >= 280,
        "global Natural Earth sovereign vector atlas must include >= 280 polygons, got {}",
        polys.len()
    );
    let mut iso_codes = std::collections::BTreeSet::new();
    for poly in polys {
        if let Some(iso) = poly["iso3"].as_str() {
            if iso != "UNK" {
                iso_codes.insert(iso.to_string());
            }
        }
        let coords = poly["coords"].as_array().expect("coords array");
        assert!(coords.len() >= 3, "polygon ring requires >= 3 vertices");
        for pair in coords.windows(2) {
            let lon_a = pair[0][1].as_f64().expect("lon_a");
            let lon_b = pair[1][1].as_f64().expect("lon_b");
            assert!(
                (lon_b - lon_a).abs() <= 90.0,
                "antimeridian ring jump detected in {}: {} -> {}",
                poly["name"],
                lon_a,
                lon_b
            );
        }
    }
    assert!(
        iso_codes.len() >= 170,
        "global vector atlas must cover >= 170 sovereign ISO3 territories, got {}",
        iso_codes.len()
    );
}
