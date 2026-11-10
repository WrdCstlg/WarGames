#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

fn main() {
    let sandbox_root = std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("assets");
    let _ = std::fs::create_dir_all(&sandbox_root);

    desktop_tauri::build_tauri_app(sandbox_root)
        .run(tauri::generate_context!())
        .expect("error while running Polemos Tauri v2 desktop shell");
}
