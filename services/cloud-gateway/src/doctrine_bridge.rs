//! Ring 3 -> Ring 2 Doctrinal C2 & Coalition Runtime Metadata Bridge (`D-035` / `SL-13`).
//! Maps live ECS formations and `SL-13` perceptual tracks into `HtnDoctrinePlanner` inputs.

pub use crate::campaign_stepper::{build_both_analytical_sides, init_coalition_runtime_meta};
use crate::{
    campaign_stepper::opposing_anchor, theater_catalog::UnitDoctrineMeta,
    wargame_types::TheaterRuntimeState, PerceptualTrackInput,
};
use polemos_schemas::AggregateEquipmentClass;
use sim_ai_c2::{
    compute_formation_power_index, HtnDoctrinePlanner, ObservedEnemyContact,
    OperationalDoctrineContext, OwnFormationSnapshot,
};
use sim_core::{capability_profile, DeterministicWorldEcs, SubstepC2Batch};

pub fn infer_class_from_sidc_or_meta(
    eq: Option<AggregateEquipmentClass>,
    meta: Option<&UnitDoctrineMeta>,
    sidc: &str,
    alt_m: f64,
) -> Option<AggregateEquipmentClass> {
    use AggregateEquipmentClass as E;
    if eq.is_some() {
        return eq;
    }
    if let Some(m) = meta {
        let cs = m.callsign.to_ascii_uppercase();
        let pl = m.platform.to_ascii_uppercase();
        return Some(match m.branch.as_str() {
            "AirForce" if cs.contains("AEW") || pl.contains("AWACS") || pl.contains("AEW") => {
                E::AewAndIsrAircraft
            }
            "AirForce" if cs.contains("TANK") || pl.contains("KC-") => E::TankerTransportAircraft,
            "AirForce" if cs.contains("UAV") || pl.contains("REAPER") || pl.contains("UCAV") => {
                E::ArmedUcavDroneWing
            }
            "AirForce" if pl.contains("BOMBER") => E::StrikeBomberConventional,
            "AirForce" => E::MultiroleFighter,
            "AirDefense"
                if pl.contains("PATRIOT") || pl.contains("S-400") || m.sensor_range_km > 150.0 =>
            {
                E::LongRangeSam
            }
            "AirDefense" => E::ShortMediumRangeSam,
            "Artillery"
                if m.primary_sku.contains("M31")
                    || pl.contains("HIMARS")
                    || pl.contains("MLRS") =>
            {
                E::MultipleLaunchRocketSystem
            }
            "Artillery" => E::SelfPropelledArtillery,
            "Armor" => E::MainBattleTank,
            "Navy" if pl.contains("CARRIER") || pl.contains("CVN") => E::AircraftCarrier,
            "Navy" if pl.contains("AMPHIB") || pl.contains("LHD") => E::AmphibiousSealiftShip,
            "Navy" if pl.contains("DDG") || pl.contains("DESTROYER") => E::CruiserDestroyer,
            "Navy" => E::FrigateCorvette,
            "Subsurface"
                if pl.contains("SSN") || pl.contains("VIRGINIA") || pl.contains("YASEN") =>
            {
                E::AttackSubmarineNuclearPowered
            }
            "Subsurface" => E::AttackSubmarineDiesel,
            _ => E::MotorizedLightInfantry,
        });
    }
    let dom = sidc.get(4..6).unwrap_or("10");
    Some(if alt_m < -5.0 || dom == "35" {
        E::AttackSubmarineDiesel
    } else if alt_m >= 1_200.0 || (dom == "01" && alt_m >= 600.0) {
        E::MultiroleFighter
    } else if alt_m >= 180.0 || dom == "01" {
        E::ArmedUcavDroneWing
    } else if dom == "30" {
        E::CruiserDestroyer
    } else if sidc.contains("1401") {
        E::ShortMediumRangeSam
    } else if sidc.contains("1303") {
        E::SelfPropelledArtillery
    } else if sidc.contains("1205") {
        E::MainBattleTank
    } else {
        E::MotorizedLightInfantry
    })
}

