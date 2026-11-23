//! Ring 3 -> Ring 2 Doctrinal C2 & Coalition Runtime Metadata Bridge (`D-035` / `SL-13`).
//! Maps live ECS formations and `SL-13` perceptual tracks into `HtnDoctrinePlanner` inputs.

pub use crate::campaign_stepper::{build_both_analytical_sides, init_coalition_runtime_meta};
use crate::{
    campaign_stepper::opposing_anchor, theater_catalog::UnitDoctrineMeta,
    wargame_types::TheaterRuntimeState, PerceptualTrackInput,
};
use polemos_schemas::AggregateEquipmentClass;
use sim_ai_c2::{
    compute_formation_power_index, compute_observed_contact_power_index, HtnDoctrinePlanner,
    ObservedEnemyContact, OperationalDoctrineContext, OwnFormationSnapshot,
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

fn estimate_hulls_from_track_sidc(sidc: &str, eq: Option<AggregateEquipmentClass>) -> u32 {
    use AggregateEquipmentClass as E;
    match eq {
        Some(E::AircraftCarrier) => return 1,
        Some(
            E::CruiserDestroyer
            | E::AttackSubmarineNuclearPowered
            | E::AttackSubmarineDiesel
            | E::AmphibiousSealiftShip,
        ) => return 3,
        Some(E::FrigateCorvette | E::AewAndIsrAircraft | E::TankerTransportAircraft) => return 4,
        _ => {}
    }
    match sidc.get(8..10) {
        Some("18") => 24,
        Some("17") => 18,
        Some("16") => 14,
        Some("15") => 10,
        Some("14") => 6,
        _ => 8,
    }
}

pub fn plan_single_faction_c2(
    world: &DeterministicWorldEcs,
    meta: &TheaterRuntimeState,
    tracks: &[PerceptualTrackInput],
    fac: u16,
    issued_tick: u64,
) -> (
    String,
    String,
    Vec<(u64, &'static str)>,
    Vec<SubstepC2Batch>,
) {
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
        .map(|t| {
            let eq = infer_class_from_sidc_or_meta(
                None,
                None,
                &t.suspected_sidc_2525e,
                t.estimated_pos.alt_m,
            );
            let resolved_id =
                crate::fow_guard::resolve_track_entity_id_in_world(world, fac, t.track_id)
                    .unwrap_or(t.track_id);
            ObservedEnemyContact {
                entity_id: resolved_id,
                equipment_class: eq,
                sidc_2525e: t.suspected_sidc_2525e.clone(),
                position: t.estimated_pos,
                estimated_hulls: estimate_hulls_from_track_sidc(&t.suspected_sidc_2525e, eq),
            }
        })
        .collect();
    let ctx = OperationalDoctrineContext {
        faction_id: fac,
        posture: meta.posture,
        is_defending_side: if fac == 1 {
            meta.side_a_is_defending
        } else {
            meta.side_b_is_defending
        },
        own_combat_power_index: compute_formation_power_index(&own),
        estimated_enemy_power_index: compute_observed_contact_power_index(&contacts),
        sim_elapsed_seconds: world.sim_elapsed_seconds(),
        enemy_axis_target: opposing_anchor(meta, fac),
    };
    let (doc, phase, actions) =
        HtnDoctrinePlanner::new().plan_faction_turn(&own, &contacts, &ctx, issued_tick);
    let mut labels = Vec::with_capacity(actions.len());
    let mut batches = Vec::with_capacity(actions.len());
    for a in actions {
        labels.push((a.entity_id, a.tactical_task));
        batches.push(SubstepC2Batch { orders: a.orders });
    }
    (
        doc.as_label().to_string(),
        phase.as_label().to_string(),
        labels,
        batches,
    )
}
