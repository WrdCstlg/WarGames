//! Role-Accurate Standoff Artillery Shoot-and-Scoot & Mobile IADS Tactics (`D-027` / `D-035`).

use crate::doctrine::{
    CampaignPhaseKind, ObservedEnemyContact, OperationalDoctrineKind, OwnFormationSnapshot,
};
use crate::role_tactics_maritime::{plan_ground_maneuver, plan_maritime_unit};
use crate::tactical_helpers::{
    emit_move, emit_salvo, offset_along_lane, pick_domain_eligible_target, PlannedUnitAction,
    TacticalGeometry,
};
use crate::HtnDoctrinePlanner;
use polemos_schemas::AggregateEquipmentClass;
use sim_core::{
    capability_profile, compute_class_salvo_count, normalize_azimuth_deg, GeodesicSolver,
    Wgs84GeodesicSolver,
};

#[allow(clippy::too_many_arguments)]
pub(crate) fn plan_surface_or_maritime_unit(
    planner: &HtnDoctrinePlanner,
    u: &OwnFormationSnapshot,
    contacts: &[ObservedEnemyContact],
    doctrine: OperationalDoctrineKind,
    phase: CampaignPhaseKind,
    geom: &TacticalGeometry,
    lane_m: f64,
    issued_tick: u64,
) -> PlannedUnitAction {
    use AggregateEquipmentClass as E;
    match u.equipment_class {
        Some(E::SelfPropelledArtillery | E::MultipleLaunchRocketSystem) => {
            plan_standoff_artillery(planner, u, contacts, geom, lane_m, issued_tick)
        }
        Some(E::ShortMediumRangeSam | E::LongRangeSam | E::ConventionalTheaterMissileEw) => {
            plan_iads_or_ew(planner, u, contacts, doctrine, geom, lane_m, issued_tick)
        }
        Some(
            E::AircraftCarrier
            | E::CruiserDestroyer
            | E::FrigateCorvette
            | E::AmphibiousSealiftShip
            | E::AttackSubmarineDiesel
            | E::AttackSubmarineNuclearPowered,
        ) => plan_maritime_unit(planner, u, contacts, phase, geom, lane_m, issued_tick),
        _ => plan_ground_maneuver(
            planner,
            u,
            contacts,
            doctrine,
            phase,
            geom,
            lane_m,
            issued_tick,
        ),
    }
}

fn plan_standoff_artillery(
    planner: &HtnDoctrinePlanner,
    u: &OwnFormationSnapshot,
    contacts: &[ObservedEnemyContact],
    geom: &TacticalGeometry,
    lane_m: f64,
    issued_tick: u64,
) -> PlannedUnitAction {
    let eq = u
        .equipment_class
        .unwrap_or(AggregateEquipmentClass::SelfPropelledArtillery);
    let cp = capability_profile(eq);
    let (band_min_m, band_opt_m, band_max_m) =
        if eq == AggregateEquipmentClass::SelfPropelledArtillery {
            (15_000.0, 27_000.0, 40_000.0)
        } else {
            (35_000.0, 58_000.0, 85_000.0)
        };
    let solver = Wgs84GeodesicSolver;
    let dist_front_m = solver.inverse_geodesic_distance_m(u.position, geom.contact_front);
    let mut orders = Vec::new();

    if dist_front_m > band_max_m {
        let wp = offset_along_lane(
            geom.contact_front,
            geom.rear_az,
            band_opt_m,
            lane_m,
            cp.default_alt_m,
        );
        if let Some(mv) = emit_move(planner, u, issued_tick, 1, wp, cp.march_speed_mps) {
            orders.push(mv);
        }
        return PlannedUnitAction {
            entity_id: u.entity_id,
            tactical_task: "ARTILLERY_DEPLOY",
            orders,
        };
    }

    if dist_front_m < band_min_m {
        let wp = offset_along_lane(u.position, geom.rear_az, 8_000.0, 2_000.0, cp.default_alt_m);
        if let Some(mv) = emit_move(planner, u, issued_tick, 1, wp, cp.march_speed_mps) {
            orders.push(mv);
        }
        return PlannedUnitAction {
            entity_id: u.entity_id,
            tactical_task: "ARTILLERY_REPOSITION",
            orders,
        };
    }

    if let Some((tg, _)) = pick_domain_eligible_target(
        u,
        contacts,
        &u.primary_sku,
        cp.min_range_m,
        cp.max_range_m,
        |c| {
            if c.sidc_2525e.contains("1301") || c.sidc_2525e.contains("1401") {
                45.0
            } else {
                15.0
            }
        },
    ) {
        if let Some(vo) = emit_salvo(
            planner,
            u,
            issued_tick,
            1,
            tg.entity_id,
            &u.primary_sku,
            compute_class_salvo_count(u.equipment_class, u.hull_count, 12),
            cp.max_range_m,
        ) {
            orders.push(vo);
            let scoot_sign = if (issued_tick + u.entity_id).is_multiple_of(2) {
                65.0
            } else {
                -65.0
            };
            let scoot_az = normalize_azimuth_deg(geom.rear_az + scoot_sign);
            let scoot_wp = solver
                .direct_geodesic_point(u.position, scoot_az, 3_000.0)
                .unwrap_or(u.position);
            if let Some(mv) = emit_move(planner, u, issued_tick, 2, scoot_wp, cp.combat_speed_mps) {
                orders.push(mv);
            }
            return PlannedUnitAction {
                entity_id: u.entity_id,
                tactical_task: "SHOOT_AND_SCOOT",
                orders,
            };
        }
    }

    if u.cooldown_remaining_s > 0.5 {
        return PlannedUnitAction {
            entity_id: u.entity_id,
            tactical_task: "SHOOT_AND_SCOOT",
            orders,
        };
    }
    if let Some(mv) = emit_move(planner, u, issued_tick, 1, u.position, 1.0) {
        orders.push(mv);
    }
    PlannedUnitAction {
        entity_id: u.entity_id,
        tactical_task: "STANDOFF_FIRES_HOLD",
        orders,
    }
}