fn static_osint_power_for_faction(meta: &TheaterRuntimeState, fac: u16) -> f64 {
    let zero = sim_geodesy::Wgs84Coord {
        lat_deg: 0.0,
        lon_deg: 0.0,
        alt_m: 0.0,
    };
    let snaps: Vec<OwnFormationSnapshot> = meta
        .unit_meta
        .values()
        .filter(|m| m.faction_id == fac && m.initial_hulls > 0)
        .map(|m| OwnFormationSnapshot {
            entity_id: m.entity_id,
            faction_id: fac,
            equipment_class: infer_class_from_sidc_or_meta(None, Some(m), "", 0.0),
            sidc_2525e: String::new(),
            position: zero,
            hull_count: m.initial_hulls,
            munition_rounds: 100,
            fuel_kg: 1_000.0,
            readiness_pct: 0.90,
            suppression_pct: 0.0,
            cooldown_remaining_s: 0.0,
            primary_sku: m.primary_sku.clone(),
            secondary_sku: m.secondary_sku.clone(),
            max_speed_mps: m.max_speed_mps,
        })
        .collect();
    compute_formation_power_index(&snaps)
}

pub fn plan_single_faction_c2(
    world: &DeterministicWorldEcs,
    meta: &TheaterRuntimeState,
    tracks: &[PerceptualTrackInput],
    fac: u16,
    issued_tick: u64,
) -> (String, String, Vec<SubstepC2Batch>) {
    let mut own = Vec::new();
    for (&uid, u) in world.iter_units() {
        if u.is_disaggregated_container() || u.faction_id() != fac || u.hull_count() == 0 {
            continue;
        }
        let um = meta.unit_meta.get(&uid);
        if um.is_some_and(|m| m.branch == "Neutral" || m.branch == "Logistics") {
            continue;
        }
        let eq = infer_class_from_sidc_or_meta(
            u.equipment_class(),
            um,
            u.sidc_2525e(),
            u.position().alt_m,
        );
        let cp = eq.map(capability_profile);
        let p_sku = cp.map_or("SKU-120MM-APFSDS", |p| {
            if fac == 1 {
                p.primary_blue_sku
            } else {
                p.primary_red_sku
            }
        });
        let s_sku = cp.map_or("SKU-FGM148-JAVELIN", |p| {
            if fac == 1 {
                p.secondary_blue_sku
            } else {
                p.secondary_red_sku
            }
        });
        own.push(OwnFormationSnapshot {
            entity_id: uid,
            faction_id: fac,
            equipment_class: eq,
            sidc_2525e: u.sidc_2525e().to_string(),
            position: u.position(),
            hull_count: u.hull_count(),
            munition_rounds: u.munition_rounds(),
            fuel_kg: u.fuel_kg(),
            readiness_pct: u.readiness_pct(),
            suppression_pct: u.suppression_pct(),
            cooldown_remaining_s: u.weapon_cooldown_remaining_s(),
            primary_sku: um.map_or_else(|| p_sku.to_string(), |m| m.primary_sku.clone()),
            secondary_sku: um.map_or_else(|| s_sku.to_string(), |m| m.secondary_sku.clone()),
            max_speed_mps: um.map_or_else(
                || cp.map_or(14.0, |p| p.march_speed_mps),
                |m| m.max_speed_mps,
            ),
        });
    }
    let contacts: Vec<ObservedEnemyContact> = tracks
        .iter()
        .filter(|t| t.observer_faction_id == fac)
        .map(|t| ObservedEnemyContact {
            entity_id: t.track_id,
            equipment_class: infer_class_from_sidc_or_meta(
                None,
                None,
                &t.suspected_sidc_2525e,
                t.estimated_pos.alt_m,
            ),
            sidc_2525e: t.suspected_sidc_2525e.clone(),
            position: t.estimated_pos,
            estimated_hulls: 8,
        })
        .collect();
    let opp = if fac == 1 { 2 } else { 1 };
    let ctx = OperationalDoctrineContext {
        faction_id: fac,
        posture: meta.posture,
        is_defending_side: if fac == 1 {
            meta.side_a_is_defending
        } else {
            meta.side_b_is_defending
        },
        own_combat_power_index: compute_formation_power_index(&own),
        estimated_enemy_power_index: static_osint_power_for_faction(meta, opp),
        sim_elapsed_seconds: world.sim_elapsed_seconds(),
        enemy_axis_target: opposing_anchor(meta, fac),
    };
    let (doc, phase, actions) =
        HtnDoctrinePlanner::new().plan_faction_turn(&own, &contacts, &ctx, issued_tick);
    let batches = actions
        .into_iter()
        .map(|a| SubstepC2Batch {
            entity_id: a.entity_id,
            tactical_task: a.tactical_task,
            orders: a.orders,
        })
        .collect();
    (
        doc.as_label().to_string(),
        phase.as_label().to_string(),
        batches,
    )
}
