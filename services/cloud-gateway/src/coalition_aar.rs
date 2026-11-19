//! Analytical Input Aggregation & Seminar After-Action Report Generator (`GW-T05b` / `UC-2`..`UC-4`).

use crate::coalition_types::{AssumptionLedgerEntry, RflexModifierState};
use data_ingest::FrozenForceSnapshot;
use polemos_schemas::{
    AggregateEquipmentClass, CoalitionScenario, CoalitionSideSpec, DeterrencePostureKind,
};
use sim_analytics::{CoalitionAnalyticalSweepReport, SideAnalyticalInputs, TriBand};
use sim_invariants::AllocatedFrontForce;
use std::collections::BTreeMap;
use std::fmt::Write as _;

pub fn class_combat_weight(eq: AggregateEquipmentClass) -> f64 {
    match eq {
        AggregateEquipmentClass::AircraftCarrier => 45.0,
        AggregateEquipmentClass::AttackSubmarineNuclearPowered => 16.0,
        AggregateEquipmentClass::CruiserDestroyer => 14.0,
        AggregateEquipmentClass::AmphibiousSealiftShip => 11.0,
        AggregateEquipmentClass::AttackSubmarineDiesel => 10.0,
        AggregateEquipmentClass::StrikeBomberConventional => 9.0,
        AggregateEquipmentClass::ConventionalTheaterMissileEw => 8.5,
        AggregateEquipmentClass::FrigateCorvette => 8.0,
        AggregateEquipmentClass::LongRangeSam => 7.5,
        AggregateEquipmentClass::AewAndIsrAircraft => 6.0,
        AggregateEquipmentClass::MultiroleFighter => 4.5,
        AggregateEquipmentClass::MultipleLaunchRocketSystem => 3.2,
        AggregateEquipmentClass::MotorizedLightInfantry => 2.6,
        AggregateEquipmentClass::AttackHelicopter => 2.2,
        AggregateEquipmentClass::ShortMediumRangeSam => 2.0,
        AggregateEquipmentClass::ArmedUcavDroneWing => 1.8,
        AggregateEquipmentClass::MainBattleTank => 1.6,
        AggregateEquipmentClass::TankerTransportAircraft => 1.5,
        AggregateEquipmentClass::SelfPropelledArtillery => 1.4,
        AggregateEquipmentClass::InfantryFightingVehicleApc => 1.0,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SideAnalyticalBuildCtx<'a> {
    pub snap: &'a FrozenForceSnapshot,
    pub allocs: &'a [AllocatedFrontForce],
    pub lsg_by_iso3: &'a BTreeMap<String, f64>,
    pub rflex: &'a RflexModifierState,
    pub enable_extended_umbrella: bool,
    pub opposing_members: &'a [String],
}

pub fn build_side_analytical_inputs(
    side: &CoalitionSideSpec,
    is_side_a: bool,
    ctx: &SideAnalyticalBuildCtx<'_>,
    breakpoint_mult: f64,
    homeland_deterrence_active: bool,
) -> SideAnalyticalInputs {
    let (snap, allocs, lsg_by_iso3, rflex) = (ctx.snap, ctx.allocs, ctx.lsg_by_iso3, ctx.rflex);
    let enable_extended_umbrella = ctx.enable_extended_umbrella;
    let mut p_low = 0.0_f64;
    let mut p_mode = 0.0_f64;
    let mut p_high = 0.0_f64;
    let mut r_low_sum = 0.0_f64;
    let mut r_mode_sum = 0.0_f64;
    let mut r_high_sum = 0.0_f64;
    let mut weight_sum = 0.0_f64;

    for al in allocs.iter().filter(|a| a.faction_id == side.faction_id) {
        if al.allocated_units == 0 {
            continue;
        }
        let w = class_combat_weight(al.equipment_class);
        let lsg = lsg_by_iso3.get(&al.iso3).copied().unwrap_or(0.85);
        let base_u = f64::from(al.allocated_units) * w * lsg;
        let (inv_lo_ratio, inv_hi_ratio, rd_lo, rd_md, rd_hi) = snap
            .inventories
            .get(&al.iso3)
            .and_then(|inv| {
                inv.entries
                    .iter()
                    .find(|e| e.equipment_class == al.equipment_class)
            })
            .map_or((0.85, 1.15, 0.60, 0.75, 0.88), |e| {
                let v = e.inventory_count.value.max(1.0);
                (
                    (e.inventory_count.low / v).clamp(0.4, 1.0),
                    (e.inventory_count.high / v).clamp(1.0, 1.8),
                    e.readiness_rate.low,
                    e.readiness_rate.value,
                    e.readiness_rate.high,
                )
            });
        p_low += base_u * inv_lo_ratio;
        p_mode += base_u;
        p_high += base_u * inv_hi_ratio;
        r_low_sum += rd_lo * base_u;
        r_mode_sum += rd_md * base_u;
        r_high_sum += rd_hi * base_u;
        weight_sum += base_u;
    }

    if p_mode < 1.0 {
        p_low = 8.0;
        p_mode = 10.0;
        p_high = 12.0;
    }
    let r_mult = if is_side_a {
        rflex.side_a_readiness_mult
    } else {
        rflex.side_b_readiness_mult
    };
    let (r_lo, r_md, r_hi) = if weight_sum > 0.0 {
        (
            ((r_low_sum / weight_sum) * r_mult).clamp(0.15, 1.0),
            ((r_mode_sum / weight_sum) * r_mult).clamp(0.15, 1.0),
            ((r_high_sum / weight_sum) * r_mult).clamp(0.15, 1.0),
        )
    } else {
        (
            (0.62 * r_mult).clamp(0.15, 1.0),
            (0.74 * r_mult).clamp(0.15, 1.0),
            (0.86 * r_mult).clamp(0.15, 1.0),
        )
    };

    let mut posture = DeterrencePostureKind::ConventionalOnly;
    let mut best_thr: Option<(f64, f64, f64)> = None;
    for iso in &side.members {
        if let Some(cp) = snap.countries.get(iso) {
            let dp = &cp.deterrence_posture;
            match dp.posture {
                DeterrencePostureKind::IndependentDeterrent => {
                    posture = DeterrencePostureKind::IndependentDeterrent;
                    let t = &dp.existential_threat_threshold;
                    if best_thr.is_none_or(|b| t.value < b.1) {
                        best_thr = Some((t.low, t.value, t.high));
                    }
                }
                DeterrencePostureKind::ExtendedUmbrella => {
                    let opp_guarantor = dp.umbrella_guarantor_iso3.as_deref().is_some_and(|g| {
                        ctx.opposing_members
                            .iter()
                            .any(|m| m.eq_ignore_ascii_case(g))
                    });
                    if !opp_guarantor {
                        if posture == DeterrencePostureKind::ConventionalOnly {
                            posture = DeterrencePostureKind::ExtendedUmbrella;
                        }
                        if enable_extended_umbrella {
                            let t = &dp.existential_threat_threshold;
                            if best_thr.is_none_or(|b| t.value < b.1) {
                                best_thr = Some((t.low, t.value, t.high));
                            }
                        }
                    }
                }
                DeterrencePostureKind::ConventionalOnly => {}
            }
        }
    }

    let rflex_thr = if is_side_a {
        rflex.side_a_existential_override.as_ref()
    } else {
        rflex.side_b_existential_override.as_ref()
    };
    if !homeland_deterrence_active && rflex_thr.is_none() {
        posture = DeterrencePostureKind::ConventionalOnly;
    }
    let (ex_lo, ex_md, ex_hi) = if let Some(ov) = rflex_thr {
        (ov.low, ov.value, ov.high)
    } else {
        best_thr.unwrap_or((0.35, 0.45, 0.55))
    };
    let bm = breakpoint_mult.clamp(0.40, 1.25);
    let tri = |low, mode, high| TriBand { low, mode, high };

    SideAnalyticalInputs {
        side_id: side.side_id.clone(),
        committed_combat_power: tri(p_low, p_mode, p_high),
        readiness: tri(r_lo, r_md, r_hi),
        salvo_pk: tri(0.56, 0.70, 0.82),
        interoperability: tri(
            side.interoperability_factor.low,
            side.interoperability_factor.value,
            side.interoperability_factor.high,
        ),
        will_to_fight_breakpoint: tri(
            (side.will_to_fight_breakpoint.low * bm).clamp(0.08, 0.95),
            (side.will_to_fight_breakpoint.value * bm).clamp(0.08, 0.95),
            (side.will_to_fight_breakpoint.high * bm).clamp(0.08, 0.95),
        ),
        existential_threat_threshold: tri(ex_lo, ex_md, ex_hi),
        deterrence_posture: posture,
        enable_extended_umbrella,
    }
}

pub fn build_coalition_aar_markdown(
    run_id: &str,
    scen: &CoalitionScenario,
    final_sha: &str,
    snap_sha: &str,
    lsg_by_iso3: &BTreeMap<String, f64>,
    sweep: &CoalitionAnalyticalSweepReport,
    ledger: &[AssumptionLedgerEntry],
) -> String {
    let mut md = String::with_capacity(2048);
    let _ = writeln!(md, "# Seminar After-Action Report: {}", scen.name);
    let _ = writeln!(
        md,
        "- **Run ID:** `{run_id}` | **Theater:** `{}`",
        scen.theater_ref
    );
    let _ = writeln!(
        md,
        "- **Purpose (Bartels RGSD-437):** `{:?}` | **As-Of Year:** `{}` (backcast: `{}`)",
        scen.session_purpose, scen.as_of_year, scen.is_backcast
    );
    let _ = writeln!(
        md,
        "- **Master Seed:** `{}` | **Final ECS SHA-256:** `{final_sha}` | **Snapshot SHA-256:** `{snap_sha}`",
        scen.master_seed
    );
    let _ = writeln!(md, "\n> {}", sweep.exploratory_notice);
    let _ = writeln!(
        md,
        "\n## 1. Coalition Composition & Boulding LSG Distance Decay"
    );
    for s in &scen.sides {
        let members_lsg: Vec<String> = s
            .members
            .iter()
            .map(|m| {
                format!(
                    "{m} (LSG={:.2})",
                    lsg_by_iso3.get(m).copied().unwrap_or(1.0)
                )
            })
            .collect();
        let _ = writeln!(
            md,
            "- **{} (`{}`):** {}",
            s.name,
            s.side_id,
            members_lsg.join(", ")
        );
    }
    let _ = writeln!(
        md,
        "\n## 2. Conventional Victory Odds, Loss Quantiles & Deterrence (`D-019` / `D-034`)"
    );
    for (reg, prob) in &sweep.conventional_outcome_probabilities {
        let _ = writeln!(md, "- Conventional `{reg}`: **{:.1}%**", prob * 100.0);
    }
    let _ = writeln!(
        md,
        "- **Expected Loss Quantiles (P10 / P50 / P90):** Side A `{:.1}% / {:.1}% / {:.1}%` | Side B `{:.1}% / {:.1}% / {:.1}%`",
        sweep.side_a_loss_ratio_p10_p50_p90[0] * 100.0, sweep.side_a_loss_ratio_p10_p50_p90[1] * 100.0, sweep.side_a_loss_ratio_p10_p50_p90[2] * 100.0,
        sweep.side_b_loss_ratio_p10_p50_p90[0] * 100.0, sweep.side_b_loss_ratio_p10_p50_p90[1] * 100.0, sweep.side_b_loss_ratio_p10_p50_p90[2] * 100.0
    );
    for (reg, prob) in &sweep.regime_probabilities {
        let _ = writeln!(md, "- War-termination `{reg}`: **{:.1}%**", prob * 100.0);
    }
    let ds = &sweep.deterrence_summary;
    let _ = writeln!(
        md,
        "- **Existential Deterrence Standoff Probability:** `{:.1}%` | **Mean Escalation Shadow Index:** `{:.3}` (`P90={:.3}`)",
        ds.existential_standoff_probability * 100.0,
        ds.mean_escalation_shadow_index,
        ds.p90_escalation_shadow_index
    );
    let _ = writeln!(md, "- {}", ds.deterrence_mechanism_note);
    let _ = writeln!(
        md,
        "\n## 3. Logged Assumption & Adjudication Ledger ({} entries)",
        ledger.len()
    );
    for e in ledger {
        let _ = writeln!(
            md,
            "- `{}` [{}] `{}` ({}) -- {}",
            e.entry_id, e.actor_role, e.parameter_path, e.summary, e.rationale
        );
    }
    md
}
