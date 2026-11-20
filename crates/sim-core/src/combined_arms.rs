//! Combined-Arms, ISR Sensor-to-Shooter, AEW/Tanker Support & EW Suppression Modifiers (`D-035`).
//! Implements Stephen Biddle's "Modern System" force-employment synergy in pure deterministic Rust.

use crate::{SalvoWeaponProfile, UnitEcsComponent};
use indexmap::IndexMap;
use polemos_schemas::AggregateEquipmentClass;
use sim_geodesy::{GeodesicSolver, Wgs84Coord, Wgs84GeodesicSolver};

/// Returns `true` if `faction_id` has an active `AewAndIsrAircraft` orbit within `380 km` of `pos`.
pub fn has_friendly_aew_support(
    units: &IndexMap<u64, UnitEcsComponent>,
    faction_id: u16,
    pos: Wgs84Coord,
) -> bool {
    let solver = Wgs84GeodesicSolver;
    units.values().any(|u| {
        !u.is_disaggregated_container()
            && u.hull_count() > 0
            && u.faction_id() == faction_id
            && u.equipment_class() == Some(AggregateEquipmentClass::AewAndIsrAircraft)
            && solver.inverse_geodesic_distance_m(u.position(), pos) <= 380_000.0
    })
}

/// Returns `true` if `faction_id` has an active `TankerTransportAircraft` orbit within `400 km` of `pos`.
pub fn has_friendly_tanker_support(
    units: &IndexMap<u64, UnitEcsComponent>,
    faction_id: u16,
    pos: Wgs84Coord,
) -> bool {
    let solver = Wgs84GeodesicSolver;
    units.values().any(|u| {
        !u.is_disaggregated_container()
            && u.hull_count() > 0
            && u.faction_id() == faction_id
            && u.equipment_class() == Some(AggregateEquipmentClass::TankerTransportAircraft)
            && solver.inverse_geodesic_distance_m(u.position(), pos) <= 400_000.0
    })
}

/// Returns `true` if `target_pos` is tracked by friendly `ArmedUcavDroneWing` (`175 km`) or `AewAndIsrAircraft` (`420 km`).
pub fn is_target_tracked_by_friendly_isr(
    units: &IndexMap<u64, UnitEcsComponent>,
    shooter_faction: u16,
    target_pos: Wgs84Coord,
) -> bool {
    let solver = Wgs84GeodesicSolver;
    units.values().any(|u| {
        if u.is_disaggregated_container()
            || u.hull_count() == 0
            || u.faction_id() != shooter_faction
        {
            return false;
        }
        match u.equipment_class() {
            Some(AggregateEquipmentClass::ArmedUcavDroneWing) => {
                solver.inverse_geodesic_distance_m(u.position(), target_pos) <= 175_000.0
            }
            Some(AggregateEquipmentClass::AewAndIsrAircraft) => {
                solver.inverse_geodesic_distance_m(u.position(), target_pos) <= 420_000.0
            }
            _ => false,
        }
    })
}

/// Returns `true` if an opposing `ConventionalTheaterMissileEw` unit is jamming within `320 km` of `sam_pos`.
pub fn is_sam_degraded_by_enemy_ew(
    units: &IndexMap<u64, UnitEcsComponent>,
    sam_faction: u16,
    sam_pos: Wgs84Coord,
) -> bool {
    let solver = Wgs84GeodesicSolver;
    units.values().any(|u| {
        !u.is_disaggregated_container()
            && u.hull_count() > 0
            && u.faction_id() != sam_faction
            && u.faction_id() != 3
            && u.equipment_class() == Some(AggregateEquipmentClass::ConventionalTheaterMissileEw)
            && solver.inverse_geodesic_distance_m(u.position(), sam_pos) <= 320_000.0
    })
}

/// Counts combined-arms screening components (`infantry_screen`, `shorad_umbrella`, `fires_isr_support`) around armor.
pub fn armor_combined_arms_screen(
    units: &IndexMap<u64, UnitEcsComponent>,
    armor_id: u64,
    faction_id: u16,
    armor_pos: Wgs84Coord,
) -> (bool, bool, bool) {
    let solver = Wgs84GeodesicSolver;
    let mut inf_screen = false;
    let mut ad_umbrella = false;
    let mut fires_isr = false;
    for (&uid, u) in units {
        if uid == armor_id
            || u.is_disaggregated_container()
            || u.hull_count() == 0
            || u.faction_id() != faction_id
        {
            continue;
        }
        let d = solver.inverse_geodesic_distance_m(u.position(), armor_pos);
        match u.equipment_class() {
            Some(
                AggregateEquipmentClass::InfantryFightingVehicleApc
                | AggregateEquipmentClass::MotorizedLightInfantry,
            ) if d <= 32_000.0 => inf_screen = true,
            Some(
                AggregateEquipmentClass::ShortMediumRangeSam
                | AggregateEquipmentClass::LongRangeSam,
            ) if d <= 68_000.0 => ad_umbrella = true,
            Some(AggregateEquipmentClass::SelfPropelledArtillery) if d <= 45_000.0 => {
                fires_isr = true
            }
            Some(AggregateEquipmentClass::MultipleLaunchRocketSystem) if d <= 85_000.0 => {
                fires_isr = true
            }
            Some(AggregateEquipmentClass::ArmedUcavDroneWing) if d <= 120_000.0 => fires_isr = true,
            _ => {}
        }
    }
    (inf_screen, ad_umbrella, fires_isr)
}

