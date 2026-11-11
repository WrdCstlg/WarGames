#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

use std::path::PathBuf;

// D-005: Upstream tauri-utils 2.10.2 expands `::std::collections::HashMap` inside `PluginConfig`
// codegen until Tauri v3 migrates to `BTreeMap`. Isolated strictly to this zero-logic wrapper.
#[allow(clippy::disallowed_types)]
fn load_tauri_context() -> tauri::Context<tauri::Wry> {
    tauri::generate_context!()
}

fn main() {
    let sandbox_root = std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("assets");
    let _ = std::fs::create_dir_all(&sandbox_root);

    desktop_tauri::build_tauri_app(sandbox_root)
        .run(load_tauri_context())
        .expect("error while running Polemos Tauri v2 desktop shell");
}
