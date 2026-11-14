#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Ring 3 Native Desktop Shell (`desktop-tauri`).

pub mod asset_protocol;
pub mod gateway_sidecar;
pub mod ipc_commands;

use gateway_sidecar::GatewaySidecarGuard;
use ipc_commands::DesktopSimHandle;
use std::path::PathBuf;

/// Builds and configures the Tauri v2 application with the async `polemos-asset://` protocol,
/// managed loopback `GatewaySidecarGuard`, and non-blocking Tokio IPC command handlers.
pub fn build_tauri_app(
    asset_sandbox_root: PathBuf,
    sidecar_guard: GatewaySidecarGuard,
) -> tauri::Builder<tauri::Wry> {
    tauri::Builder::default()
        .manage(DesktopSimHandle::default())
        .manage(sidecar_guard)
        .register_asynchronous_uri_scheme_protocol(
            "polemos-asset",
            move |_ctx, request, responder| {
                let root = asset_sandbox_root.clone();
                let uri_path = request.uri().path().to_string();
                let range_header = request
                    .headers()
                    .get(http::header::RANGE)
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_string);

                tauri::async_runtime::spawn(async move {
                    let response = asset_protocol::serve_asset_range(
                        &root,
                        &uri_path,
                        range_header.as_deref(),
                    )
                    .await;
                    responder.respond(response);
                });
            },
        )
        .invoke_handler(tauri::generate_handler![
            ipc_commands::submit_cbml_order,
            ipc_commands::advance_sim_tick,
        ])
}
