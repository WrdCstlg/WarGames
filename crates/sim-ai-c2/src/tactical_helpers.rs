//! Shared Geodesic Lane Geometry, Target Eligibility Picker & Sealed Order Emitters (`D-035`).

use crate::doctrine::{ObservedEnemyContact, OperationalDoctrineContext, OwnFormationSnapshot};
use crate::{DoctrineDirective, DoctrineOrderContext, HtnDoctrinePlanner};
use polemos_schemas::{AggregateEquipmentClass, CbmlGeoCoord};
use sim_core::{
    clamp_maritime_coord_to_sea, is_engagement_domain_eligible, normalize_azimuth_deg,
    GeodesicSolver, Wgs84Coord, Wgs84GeodesicSolver,
};
use sim_invariants::ValidatedOrder;

/// Validated tactical orders and task posture tag synthesized for a single unit on one C2 turn.
#[derive(Debug, Clone)]
pub struct PlannedUnitAction {
    pub entity_id: u64,
    pub tactical_task: &'static str,
    pub orders: Vec<ValidatedOrder>,
}

/// Shared theater frontline and axis geometry computed once per faction C2 turn.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TacticalGeometry {
    pub own_flot: Wgs84Coord,
    pub contact_front: Wgs84Coord,
    pub fwd_az: f64,
    pub rear_az: f64,
}

pub(crate) fn to_cbml_coord(c: Wgs84Coord) -> CbmlGeoCoord {
    CbmlGeoCoord {
        lat_deg: c.lat_deg,
        lon_deg: c.lon_deg,
        alt_m: c.alt_m,
    }
}

pub(crate) fn offset_along_lane(
    origin: Wgs84Coord,
    along_az_deg: f64,
    along_dist_m: f64,
    lateral_m: f64,
    alt_m: f64,
) -> Wgs84Coord {
    let solver = Wgs84GeodesicSolver;
    let p1 = solver
        .direct_geodesic_point(
            origin,
            normalize_azimuth_deg(along_az_deg),
            along_dist_m.max(0.0),
        )
        .unwrap_or(origin);
    let lat_az = if lateral_m >= 0.0 {
        normalize_azimuth_deg(along_az_deg + 90.0)
    } else {
        normalize_azimuth_deg(along_az_deg - 90.0)
    };
    let mut p2 = solver
        .direct_geodesic_point(p1, lat_az, lateral_m.abs())
        .unwrap_or(p1);
    p2.alt_m = alt_m;
    p2
}

