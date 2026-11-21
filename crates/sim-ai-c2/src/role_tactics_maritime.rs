//! Role-Accurate Ground Combined-Arms & Maritime/Subsurface Tactics (`D-027` / `D-035`).

use crate::doctrine::{
    CampaignPhaseKind, ObservedEnemyContact, OperationalDoctrineKind, OwnFormationSnapshot,
};
use crate::tactical_helpers::{
    emit_move, emit_salvo, offset_along_lane, pick_domain_eligible_target, PlannedUnitAction,
    TacticalGeometry,
};
use crate::HtnDoctrinePlanner;
use polemos_schemas::AggregateEquipmentClass;
use sim_core::{capability_profile, compute_class_salvo_count};

#[allow(clippy::too_many_arguments)]
pub(crate) fn plan_ground_maneuver(
    planner: &HtnDoctrinePlanner,
    u: &OwnFormationSnapshot,
    contacts: &[ObservedEnemyContact],
    doctrine: OperationalDoctrineKind,
    phase: CampaignPhaseKind,
    geom: &TacticalGeometry,
    lane_m: f64,
    issued_tick: u64,
) -> PlannedUnitAction {
    let max_r = u
        .equipment_class
        .map(|c| capability_profile(c).max_range_m)
        .unwrap_or(18_000.0);
    let spd = u
        .equipment_class
        .map(|c| capability_profile(c).combat_speed_mps)
        .unwrap_or_else(|| u.max_speed_mps.clamp(6.0, 16.0));
    let mut orders = Vec::new();

    if let Some((tg, _)) =
        pick_domain_eligible_target(u, contacts, &u.primary_sku, 50.0, max_r, |_| 25.0)
    {
        if let Some(vo) = emit_salvo(
            planner,
            u,
            issued_tick,
            1,
            tg.entity_id,
            &u.primary_sku,
            compute_class_salvo_count(u.equipment_class, u.hull_count, 10),
            max_r,
        ) {
            orders.push(vo);
        }
    }

    let (task, wp, move_spd) = if doctrine == OperationalDoctrineKind::DefenseInDepthDenial
        && phase == CampaignPhaseKind::DefenseInDepthHold
    {
        if u.equipment_class == Some(AggregateEquipmentClass::MainBattleTank) {
            (
                "RESERVE_HOLD",
                offset_along_lane(
                    geom.own_flot,
                    geom.rear_az,
                    14_000.0,
                    lane_m,
                    u.position.alt_m,
                ),
                spd,
            )
        } else {
            ("CHOKEPOINT_DEFENSE", u.position, 1.0)
        }
    } else if matches!(
        phase,
        CampaignPhaseKind::IsrAndSeadShaping
            | CampaignPhaseKind::FiresPreparation
            | CampaignPhaseKind::SeaAirControlShaping
    ) {
        ("SHAPING_HOLD", u.position, 1.0)
    } else {
        let label = if phase == CampaignPhaseKind::CounterAttackWindow {
            "COUNTER_ATTACK"
        } else {
            "COMBINED_ARMS_ADVANCE"
        };
        let adv = offset_along_lane(
            geom.contact_front,
            geom.rear_az,
            3_500.0,
            lane_m,
            u.position.alt_m,
        );
        (label, adv, spd)
    };
    if let Some(mv) = emit_move(planner, u, issued_tick, 2, wp, move_spd) {
        orders.push(mv);
    }
    PlannedUnitAction {
        entity_id: u.entity_id,
        tactical_task: task,
        orders,
    }
}

pub(crate) fn plan_maritime_unit(
    planner: &HtnDoctrinePlanner,
    u: &OwnFormationSnapshot,
    contacts: &[ObservedEnemyContact],
    phase: CampaignPhaseKind,
    geom: &TacticalGeometry,
    lane_m: f64,
    issued_tick: u64,
) -> PlannedUnitAction {
    use AggregateEquipmentClass as E;
    let eq = u.equipment_class.unwrap_or(E::FrigateCorvette);
    let cp = capability_profile(eq);
    let mut orders = Vec::new();

    if let Some((tg, _)) = pick_domain_eligible_target(
        u,
        contacts,
        &u.primary_sku,
        cp.min_range_m,
        cp.max_range_m,
        |c| {
            if c.sidc_2525e.get(4..6) == Some("30") {
                70.0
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

    let (task, wp, spd) = match eq {
        E::AttackSubmarineDiesel | E::AttackSubmarineNuclearPowered => (
            "SUB_BARRIER_AMBUSH",
            offset_along_lane(
                geom.contact_front,
                geom.rear_az,
                32_000.0,
                lane_m,
                cp.default_alt_m,
            ),
            cp.combat_speed_mps,
        ),
        E::AmphibiousSealiftShip => {
            if phase == CampaignPhaseKind::AmphibiousClosure {
                (
                    "AMPHIB_CLOSURE",
                    offset_along_lane(geom.contact_front, geom.rear_az, 18_000.0, lane_m, 0.0),
                    cp.march_speed_mps,
                )
            } else {
                (
                    "AMPHIB_STANDOFF_HOLD",
                    offset_along_lane(geom.own_flot, geom.rear_az, 150_000.0, lane_m, 0.0),
                    cp.combat_speed_mps,
                )
            }
        }
        E::AircraftCarrier => (
            "CARRIER_STRIKE_ORBIT",
            offset_along_lane(geom.own_flot, geom.rear_az, 95_000.0, lane_m, 0.0),
            cp.combat_speed_mps,
        ),
        _ => (
            "SEA_DENIAL_PATROL",
            offset_along_lane(geom.contact_front, geom.rear_az, 65_000.0, lane_m, 0.0),
            cp.combat_speed_mps,
        ),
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
