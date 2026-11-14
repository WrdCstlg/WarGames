#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

use desktop_tauri::gateway_sidecar::{
    ensure_local_gateway_running, resolve_workspace_root, DEFAULT_LOCAL_GATEWAY_BIND,
};
use std::net::SocketAddr;
use std::path::PathBuf;

// D-005: Upstream tauri-utils 2.10.2 expands `::std::collections::HashMap` inside `PluginConfig`
// codegen until Tauri v3 migrates to `BTreeMap`. Isolated strictly to this zero-logic wrapper.
#[allow(clippy::disallowed_types)]
fn load_tauri_context() -> tauri::Context<tauri::Wry> {
    tauri::generate_context!()
}

fn main() {
    let current_exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
    let working_root = resolve_workspace_root(&current_exe);
    let sandbox_root = working_root.join("assets");
    let _ = std::fs::create_dir_all(&sandbox_root);

    let bind_addr: SocketAddr = DEFAULT_LOCAL_GATEWAY_BIND
        .parse()
        .expect("valid loopback gateway socket address");
    let sidecar_guard = ensure_local_gateway_running(bind_addr, &current_exe, &working_root);

    desktop_tauri::build_tauri_app(sandbox_root, sidecar_guard)
        .run(load_tauri_context())
        .expect("error while running Polemos Tauri v2 desktop shell");
}
