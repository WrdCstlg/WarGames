//! Role-Accurate Air, ISR & SEAD Order Synthesis (`D-027` / `D-035`).

use crate::doctrine::{
    classify_operational_doctrine, CampaignPhaseKind, ObservedEnemyContact,
    OperationalDoctrineContext, OperationalDoctrineKind, OwnFormationSnapshot,
};
use crate::role_tactics_surface::plan_surface_or_maritime_unit;
use crate::tactical_helpers::{
    compute_geometry, emit_move, emit_salvo, offset_along_lane, pick_domain_eligible_target,
    PlannedUnitAction, TacticalGeometry,
};
use crate::HtnDoctrinePlanner;
use polemos_schemas::AggregateEquipmentClass;
use sim_core::{capability_profile, compute_class_salvo_count};

/// Plans doctrinal C-BML `ValidatedOrder` actions across all living formations of a faction.
pub fn plan_doctrinal_faction_actions(
    planner: &HtnDoctrinePlanner,
    own_units: &[OwnFormationSnapshot],
    enemy_contacts: &[ObservedEnemyContact],
    ctx: &OperationalDoctrineContext,
    issued_tick: u64,
) -> (
    OperationalDoctrineKind,
    CampaignPhaseKind,
    Vec<PlannedUnitAction>,
) {
    use AggregateEquipmentClass as E;
    let (doctrine, phase) = classify_operational_doctrine(own_units, enemy_contacts, ctx);
    let geom = compute_geometry(own_units, enemy_contacts, ctx);
    let mut actions = Vec::with_capacity(own_units.len());

    for (idx, u) in own_units.iter().enumerate() {
        if u.hull_count == 0 {
            continue;
        }
        let lane_m = ((idx % 5) as f64 - 2.0) * 9_000.0;
        let act = match u.equipment_class {
            Some(E::AewAndIsrAircraft | E::TankerTransportAircraft) => {
                let is_aew = u.equipment_class == Some(E::AewAndIsrAircraft);
                let side_leg = if (issued_tick + u.entity_id).is_multiple_of(2) {
                    18_000.0
                } else {
                    -18_000.0
                };
                let alt = if is_aew { 9_800.0 } else { 9_200.0 };
                let orbit =
                    offset_along_lane(geom.own_flot, geom.rear_az, 120_000.0, side_leg, alt);
                let orders = emit_move(planner, u, issued_tick, 1, orbit, 195.0)
                    .into_iter()
                    .collect();
                PlannedUnitAction {
                    entity_id: u.entity_id,
                    tactical_task: if is_aew { "AEW_ORBIT" } else { "TANKER_ORBIT" },
                    orders,
                }
            }
            Some(E::ArmedUcavDroneWing) => {
                let cp = capability_profile(E::ArmedUcavDroneWing);
                let wp = offset_along_lane(
                    geom.own_flot,
                    geom.fwd_az,
                    40_000.0,
                    lane_m,
                    cp.default_alt_m,
                );
                let mut orders = Vec::new();
                if let Some((tg, _)) = pick_domain_eligible_target(
                    u,
                    enemy_contacts,
                    &u.primary_sku,
                    cp.min_range_m,
                    cp.max_range_m,
                    |c| {
                        if c.sidc_2525e.contains("1401") {
                            40.0
                        } else {
                            10.0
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
                        compute_class_salvo_count(u.equipment_class, u.hull_count, 6),
                        cp.max_range_m,
                    ) {
                        orders.push(vo);
                    }
                }
                if let Some(mv) = emit_move(planner, u, issued_tick, 2, wp, cp.combat_speed_mps) {
                    orders.push(mv);
                }
                PlannedUnitAction {
                    entity_id: u.entity_id,
                    tactical_task: "ISR_SCREEN",
                    orders,
                }
            }
            Some(E::MultiroleFighter | E::StrikeBomberConventional | E::AttackHelicopter) => {
                plan_air_combat_unit(planner, u, enemy_contacts, &geom, lane_m, issued_tick)
            }
            _ => plan_surface_or_maritime_unit(
                planner,
                u,
                enemy_contacts,
                doctrine,
                phase,
                &geom,
                lane_m,
                issued_tick,
            ),
        };
        actions.push(act);
    }
    (doctrine, phase, actions)
}

fn is_sam_contact(c: &ObservedEnemyContact) -> bool {
    matches!(
        c.equipment_class,
        Some(AggregateEquipmentClass::ShortMediumRangeSam | AggregateEquipmentClass::LongRangeSam)
    ) || c.sidc_2525e.contains("1401")
}

fn plan_air_combat_unit(
    planner: &HtnDoctrinePlanner,
    u: &OwnFormationSnapshot,
    contacts: &[ObservedEnemyContact],
    geom: &TacticalGeometry,
    lane_m: f64,
    issued_tick: u64,
) -> PlannedUnitAction {
    let eq = u
        .equipment_class
        .unwrap_or(AggregateEquipmentClass::MultiroleFighter);
    let cp = capability_profile(eq);
    let mut orders = Vec::new();
    let mut task = match eq {
        AggregateEquipmentClass::MultiroleFighter => "CAP_SWEEP",
        AggregateEquipmentClass::StrikeBomberConventional => "STANDOFF_STRIKE",
        _ => "CLOSE_AIR_SUPPORT",
    };

    if let Some((sead_tg, _)) = pick_domain_eligible_target(
        u,
        contacts,
        &u.secondary_sku,
        cp.min_range_m,
        cp.max_range_m,
        |c| if is_sam_contact(c) { 200.0 } else { -50.0 },
    ) {
        if is_sam_contact(sead_tg) {
            if let Some(vo) = emit_salvo(
                planner,
                u,
                issued_tick,
                1,
                sead_tg.entity_id,
                &u.secondary_sku,
                compute_class_salvo_count(u.equipment_class, u.hull_count, 12),
                cp.max_range_m,
            ) {
                task = "SEAD_STRIKE";
                orders.push(vo);
            }
        }
    }

    if orders.is_empty() {
        if let Some((tg, _)) = pick_domain_eligible_target(
            u,
            contacts,
            &u.primary_sku,
            cp.min_range_m,
            cp.max_range_m,
            |c| {
                if c.position.alt_m > 400.0 {
                    120.0
                } else {
                    30.0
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
            }
        }
    }

    let wp = if u.cooldown_remaining_s > 60.0 {
        task = "SORTIE_TURNAROUND";
        offset_along_lane(
            geom.own_flot,
            geom.rear_az,
            65_000.0,
            lane_m,
            cp.default_alt_m,
        )
    } else if eq == AggregateEquipmentClass::StrikeBomberConventional {
        offset_along_lane(
            geom.own_flot,
            geom.rear_az,
            70_000.0,
            lane_m,
            cp.default_alt_m,
        )
    } else if eq == AggregateEquipmentClass::AttackHelicopter {
        offset_along_lane(
            geom.own_flot,
            geom.fwd_az,
            6_000.0,
            lane_m,
            cp.default_alt_m,
        )
    } else {
        let mut sweep = geom.contact_front;
        sweep.alt_m = cp.default_alt_m;
        sweep
    };
    if let Some(mv) = emit_move(planner, u, issued_tick, 2, wp, cp.combat_speed_mps) {
        orders.push(mv);
    }
    PlannedUnitAction {
        entity_id: u.entity_id,
        tactical_task: task,
        orders,
    }
}
