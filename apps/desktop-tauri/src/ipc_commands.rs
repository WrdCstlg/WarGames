#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Async-only Tokio IPC command handlers for the Tauri v2 shell.
//! Every command runs asynchronously so the native OS WebView UI thread never blocks.

use serde::{Deserialize, Serialize};
use sim_core::{DeterministicWorldEcs, UnitEcsComponent, UnitInitSpec};
use sim_geodesy::Wgs84Coord;
use sim_invariants::OrderValidator;
use std::sync::Arc;
use tokio::sync::Mutex;

/// Shared async simulation state managed by the Tauri desktop shell.
#[derive(Debug, Clone)]
pub struct DesktopSimHandle {
    pub world: Arc<Mutex<DeterministicWorldEcs>>,
}

impl Default for DesktopSimHandle {
    fn default() -> Self {
        let mut world = DeterministicWorldEcs::new("desktop-local-run", 0x504F_4C45_4D4F_5301);
        if let Ok(origin) = Wgs84Coord::new(50.4501, 30.5234, 179.0) {
            world.register_unit(UnitEcsComponent::new(UnitInitSpec {
                entity_id: 101,
                faction_id: 1,
                sidc_2525e: "10031000161211000000".to_string(),
                position: origin,
                readiness_pct: 1.0,
                cohesion_pct: 1.0,
                fuel_kg: 2_500.0,
                hull_count: 4,
                munition_rounds: 120,
            }));
        }
        Self {
            world: Arc::new(Mutex::new(world)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TickStepResponse {
    pub run_id: String,
    pub tick_index: u64,
    pub state_hash_hex: String,
}

/// Asynchronously validates a C-BML order JSON string via `sim-invariants` and applies it to `sim-core`.
#[tauri::command]
pub async fn submit_cbml_order(
    state: tauri::State<'_, DesktopSimHandle>,
    raw_order_json: String,
) -> Result<String, String> {
    let validated = OrderValidator::validate_json(&raw_order_json).map_err(|e| e.to_string())?;
    let order_id = validated.envelope().order_id.clone();

    let mut world = state.world.lock().await;
    world
        .apply_validated_order(&validated)
        .map_err(|e| e.to_string())?;

    Ok(order_id)
}

/// Asynchronously steps the deterministic simulation core by one tick on a Tokio worker.
#[tauri::command]
pub async fn advance_sim_tick(
    state: tauri::State<'_, DesktopSimHandle>,
) -> Result<TickStepResponse, String> {
    let mut world = state.world.lock().await;
    let digest = world.step_tick();
    let hex_str: String = digest.iter().map(|b| format!("{b:02x}")).collect();

    Ok(TickStepResponse {
        run_id: world.run_id().to_string(),
        tick_index: world.tick_index(),
        state_hash_hex: hex_str,
    })
}