/// Applies AEW/Tanker, ISR sensor-to-shooter, EW SAM suppression, Shoot-and-Scoot, Entrenchment,
/// and Stephen Biddle "Modern System" combined-arms modifiers to a queued salvo weapon profile.
pub fn evaluate_combined_arms_salvo_modifiers(
    units: &IndexMap<u64, UnitEcsComponent>,
    shooter_id: u64,
    target_id: u64,
    base_weapon: &SalvoWeaponProfile,
) -> SalvoWeaponProfile {
    let mut w = base_weapon.clone();
    let Some(shooter) = units.get(&shooter_id) else {
        return w;
    };
    let Some(target) = units.get(&target_id) else {
        return w;
    };
    if shooter.equipment_class().is_none() && target.equipment_class().is_none() {
        return w;
    }

    let sh_eq = shooter.equipment_class();
    let tg_eq = target.equipment_class();
    let sh_fac = shooter.faction_id();
    let tg_fac = target.faction_id();

    if matches!(
        sh_eq,
        Some(
            AggregateEquipmentClass::MultiroleFighter
                | AggregateEquipmentClass::StrikeBomberConventional
        )
    ) && has_friendly_tanker_support(units, sh_fac, shooter.position())
    {
        w.max_range_m *= 1.25;
    }

    if matches!(
        sh_eq,
        Some(
            AggregateEquipmentClass::MultiroleFighter
                | AggregateEquipmentClass::ShortMediumRangeSam
                | AggregateEquipmentClass::LongRangeSam
        )
    ) && has_friendly_aew_support(units, sh_fac, shooter.position())
    {
        w.base_pk = (w.base_pk * 1.12).clamp(0.05, 0.96);
    }

    let isr_cued = is_target_tracked_by_friendly_isr(units, sh_fac, target.position());
    if isr_cued {
        w.base_pk = (w.base_pk * 1.20).clamp(0.05, 0.96);
    }

    if matches!(
        sh_eq,
        Some(AggregateEquipmentClass::ShortMediumRangeSam | AggregateEquipmentClass::LongRangeSam)
    ) && is_sam_degraded_by_enemy_ew(units, sh_fac, shooter.position())
    {
        w.base_pk = (w.base_pk * 0.62).clamp(0.04, 0.95);
    }
    if matches!(
        tg_eq,
        Some(AggregateEquipmentClass::ShortMediumRangeSam | AggregateEquipmentClass::LongRangeSam)
    ) && is_sam_degraded_by_enemy_ew(units, tg_fac, target.position())
    {
        w.defender_intercept_pk = (w.defender_intercept_pk * 0.50).clamp(0.0, 0.90);
    }

    if sh_eq == Some(AggregateEquipmentClass::MainBattleTank) {
        let (inf_sc, ad_sc, fires_isr) =
            armor_combined_arms_screen(units, shooter_id, sh_fac, shooter.position());
        if (inf_sc && ad_sc) || fires_isr || isr_cued || target.suppression_pct() >= 0.15 {
            w.base_pk = (w.base_pk * 1.16).clamp(0.05, 0.96);
        } else if !inf_sc && !ad_sc {
            w.base_pk = (w.base_pk * 0.78).clamp(0.05, 0.95);
        }
    }

    if tg_eq == Some(AggregateEquipmentClass::MainBattleTank) {
        let (inf_sc, ad_sc, fires_isr) =
            armor_combined_arms_screen(units, target_id, tg_fac, target.position());
        if inf_sc && ad_sc && fires_isr {
            w.base_pk = (w.base_pk * 0.56).clamp(0.04, 0.95);
            w.defender_intercept_pk = (w.defender_intercept_pk + 0.16).clamp(0.0, 0.85);
        } else if inf_sc && ad_sc {
            w.base_pk = (w.base_pk * 0.62).clamp(0.04, 0.95);
            w.defender_intercept_pk = (w.defender_intercept_pk + 0.14).clamp(0.0, 0.85);
        } else if (inf_sc || ad_sc) && fires_isr {
            w.base_pk = (w.base_pk * 0.76).clamp(0.04, 0.95);
        } else if inf_sc || ad_sc || fires_isr {
            w.base_pk = (w.base_pk * 0.84).clamp(0.04, 0.95);
        } else {
            w.base_pk = (w.base_pk * 1.48).clamp(0.05, 0.97);
            w.defender_intercept_pk = 0.0;
        }
    }

    if tg_eq == Some(AggregateEquipmentClass::MotorizedLightInfantry)
        && target.ordered_speed_mps() <= 2.5
    {
        w.base_pk = (w.base_pk * 0.56).clamp(0.04, 0.95);
    }
    if sh_eq == Some(AggregateEquipmentClass::MotorizedLightInfantry)
        && shooter.ordered_speed_mps() <= 2.5
        && matches!(
            tg_eq,
            Some(
                AggregateEquipmentClass::MainBattleTank
                    | AggregateEquipmentClass::InfantryFightingVehicleApc
            )
        )
    {
        w.base_pk = (w.base_pk * 1.32).clamp(0.05, 0.96);
    }

    if matches!(
        tg_eq,
        Some(
            AggregateEquipmentClass::SelfPropelledArtillery
                | AggregateEquipmentClass::MultipleLaunchRocketSystem
        )
    ) && target.ordered_speed_mps() >= 3.0
    {
        w.base_pk = (w.base_pk * 0.58).clamp(0.04, 0.95);
    }

    w
}
