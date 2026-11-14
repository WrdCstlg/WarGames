//! Periphery / Expeditionary Heavy-Ground Lift Caps & Posture Diagnostics (`D-029` / `GW-T15`).

use crate::security_competition::{MemberTheaterRoleDto, SidePostureDiagnosticDto};
use polemos_schemas::{AggregateEquipmentClass, CoalitionSideSpec, TheaterEngagementPosture};
use sim_invariants::{AllocatedFrontForce, ValidatedForcePackage};
use std::collections::{BTreeMap, BTreeSet};

fn sum_allocs(pkg: &ValidatedForcePackage, pred: impl Fn(&AllocatedFrontForce) -> bool) -> u32 {
    pkg.allocations()
        .iter()
        .filter(|a| pred(a))
        .map(|a| a.allocated_units)
        .sum()
}

/// Applies `D-029` periphery expeditionary heavy-ground lift caps and side posture diagnostics.
pub fn apply_periphery_expeditionary_posture(
    posture: TheaterEngagementPosture,
    pkg: &ValidatedForcePackage,
    members: &[MemberTheaterRoleDto],
    sides: &[CoalitionSideSpec],
) -> (ValidatedForcePackage, Vec<SidePostureDiagnosticDto>) {
    let mut caps: BTreeMap<(String, AggregateEquipmentClass), u32> = BTreeMap::new();
    let mut diags = Vec::with_capacity(sides.len());
    let is_periph = posture == TheaterEngagementPosture::PeripheryExpeditionary;

    for side in sides {
        let fac = side.faction_id;
        let has_local = members
            .iter()
            .any(|m| m.faction_id == fac && m.is_local_homeland);
        let dist_set: BTreeSet<&str> = members
            .iter()
            .filter(|m| m.faction_id == fac && !m.is_local_homeland)
            .map(|m| m.iso3.as_str())
            .collect();
        let pre_heavy = sum_allocs(pkg, |a| {
            a.faction_id == fac
                && dist_set.contains(a.iso3.as_str())
                && a.equipment_class.is_heavy_continental_ground()
        });
        let airlift = sum_allocs(pkg, |a| {
            a.faction_id == fac
                && a.equipment_class == AggregateEquipmentClass::TankerTransportAircraft
        });
        let sealift = sum_allocs(pkg, |a| {
            a.faction_id == fac
                && a.equipment_class == AggregateEquipmentClass::AmphibiousSealiftShip
        });
        let lift_cap = (dist_set.len() as u32)
            .saturating_mul(16)
            .saturating_add(airlift.saturating_mul(8))
            .saturating_add(sealift.saturating_mul(45));

        let mut post_heavy = pre_heavy;
        if is_periph && pre_heavy > lift_cap && pre_heavy > 0 {
            let ratio = f64::from(lift_cap) / f64::from(pre_heavy);
            post_heavy = 0;
            for a in pkg.allocations().iter().filter(|a| {
                a.faction_id == fac
                    && dist_set.contains(a.iso3.as_str())
                    && a.equipment_class.is_heavy_continental_ground()
            }) {
                let capped =
                    ((f64::from(a.allocated_units) * ratio).floor() as u32).min(a.allocated_units);
                *caps.entry((a.iso3.clone(), a.equipment_class)).or_insert(0) += capped;
                post_heavy += capped;
            }
        }
        diags.push(SidePostureDiagnosticDto {
            faction_id: fac,
            side_id: side.side_id.clone(),
            has_local_homeland_member: has_local,
            pre_cap_heavy_ground_units: pre_heavy,
            post_cap_heavy_ground_units: post_heavy,
            expeditionary_lift_capacity: lift_cap,
            breakpoint_multiplier: if is_periph && !has_local { 0.72 } else { 1.0 },
            homeland_deterrence_active: !is_periph || has_local,
        });
    }
    let out_pkg = if caps.is_empty() {
        pkg.clone()
    } else {
        pkg.with_expeditionary_unit_caps(&caps)
    };
    (out_pkg, diags)
}
