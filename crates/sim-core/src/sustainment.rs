//! Operational Sustainment, Air Sortie Turnaround & Range-Dependent `Pk` Roll-Off (`RS-T04`).
//! Pure deterministic Ring 1B logic (`wasm32-unknown-unknown` clean; zero I/O, zero `HashMap`).

use crate::{class_capabilities::capability_profile, UnitEcsComponent};
use polemos_schemas::AggregateEquipmentClass;

/// Computes the deterministic `Pk` roll-off multiplier for ranges beyond `effective_range_m` (`OBS-16-10`).
/// Returns `1.0` at or inside `effective_range_m`, rolling off linearly to `0.55` at `max_range_m`.
pub fn compute_range_pk_multiplier(dist_m: f64, effective_range_m: f64, max_range_m: f64) -> f32 {
    if !dist_m.is_finite()
        || effective_range_m <= 0.0
        || max_range_m <= effective_range_m
        || dist_m <= effective_range_m
    {
        return 1.0;
    }
    let span = (max_range_m - effective_range_m).max(1.0);
    let frac = ((dist_m - effective_range_m) / span).clamp(0.0, 1.0);
    (1.0 - 0.45 * frac) as f32
}

/// Computes the doctrinal salvo size from `capability_profile(eq).salvo_per_hull` (`OBS-16-10`).
pub fn compute_class_salvo_count(
    eq: Option<AggregateEquipmentClass>,
    hull_count: u32,
    max_cap: u32,
) -> u32 {
    let per_hull = eq
        .map(|c| capability_profile(c).salvo_per_hull)
        .unwrap_or(2)
        .max(1);
    hull_count
        .max(1)
        .saturating_mul(per_hull)
        .clamp(1, max_cap.max(1))
}

/// Evaluates effective sortie turnaround cooldown (`s`) for air formations under sustained tempo.
pub fn effective_air_turnaround_s(
    eq: AggregateEquipmentClass,
    sim_elapsed_seconds: f64,
    readiness_pct: f32,
) -> f32 {
    let base = capability_profile(eq).reload_cooldown_s;
    let is_air = matches!(
        eq,
        AggregateEquipmentClass::MultiroleFighter
            | AggregateEquipmentClass::StrikeBomberConventional
            | AggregateEquipmentClass::AttackHelicopter
            | AggregateEquipmentClass::ArmedUcavDroneWing
    );
    if !is_air {
        return base;
    }
    let op_hours = (sim_elapsed_seconds / 3_600.0).max(0.0);
    let fatigue_mult = if op_hours <= 6.0 {
        1.0
    } else {
        (1.0 + 0.04 * (op_hours - 6.0).min(18.0)) as f32
    };
    let rdy_mult = if readiness_pct < 0.60 { 1.25 } else { 1.0 };
    (base * fatigue_mult * rdy_mult).clamp(base, base * 2.5)
}

/// Applies bounded baseline theater sustainment pulses and sortie fatigue on a sub-step for classed units.
/// Returns `(fuel_resupplied_kg, munitions_resupplied_rounds)` for world-level conservation ledgers.
pub(crate) fn apply_operational_sustainment_substep(
    unit: &mut UnitEcsComponent,
    sub_dt_s: f64,
    sim_elapsed_seconds: f64,
) -> (f64, u64) {
    let Some(eq) = unit.equipment_class else {
        return (0.0, 0);
    };
    if unit.is_disaggregated_container || unit.hull_count == 0 || sim_elapsed_seconds < 3_600.0 {
        return (0.0, 0);
    }

    let cp = capability_profile(eq);
    let resting = unit.ordered_speed_mps <= 2.5 && unit.suppression_pct < 0.15;
    let mut fuel_added = 0.0_f64;
    let mut ammo_added = 0_u64;

    if resting {
        let max_fuel = f64::from(cp.fuel_per_hull_kg) * f64::from(unit.hull_count);
        if unit.fuel_kg_exact < max_fuel * 0.85 {
            let pulse_fuel = max_fuel * 0.04 * (sub_dt_s / 3_600.0);
            let target = (unit.fuel_kg_exact + pulse_fuel).min(max_fuel);
            fuel_added = (target - unit.fuel_kg_exact).max(0.0);
            unit.fuel_kg_exact = target;
        }
        let max_ammo = cp.rounds_per_hull.saturating_mul(unit.hull_count);
        if unit.munition_rounds < (max_ammo.saturating_mul(3) / 4) && sub_dt_s >= 30.0 {
            let rate = ((f64::from(max_ammo) * 0.05) * (sub_dt_s / 3_600.0)).ceil() as u32;
            let added = rate.min(max_ammo.saturating_sub(unit.munition_rounds));
            unit.munition_rounds = unit.munition_rounds.saturating_add(added);
            ammo_added = u64::from(added);
        }
    }

    (fuel_added, ammo_added)
}
