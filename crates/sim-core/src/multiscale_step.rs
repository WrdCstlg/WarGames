//! Sub-Stepped Multi-Speed Simulation Integrator & Dynamic Readiness Updater (`D-035`).
//! Clamps internal kinematic/combat sub-steps so no moving unit traverses `> 25%` of its
//! minimum active sensor/weapon engagement envelope in a single sub-step (`30s` / `300s` / `1800s`).

use crate::{
    advance_geodesic_waypoints, class_capabilities::capability_profile,
    combined_arms::has_friendly_tanker_support, domain_eligibility::clamp_maritime_coord_to_sea,
    salvo_adjudicator::adjudicate_substep_salvos, DeterministicWorldEcs, KinematicsStepParams,
    UnitEcsComponent,
};
use indexmap::IndexMap;
use polemos_schemas::AggregateEquipmentClass;
use sim_geodesy::{GeodesicSolver, Wgs84GeodesicSolver};
use sim_invariants::ValidatedOrder;

/// Planned C2 hook batch returned at tactical sub-step boundaries during multi-speed stepping.
/// Mutates `DeterministicWorldEcs` exclusively through sealed `ValidatedOrder` tokens (`D-042`).
#[derive(Debug, Clone)]
pub struct SubstepC2Batch {
    pub orders: Vec<ValidatedOrder>,
}

/// Computes `(substep_count, sub_dt_s)` ensuring no moving unit travels `> 25%` of `min_active_envelope_m`.
pub fn compute_safe_substeps(
    units: &IndexMap<u64, UnitEcsComponent>,
    safe_dt: f64,
) -> (usize, f64) {
    let mut has_f1 = false;
    let mut has_f2 = false;
    let mut min_allowed_sub_dt = f64::MAX;

    for u in units.values() {
        if u.is_disaggregated_container() || u.hull_count() == 0 {
            continue;
        }
        if u.faction_id() == 1 {
            has_f1 = true;
        } else if u.faction_id() == 2 {
            has_f2 = true;
        }
        if u.pending_waypoint_count() == 0 || u.ordered_speed_mps() <= 0.1 {
            continue;
        }
        let speed = f64::from(u.ordered_speed_mps());
        let unit_min_env_m = if let Some(eq) = u.equipment_class() {
            let cp = capability_profile(eq);
            let best_sensor = cp
                .surface_sensor_m
                .max(cp.air_sensor_m)
                .max(cp.subsurface_sensor_m);
            let own_env = if cp.max_range_m > 0.0 {
                cp.max_range_m.min(best_sensor)
            } else {
                best_sensor
            };
            if u.position().alt_m > 150.0 {
                own_env.clamp(4_000.0, 25_000.0)
            } else {
                own_env.max(4_000.0)
            }
        } else {
            18_000.0
        };
        let unit_max_dt = (0.25 * unit_min_env_m) / speed;
        min_allowed_sub_dt = min_allowed_sub_dt.min(unit_max_dt);
    }

    if !(has_f1 && has_f2) || !min_allowed_sub_dt.is_finite() || safe_dt <= min_allowed_sub_dt {
        return (1, safe_dt);
    }
    let clamped_sub_dt = min_allowed_sub_dt.max(7.5);
    let k = ((safe_dt / clamped_sub_dt).ceil() as usize).clamp(1, 240);
    (k, safe_dt / (k as f64))
}

/// Recommends `1800s` (standoff transit), `300s` (air/SEAD/fires), or `30s` (close combat) for `Auto-Adaptive`.
pub fn recommend_adaptive_dt_s(
    units: &IndexMap<u64, UnitEcsComponent>,
    has_pending_salvos: bool,
) -> f64 {
    let solver = Wgs84GeodesicSolver;
    let mut min_close_surface_m = f64::MAX;
    let mut min_any_opp_m = f64::MAX;
    for u1 in units.values() {
        if u1.is_disaggregated_container() || u1.hull_count() == 0 || u1.faction_id() != 1 {
            continue;
        }
        for u2 in units.values() {
            if u2.is_disaggregated_container() || u2.hull_count() == 0 || u2.faction_id() != 2 {
                continue;
            }
            let d = solver.inverse_geodesic_distance_m(u1.position(), u2.position());
            min_any_opp_m = min_any_opp_m.min(d);
            if u1.position().alt_m <= 500.0 && u2.position().alt_m <= 500.0 {
                min_close_surface_m = min_close_surface_m.min(d);
            }
        }
    }
    if min_close_surface_m <= 42_000.0 {
        30.0
    } else if has_pending_salvos || min_any_opp_m <= 280_000.0 {
        300.0
    } else {
        1_800.0
    }
}

/// Smoothly updates `readiness_pct` for `D-027` classed formations (`[0.85, 0.99]` at full strength).
pub fn recompute_unit_readiness(unit: &mut UnitEcsComponent) {
    if unit.equipment_class().is_none() || unit.initial_hulls == 0 {
        return;
    }
    if unit.hull_count == 0 {
        unit.readiness_pct = 0.0;
        return;
    }
    let hull_ratio = (unit.hull_count as f32 / unit.initial_hulls.max(1) as f32).clamp(0.0, 1.0);
    let mun_ratio = if unit.initial_munitions == 0 {
        1.0
    } else {
        (unit.munition_rounds as f32 / unit.initial_munitions as f32).clamp(0.0, 1.0)
    };
    let fuel_mult = if unit.fuel_kg_exact > 1.0 { 1.0 } else { 0.68 };
    let raw = unit.baseline_readiness_pct
        * (0.55 + 0.45 * hull_ratio)
        * (0.74 + 0.26 * mun_ratio)
        * fuel_mult
        * (1.0 - 0.32 * unit.suppression_pct);
    unit.readiness_pct = raw.clamp(0.12, 0.99);
}

