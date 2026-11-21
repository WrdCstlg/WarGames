//! Ring 3 Deterministic Multi-Country Coalition Campaign & RFLEX Engine (`GW-T05b`).

use crate::{
    campaign_stepper::{
        build_both_analytical_sides, build_operational_campaign_config, execute_campaign_steps,
        init_coalition_runtime_meta, StepExecutionParams,
    },
    coalition_aar::build_coalition_aar_markdown,
    coalition_spawn::spawn_coalition_units,
    coalition_types::{
        AssumptionLedgerEntry, CoalitionRunRecord, LaunchCoalitionScenarioReq,
        RflexAdjudicationOverrideReq, ValidateCoalitionReq,
    },
    security_competition::{
        apply_periphery_expeditionary_posture, resolve_dyad_security_competition_and_posture,
    },
    wargame_engine::recompute_sensor_fow_tracks,
    weapons_catalog::register_all_conventional_weapons,
    GatewayAppState,
};
use data_ingest::{FrozenForceSnapshot, IngestError};
use polemos_schemas::{verify_sourced_value_bounds, CoalitionScenario};
use sim_analytics::run_operational_campaign_sweep;
use sim_core::DeterministicWorldEcs;
use sim_invariants::{
    is_prohibited_wmd_identifier, CoalitionInvariantError, CoalitionValidator, InvariantError,
    OrderValidator, ValidatedCoalition, ValidatedForcePackage,
};

fn hex32(d: &[u8; 32]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}
fn cerr(code: &str, msg: impl Into<String>) -> (String, String) {
    (code.to_string(), msg.into())
}
fn map_coalition_err(err: CoalitionInvariantError) -> (String, String) {
    match err {
        CoalitionInvariantError::ProhibitedWmdPlatform(m) => cerr("WMD_PROHIBITED", m),
        other => cerr("COALITION_INVALID", other.to_string()),
    }
}
fn map_ingest_err(err: IngestError) -> (String, String) {
    let m = err.to_string();
    cerr(
        if m.contains("WMD") {
            "WMD_PROHIBITED"
        } else {
            "INGEST_INVALID"
        },
        m,
    )
}

pub type ValidatedCoalitionBundle = (
    FrozenForceSnapshot,
    ValidatedCoalition,
    ValidatedForcePackage,
);

pub fn validate_coalition_with_snapshot(
    base_snap: &FrozenForceSnapshot,
    req: &ValidateCoalitionReq,
) -> Result<ValidatedCoalitionBundle, (String, String)> {
    let mut snap = base_snap.clone();
    for raw_inv in &req.tier_a_inventories_json {
        snap.apply_tier_a_inventory_json(raw_inv)
            .map_err(map_ingest_err)?;
    }
    let roster = snap.known_iso3_roster();
    let coalition =
        CoalitionValidator::validate_coalition(req.sides.clone(), req.neutrals.clone(), &roster)
            .map_err(map_coalition_err)?;
    let pkg = CoalitionValidator::validate_force_package(&coalition, &snap.inventories_vec())
        .map_err(map_coalition_err)?;
    Ok((snap, coalition, pkg))
}