pub(crate) fn emit_move(
    planner: &HtnDoctrinePlanner,
    u: &OwnFormationSnapshot,
    issued_tick: u64,
    seq: usize,
    wp: Wgs84Coord,
    speed_mps: f32,
) -> Option<ValidatedOrder> {
    let domain = u
        .equipment_class
        .map(|c| c.domain_name())
        .unwrap_or_else(|| {
            if u.position.alt_m > 300.0 {
                "Air"
            } else if u.position.alt_m < -5.0 {
                "Subsurface"
            } else {
                "Land"
            }
        });
    let safe_wp = if domain == "MaritimeSurface" || domain == "Subsurface" {
        clamp_maritime_coord_to_sea(wp, u.faction_id, u.entity_id as usize % 7)
    } else {
        wp
    };
    let ctx = DoctrineOrderContext {
        order_id: format!("DOC-M-{}-{}-{seq}", issued_tick, u.entity_id),
        issuer_id: format!("HTN-DOC-F{}", u.faction_id),
        faction_id: u.faction_id,
        target_unit_ids: vec![u.entity_id],
        issued_tick,
        c2_channel: "Satcom".to_string(),
    };
    planner
        .plan_directive(
            &ctx,
            &DoctrineDirective::Maneuver {
                waypoints: vec![to_cbml_coord(safe_wp)],
                speed_limit_mps: speed_mps.clamp(0.5, 9_000.0),
                domain: domain.to_string(),
            },
        )
        .ok()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_salvo(
    planner: &HtnDoctrinePlanner,
    u: &OwnFormationSnapshot,
    issued_tick: u64,
    seq: usize,
    target_id: u64,
    sku: &str,
    desired_salvo: u32,
    max_range_m: f64,
) -> Option<ValidatedOrder> {
    if u.munition_rounds == 0 || u.cooldown_remaining_s > 0.5 || sku.is_empty() {
        return None;
    }
    let count = desired_salvo.clamp(1, 24).min(u.munition_rounds);
    let ctx = DoctrineOrderContext {
        order_id: format!("DOC-F-{}-{}-{seq}", issued_tick, u.entity_id),
        issuer_id: format!("HTN-DOC-F{}", u.faction_id),
        faction_id: u.faction_id,
        target_unit_ids: vec![u.entity_id],
        issued_tick,
        c2_channel: "Satcom".to_string(),
    };
    planner
        .plan_directive(
            &ctx,
            &DoctrineDirective::FiresSalvo {
                target_track_or_node_id: target_id,
                munition_sku_id: sku.to_string(),
                salvo_count: count,
                max_range_m: (max_range_m as f32).max(500.0),
            },
        )
        .ok()
}

pub(crate) fn pick_domain_eligible_target<'a, F>(
    u: &OwnFormationSnapshot,
    contacts: &'a [ObservedEnemyContact],
    sku: &str,
    min_range_m: f64,
    max_range_m: f64,
    priority_bonus: F,
) -> Option<(&'a ObservedEnemyContact, f64)>
where
    F: Fn(&ObservedEnemyContact) -> f64,
{
    let solver = Wgs84GeodesicSolver;
    let mut best: Option<(&ObservedEnemyContact, f64, f64)> = None;
    for c in contacts {
        if !is_engagement_domain_eligible(
            u.equipment_class,
            &u.sidc_2525e,
            u.position.alt_m,
            c.equipment_class,
            &c.sidc_2525e,
            c.position.alt_m,
            sku,
        ) {
            continue;
        }
        let d = solver.inverse_geodesic_distance_m(u.position, c.position);
        if d < min_range_m || d > max_range_m {
            continue;
        }
        let score = priority_bonus(c) - (d / 1_000.0);
        if best.map(|b| score > b.2).unwrap_or(true) {
            best = Some((c, d, score));
        }
    }
    best.map(|(c, d, _)| (c, d))
}

pub(crate) fn compute_geometry(
    own_units: &[OwnFormationSnapshot],
    contacts: &[ObservedEnemyContact],
    ctx: &OperationalDoctrineContext,
) -> TacticalGeometry {
    let solver = Wgs84GeodesicSolver;
    let fallback = own_units
        .first()
        .map(|u| u.position)
        .unwrap_or(ctx.enemy_axis_target);
    let contact_front = contacts
        .iter()
        .filter(|c| c.position.alt_m <= 1_500.0)
        .min_by(|a, b| {
            let da = solver.inverse_geodesic_distance_m(fallback, a.position);
            let db = solver.inverse_geodesic_distance_m(fallback, b.position);
            da.total_cmp(&db)
        })
        .map(|c| c.position)
        .unwrap_or(ctx.enemy_axis_target);

    let own_flot = own_units
        .iter()
        .filter(|u| {
            u.hull_count > 0
                && !matches!(
                    u.equipment_class,
                    Some(
                        AggregateEquipmentClass::AewAndIsrAircraft
                            | AggregateEquipmentClass::TankerTransportAircraft
                            | AggregateEquipmentClass::ArmedUcavDroneWing
                            | AggregateEquipmentClass::StrikeBomberConventional
                            | AggregateEquipmentClass::MultiroleFighter
                    )
                )
        })
        .min_by(|a, b| {
            let da = solver.inverse_geodesic_distance_m(a.position, contact_front);
            let db = solver.inverse_geodesic_distance_m(b.position, contact_front);
            da.total_cmp(&db)
        })
        .map(|u| u.position)
        .unwrap_or(fallback);

    let mut flot_ground = own_flot;
    flot_ground.alt_m = 0.0;
    let inv = solver.inverse_geodesic(flot_ground, contact_front);
    let fwd_az = if inv.distance_m > 500.0 {
        inv.initial_azimuth_deg
    } else if ctx.faction_id == 1 {
        90.0
    } else {
        270.0
    };
    TacticalGeometry {
        own_flot: flot_ground,
        contact_front,
        fwd_az,
        rear_az: normalize_azimuth_deg(fwd_az + 180.0),
    }
}