/// Executes one outer simulation tick of `dt_seconds` split into envelope-safe sub-steps.
pub(crate) fn execute_world_step_with_hook<F>(
    world: &mut DeterministicWorldEcs,
    dt_seconds: f64,
    mut c2_hook: F,
) -> [u8; 32]
where
    F: FnMut(&DeterministicWorldEcs, usize, f64) -> Vec<SubstepC2Batch>,
{
    world.tick_index = world.tick_index.saturating_add(1);
    let safe_dt = if dt_seconds.is_finite() && dt_seconds > 0.0 {
        dt_seconds
    } else {
        1.0
    };
    let step_start_s = world.sim_elapsed_seconds;
    world.sim_elapsed_seconds += safe_dt;
    for b in c2_hook(world, 0, safe_dt.min(60.0)) {
        for vo in &b.orders {
            let _ = world.apply_validated_order(vo);
        }
    }
    let (k, sub_dt) = compute_safe_substeps(&world.units, safe_dt);
    let solver = Wgs84GeodesicSolver;
    let mut c2_accum_s = 0.0_f64;

    for sub_idx in 0..k {
        let sub_start_s = step_start_s + (sub_idx as f64) * sub_dt;
        let sub_end_s = sub_start_s + sub_dt;
        if sub_idx > 0 && c2_accum_s >= 60.0 {
            c2_accum_s = 0.0;
            for b in c2_hook(world, sub_idx, sub_dt) {
                for vo in &b.orders {
                    let _ = world.apply_validated_order(vo);
                }
            }
        }
        c2_accum_s += sub_dt;

        let unit_ids: Vec<u64> = world.units.keys().copied().collect();
        for uid in unit_ids {
            let tanker_ok = world
                .units
                .get(&uid)
                .and_then(|u| {
                    matches!(
                        u.equipment_class,
                        Some(
                            AggregateEquipmentClass::MultiroleFighter
                                | AggregateEquipmentClass::StrikeBomberConventional
                                | AggregateEquipmentClass::AewAndIsrAircraft
                        )
                    )
                    .then(|| has_friendly_tanker_support(&world.units, u.faction_id, u.position))
                })
                .unwrap_or(false);

            let Some(unit) = world.units.get_mut(&uid) else {
                continue;
            };
            if unit.is_disaggregated_container {
                continue;
            }
            let eff_burn = if tanker_ok {
                unit.fuel_burn_kg_per_km_per_hull * 0.55
            } else {
                unit.fuel_burn_kg_per_km_per_hull
            };
            let step = advance_geodesic_waypoints(
                &solver,
                KinematicsStepParams {
                    current_pos: unit.position,
                    ordered_speed_mps: unit.ordered_speed_mps,
                    dt_seconds: sub_dt,
                    hull_count: unit.hull_count,
                    available_fuel_kg: unit.fuel_kg(),
                    fuel_burn_kg_per_km_per_hull: eff_burn,
                },
                &mut unit.waypoints,
            );
            let mut next_pos = step.new_position;
            if matches!(
                unit.equipment_class,
                Some(
                    AggregateEquipmentClass::AircraftCarrier
                        | AggregateEquipmentClass::CruiserDestroyer
                        | AggregateEquipmentClass::FrigateCorvette
                        | AggregateEquipmentClass::AmphibiousSealiftShip
                        | AggregateEquipmentClass::AttackSubmarineDiesel
                        | AggregateEquipmentClass::AttackSubmarineNuclearPowered
                )
            ) {
                next_pos = clamp_maritime_coord_to_sea(next_pos, unit.faction_id, uid as usize % 7);
            }
            unit.position = next_pos;
            unit.velocity_ecef = step.velocity_ecef;
            let exact_burn = f64::from(step.fuel_burned_kg).min(unit.fuel_kg_exact);
            unit.fuel_kg_exact -= exact_burn;
            world.total_fuel_burned_kg += exact_burn;
            unit.weapon_cooldown_remaining_s =
                (unit.weapon_cooldown_remaining_s - (sub_dt as f32)).max(0.0);
            let recovery = (0.02 * (sub_dt as f32)).clamp(0.0, 1.0);
            unit.suppression_pct = (unit.suppression_pct - recovery).clamp(0.0, 1.0);
            let (resup_fuel, resup_ammo) =
                crate::sustainment::apply_operational_sustainment_substep(
                    unit,
                    sub_start_s,
                    sub_end_s,
                );
            world.total_fuel_resupplied_kg += resup_fuel;
            world.total_munitions_resupplied =
                world.total_munitions_resupplied.saturating_add(resup_ammo);
        }

        adjudicate_substep_salvos(world, &solver, sub_idx, k);
        for unit in world.units.values_mut() {
            recompute_unit_readiness(unit);
        }
    }

    world.compute_state_sha256()
}