pub async fn execute_coalition_campaign(
    state: &GatewayAppState,
    req: LaunchCoalitionScenarioReq,
    actor_role: &str,
) -> Result<CoalitionRunRecord, (String, String)> {
    if is_prohibited_wmd_identifier(&req.scenario_id) || is_prohibited_wmd_identifier(&req.name) {
        return Err(cerr("WMD_PROHIBITED", "Prohibited WMD identifier"));
    }
    let year = req.as_of_year.unwrap_or(2025);
    let (base_snap, rflex_snapshot) = {
        let store = state.coalition.read().await;
        let s = store
            .snapshots
            .get(&year)
            .ok_or_else(|| cerr("UNSUPPORTED_YEAR", format!("Unsupported year={year}")))?;
        (s.clone(), store.rflex.clone())
    };
    let (snap, coalition, raw_pkg) = validate_coalition_with_snapshot(
        &base_snap,
        &ValidateCoalitionReq {
            as_of_year: Some(year),
            sides: req.sides.clone(),
            neutrals: req.neutrals.clone(),
            tier_a_inventories_json: req.tier_a_inventories_json.clone(),
        },
    )?;
    let resolved_posture = resolve_dyad_security_competition_and_posture(
        &snap,
        &coalition.sides()[0].members,
        &coalition.sides()[1].members,
        &req.theater_ref,
    )?;
    let (pkg, side_diags) = apply_periphery_expeditionary_posture(
        resolved_posture.posture,
        &raw_pkg,
        &resolved_posture.members,
        coalition.sides(),
    );
    let (desc, lsg_by_iso3) = (
        resolved_posture.resolved_theater,
        resolved_posture.boulding_lsg_by_iso3,
    );
    let run_id = format!(
        "coalition-{}-{}",
        req.scenario_id,
        req.master_seed % 100_000
    );
    let mut world = DeterministicWorldEcs::new(&run_id, req.master_seed);
    register_all_conventional_weapons(&mut world);
    let unit_meta =
        spawn_coalition_units(&mut world, &desc, &pkg, coalition.neutrals(), &lsg_by_iso3);
    let active_theater_id = desc.id.clone();
    let umbrella = req.enable_extended_umbrella.unwrap_or(true);
    let (side_a_in, side_b_in) = build_both_analytical_sides(
        &snap,
        coalition.sides(),
        pkg.allocations(),
        &lsg_by_iso3,
        &rflex_snapshot,
        umbrella,
        &side_diags,
    );

    let op_cfg = build_operational_campaign_config(
        coalition.sides(),
        pkg.allocations(),
        &lsg_by_iso3,
        req.campaign_horizon_hours.unwrap_or(168.0),
        &desc.id,
    );
    let mut meta = init_coalition_runtime_meta(
        &world,
        desc,
        unit_meta,
        resolved_posture.posture,
        &side_a_in,
        &side_b_in,
    );
    let mut tracks = recompute_sensor_fow_tracks(&world, &meta);
    let ticks = req.campaign_ticks.unwrap_or(8).min(2_000);
    if ticks > 0 {
        let p = StepExecutionParams {
            dt_s: 300.0,
            steps: u32::from(ticks),
            ai_opponent: true,
            auto_adaptive: false,
            ai_factions: vec![1, 2],
        };
        execute_campaign_steps(&mut world, &mut tracks, &mut meta, &p);
    }
    let final_sha = hex32(&world.compute_state_sha256());
    let mc_runs = req.mc_runs.unwrap_or(120).clamp(16, 1_000);
    let sweep =
        run_operational_campaign_sweep(&side_a_in, &side_b_in, &op_cfg, req.master_seed, mc_runs)
            .map_err(|e| cerr("SWEEP_ERROR", e.to_string()))?;

    let scenario = CoalitionScenario {
        scenario_id: req.scenario_id,
        name: req.name,
        security_classification: "UNCLASSIFIED".to_string(),
        session_purpose: req.session_purpose,
        theater_ref: active_theater_id,
        start_date: format!("{year}-06-01"),
        as_of_year: year,
        is_backcast: req.is_backcast.unwrap_or(year < 2025),
        historical_comparison_note: req.historical_comparison_note,
        master_seed: req.master_seed,
        sides: coalition.sides().to_vec(),
        neutrals: coalition.neutrals().to_vec(),
        data_manifest: snap.manifest.clone(),
    };

    *state.world.write().await = world;
    *state.tracks.write().await = tracks;
    *state.meta.write().await = meta;

    let mut store = state.coalition.write().await;
    if !req.tier_a_inventories_json.is_empty() {
        let n_ov = req.tier_a_inventories_json.len();
        store.record_ledger_entry(
            actor_role,
            "TIER_A_OVERRIDE",
            "force_inventories",
            format!("Applied {n_ov} cited Tier A payloads"),
            "Analyst-authored ForceInventory override".to_string(),
            None,
        );
    }
    store.record_ledger_entry(
        actor_role,
        "SCENARIO_LAUNCH",
        &scenario.scenario_id,
        format!(
            "year={year}, seed={}, sha={final_sha}",
            scenario.master_seed
        ),
        format!("Executed {ticks}-tick campaign and {mc_runs}-trial sweep"),
        None,
    );
    let ledger_snap = store.assumption_ledger.clone();
    let aar = build_coalition_aar_markdown(
        &run_id,
        &scenario,
        &final_sha,
        &snap.snapshot_sha256_hex,
        &lsg_by_iso3,
        &sweep,
        &ledger_snap,
    );
    let rec = CoalitionRunRecord {
        run_id: run_id.clone(),
        scenario,
        campaign_ticks: ticks,
        mc_runs,
        enable_extended_umbrella: umbrella,
        rflex_modifiers: rflex_snapshot,
        final_state_sha256: final_sha,
        snapshot_sha256_hex: snap.snapshot_sha256_hex,
        allocated_forces: pkg.allocations().to_vec(),
        boulding_lsg_by_iso3: lsg_by_iso3,
        sweep_report: sweep,
        assumption_ledger_snapshot: ledger_snap,
        tier_a_overrides_json: req.tier_a_inventories_json,
        local_dataset_receipts: snap.local_dataset_digests.values().cloned().collect(),
        aar_markdown: aar,
        theater_posture: Some(resolved_posture.posture),
        primary_security_competition_theater_id: resolved_posture
            .primary_security_competition_theater_id,
        posture_rationale: resolved_posture.rationale,
        side_posture_diagnostics: side_diags,
    };
    store.completed_runs.insert(run_id, rec.clone());
    Ok(rec)
}