fn plan_iads_or_ew(
    planner: &HtnDoctrinePlanner,
    u: &OwnFormationSnapshot,
    contacts: &[ObservedEnemyContact],
    doctrine: OperationalDoctrineKind,
    geom: &TacticalGeometry,
    lane_m: f64,
    issued_tick: u64,
) -> PlannedUnitAction {
    let eq = u
        .equipment_class
        .unwrap_or(AggregateEquipmentClass::ShortMediumRangeSam);
    let cp = capability_profile(eq);
    let mut orders = Vec::new();
    let is_ew = eq == AggregateEquipmentClass::ConventionalTheaterMissileEw;
    let sku = if is_ew {
        &u.secondary_sku
    } else {
        &u.primary_sku
    };

    if let Some((tg, _)) =
        pick_domain_eligible_target(u, contacts, sku, cp.min_range_m, cp.max_range_m, |c| {
            if c.position.alt_m > 200.0 || c.sidc_2525e.contains("1401") {
                80.0
            } else {
                20.0
            }
        })
    {
        if let Some(vo) = emit_salvo(
            planner,
            u,
            issued_tick,
            1,
            tg.entity_id,
            sku,
            compute_class_salvo_count(u.equipment_class, u.hull_count, 10),
            cp.max_range_m,
        ) {
            orders.push(vo);
        }
    }

    let alt = cp.default_alt_m;
    let spd_c = cp.combat_speed_mps;
    let (task, wp, spd) = if is_ew {
        (
            "SEAD_STRIKE",
            offset_along_lane(geom.own_flot, geom.rear_az, 52_000.0, lane_m, alt),
            spd_c,
        )
    } else if doctrine == OperationalDoctrineKind::DefenseInDepthDenial {
        ("AIR_DEFENSE_AMBUSH", u.position, 1.0)
    } else if eq == AggregateEquipmentClass::ShortMediumRangeSam {
        (
            "SHORAD_BOUND",
            offset_along_lane(geom.own_flot, geom.rear_az, 16_000.0, lane_m, alt),
            spd_c,
        )
    } else {
        (
            "IADS_UMBRELLA",
            offset_along_lane(geom.own_flot, geom.rear_az, 50_000.0, lane_m, alt),
            spd_c,
        )
    };
    if let Some(mv) = emit_move(planner, u, issued_tick, 2, wp, spd) {
        orders.push(mv);
    }
    PlannedUnitAction {
        entity_id: u.entity_id,
        tactical_task: task,
        orders,
    }
}