pub async fn apply_rflex_adjudication_override(
    state: &GatewayAppState,
    req: RflexAdjudicationOverrideReq,
    actor_role: &str,
) -> Result<AssumptionLedgerEntry, (String, String)> {
    if is_prohibited_wmd_identifier(&req.target_scope) {
        return Err(cerr("WMD_PROHIBITED", "Prohibited WMD scope"));
    }
    if req.rationale.trim().len() < 6 {
        return Err(cerr("RATIONALE_REQUIRED", "Rationale required"));
    }
    verify_sourced_value_bounds(&req.override_value)
        .map_err(|e| cerr("INVALID_SOURCED_VALUE", e.to_string()))?;
    if let Some(ref raw_cbml) = req.cbml_order_json {
        let validated = OrderValidator::validate_json(raw_cbml).map_err(|e| match e {
            InvariantError::ProhibitedWmdWeapon(w) => cerr("WMD_PROHIBITED", w),
            other => cerr("BAD_CBML", other.to_string()),
        })?;
        state
            .world
            .write()
            .await
            .apply_validated_order(&validated)
            .map_err(|e| cerr("ORDER_CONFLICT", e.to_string()))?;
    }
    let mut store = state.coalition.write().await;
    let v = req.override_value.value;
    match req.target_scope.as_str() {
        "SIDE_A_READINESS" => store.rflex.side_a_readiness_mult = v.clamp(0.25, 1.50),
        "SIDE_B_READINESS" => store.rflex.side_b_readiness_mult = v.clamp(0.25, 1.50),
        "SIDE_A_EXISTENTIAL_THRESHOLD" => {
            store.rflex.side_a_existential_override = Some(req.override_value.clone())
        }
        "SIDE_B_EXISTENTIAL_THRESHOLD" => {
            store.rflex.side_b_existential_override = Some(req.override_value.clone())
        }
        "CBML_ORDER" => {}
        other => return Err(cerr("UNKNOWN_RFLEX_SCOPE", format!("Unknown `{other}`"))),
    }
    Ok(store.record_ledger_entry(
        actor_role,
        "RFLEX_ADJUDICATION",
        &req.target_scope,
        format!("value={:.3} [{}]", v, req.override_value.source_id),
        req.rationale,
        Some(req.override_value),
    ))
}
