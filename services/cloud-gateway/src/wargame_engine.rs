//! Dynamic WGS-84 radar/sonar Fog-of-War (`SL-13`), BDA telemetry feed, reserve deployment,
//! and `HtnDoctrinePlanner` conventional AI opponent engine (`D-014`).

use crate::{
    theater_catalog::UnitDoctrineMeta,
    wargame_types::{BdaEventDto, SalvoVectorDto, TheaterRuntimeState},
    weapons_catalog::reserve_unit_templates,
    PerceptualTrackInput,
};
use polemos_schemas::AggregateEquipmentClass;
use rand_core::RngCore;
use sim_core::{
    DeterministicWorldEcs, EngagementTelemetryRecord, SimulationScaleTier, UnitEcsComponent,
};
use sim_geodesy::{GeodesicSolver, Wgs84Coord, Wgs84GeodesicSolver};

/// Recomputes noisy sensor-derived `PerceptualTrackInput` contacts across factions (`sub_idx == 0`).
pub fn recompute_sensor_fow_tracks(
    world: &DeterministicWorldEcs,
    meta: &TheaterRuntimeState,
) -> Vec<PerceptualTrackInput> {
    recompute_sensor_fow_tracks_at_substep(world, meta, 0)
}

/// Sub-step-aware `SL-13` sensor FoW evaluator incorporating `AEW-ISR` sensor-network extension.
pub fn recompute_sensor_fow_tracks_at_substep(
    world: &DeterministicWorldEcs,
    meta: &TheaterRuntimeState,
    sub_idx: u64,
) -> Vec<PerceptualTrackInput> {
    let solver = Wgs84GeodesicSolver;
    let mut out = Vec::new();
    let tick = world.tick_index();

    for viewer_fac in [1u16, 2u16, 3u16] {
        let aew_positions: Vec<Wgs84Coord> = world
            .iter_units()
            .filter(|(_, u)| {
                !u.is_disaggregated_container()
                    && u.hull_count() > 0
                    && u.faction_id() == viewer_fac
                    && u.equipment_class() == Some(AggregateEquipmentClass::AewAndIsrAircraft)
            })
            .map(|(_, u)| u.position())
            .collect();

        for (&tgt_id, tgt) in world.iter_units() {
            if tgt.is_disaggregated_container()
                || tgt.hull_count() == 0
                || tgt.faction_id() == viewer_fac
                || (viewer_fac == 3 && tgt.faction_id() != 3)
            {
                continue;
            }
            let is_sub = tgt.position().alt_m < -5.0
                || meta
                    .unit_meta
                    .get(&tgt_id)
                    .is_some_and(|m| m.branch == "Subsurface");
            let mut best_ratio: Option<(f64, u32)> = None;

            for (&obs_id, obs) in world.iter_units() {
                if obs.is_disaggregated_container()
                    || obs.hull_count() == 0
                    || obs.faction_id() != viewer_fac
                {
                    continue;
                }
                let om = meta.unit_meta.get(&obs_id);
                let mut base_km = om.map_or(45.0, |m| m.sensor_range_km);
                if aew_positions
                    .iter()
                    .any(|&ap| solver.inverse_geodesic_distance_m(ap, obs.position()) <= 420_000.0)
                {
                    base_km *= 1.30;
                }
                let asw = om.is_some_and(|m| {
                    m.branch == "Navy" || m.branch == "Subsurface" || m.callsign.contains("MPA")
                });
                let eff_km = if is_sub && !asw {
                    base_km * 0.25
                } else {
                    base_km
                };
                let dist_km =
                    solver.inverse_geodesic_distance_m(obs.position(), tgt.position()) / 1000.0;
                if dist_km <= eff_km {
                    let ratio = (dist_km / eff_km.max(1.0)).clamp(0.05, 1.0);
                    let mask = if is_sub {
                        8
                    } else if tgt.position().alt_m > 500.0 {
                        4
                    } else {
                        2
                    };
                    if best_ratio.is_none_or(|(b, _)| ratio < b) {
                        best_ratio = Some((ratio, mask));
                    }
                }
            }

            if let Some((ratio, modality_mask)) = best_ratio {
                let cep_m = (180.0 + ratio * 720.0 + if is_sub { 450.0 } else { 0.0 }) as f32;
                let seed_key = tgt_id ^ (u64::from(viewer_fac) << 32) ^ (sub_idx << 48);
                let mut rng = world.rng_hierarchy().stream_for(tick, 2, seed_key);
                let az_deg = f64::from(rng.next_u32() % 3600) * 0.1;
                let ellipse_orient_deg = (rng.next_u32() % 1800) as f32 * 0.1;
                let vel_noise_bits = rng.next_u32();
                let offset_m = f64::from(cep_m) * 0.62 + 145.0;
                let mut noisy_pos = solver
                    .direct_geodesic_point(tgt.position(), az_deg, offset_m)
                    .unwrap_or(tgt.position());
                noisy_pos.alt_m = (tgt.position().alt_m / 25.0).round() * 25.0 + 5.0;
                let opaque_id = crate::fow_guard::opaque_sensor_track_id(
                    world.run_id(),
                    world.rng_hierarchy().master_seed(),
                    viewer_fac,
                    tgt_id,
                );
                out.push(PerceptualTrackInput {
                    track_id: opaque_id,
                    observer_faction_id: viewer_fac,
                    suspected_sidc_2525e: crate::fow_guard::coarse_hostile_track_sidc(
                        tgt.sidc_2525e(),
                        tgt.position().alt_m,
                        modality_mask,
                    ),
                    classification_confidence: (0.94 - (ratio as f32) * 0.36).clamp(0.42, 0.95),
                    estimated_pos: noisy_pos,
                    semi_major_m: cep_m,
                    semi_minor_m: cep_m * 0.58,
                    orientation_deg: ellipse_orient_deg,
                    estimated_vel_mps: crate::fow_guard::noisy_track_velocity(
                        tgt.velocity_ecef(),
                        vel_noise_bits,
                        cep_m,
                    ),
                    last_detected_tick: tick,
                    sensor_modality_mask: modality_mask,
                });
            }
        }
    }
    out
}

/// Appends drained `EngagementTelemetryRecord` items into `meta.bda_log` and `meta.recent_salvos`.
pub fn record_engagements(
    world: &DeterministicWorldEcs,
    meta: &mut TheaterRuntimeState,
    records: Vec<EngagementTelemetryRecord>,
) {
    for rec in records {
        let sh_u = world.get_unit(rec.shooter_entity_id);
        let tg_u = world.get_unit(rec.target_entity_id);
        let sh_fac = sh_u.map_or(0, UnitEcsComponent::faction_id);
        let tg_fac = tg_u.map_or(0, UnitEcsComponent::faction_id);
        let sh_cs = meta.unit_meta.get(&rec.shooter_entity_id).map_or_else(
            || format!("UNIT-{}", rec.shooter_entity_id),
            |m| m.callsign.clone(),
        );
        let tg_cs = meta.unit_meta.get(&rec.target_entity_id).map_or_else(
            || format!("UNIT-{}", rec.target_entity_id),
            |m| m.callsign.clone(),
        );

        if let (Some(sh), Some(tg)) = (sh_u, tg_u) {
            meta.recent_salvos.push_front(SalvoVectorDto {
                tick: rec.tick_index,
                shooter_id: rec.shooter_entity_id,
                shooter_faction: sh_fac,
                from_lat: sh.position().lat_deg,
                from_lon: sh.position().lon_deg,
                to_lat: tg.position().lat_deg,
                to_lon: tg.position().lon_deg,
                munition_sku: rec.munition_sku_id.clone(),
                kills: rec.kills_inflicted,
            });
            while meta.recent_salvos.len() > 24 {
                meta.recent_salvos.pop_back();
            }
        }

        if rec.kills_inflicted > 0 {
            let entry = meta
                .confirmed_kills_by_pair
                .entry((sh_fac, tg_fac))
                .or_insert(0);
            *entry = entry.saturating_add(rec.kills_inflicted);
        }

        meta.bda_log.push_front(BdaEventDto {
            tick: rec.tick_index,
            shooter_id: rec.shooter_entity_id,
            shooter_faction: sh_fac,
            shooter_callsign: sh_cs,
            target_id: rec.target_entity_id,
            target_faction: tg_fac,
            target_callsign: tg_cs,
            munition_sku: rec.munition_sku_id,
            range_km: (rec.geodesic_range_m / 10.0).round() / 100.0,
            hit_prob: rec.hit_probability,
            kills: rec.kills_inflicted,
        });
        while meta.bda_log.len() > 48 {
            meta.bda_log.pop_back();
        }
    }
}

/// Synthesizes and applies capability-derived `HtnDoctrinePlanner` `ValidatedOrder` batches for `ai_faction`.
pub fn enqueue_ai_opponent_orders(
    world: &mut DeterministicWorldEcs,
    meta: &mut TheaterRuntimeState,
    tracks: &[PerceptualTrackInput],
    ai_faction: u16,
) {
    let (doc, phase, task_labels, batches) = crate::campaign_stepper::plan_single_faction_c2(
        world,
        meta,
        tracks,
        ai_faction,
        world.tick_index(),
    );
    if ai_faction == 1 {
        meta.side_a_doctrine = doc;
        meta.side_a_phase = phase;
    } else if ai_faction == 2 {
        meta.side_b_doctrine = doc;
        meta.side_b_phase = phase;
    }
    for (uid, label) in task_labels {
        meta.unit_tactical_tasks.insert(uid, label.to_string());
    }
    for b in batches {
        for vo in &b.orders {
            let _ = world.apply_validated_order(vo);
        }
    }
}

/// Deploys a reserve Joint Force template onto `world` + `meta` at `(lat_deg, lon_deg)`.
pub fn deploy_reserve_unit(
    world: &mut DeterministicWorldEcs,
    meta: &mut TheaterRuntimeState,
    template_id: &str,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<u64, String> {
    let tpl = reserve_unit_templates()
        .into_iter()
        .find(|t| t.template_id == template_id)
        .ok_or_else(|| format!("Unknown reserve template `{template_id}`"))?;
    let mut id = meta.next_dynamic_id.max(10_000);
    while world.get_unit(id).is_some() {
        id = id.saturating_add(1);
    }
    meta.next_dynamic_id = id.saturating_add(1);
    let callsign = format!("{}-{}", tpl.callsign_prefix, id % 1000);
    let token = sim_invariants::UnitSpawnValidator::validate(sim_invariants::UnitSpawnSpec {
        entity_id: id,
        faction_id: tpl.faction_id,
        sidc_2525e: tpl.sidc_2525e.clone(),
        label: format!("{} {}", tpl.template_id, tpl.platform),
        lat_deg,
        lon_deg,
        alt_m: tpl.default_alt_m,
        readiness_pct: 0.98,
        cohesion_pct: 0.96,
        fuel_kg: tpl.fuel_kg,
        hull_count: tpl.hull_count,
        munition_rounds: tpl.munition_rounds,
    })
    .map_err(|e| e.to_string())?;
    world
        .spawn_validated_unit(&token, SimulationScaleTier::Operational, None)
        .map_err(|e| e.to_string())?;
    meta.unit_meta.insert(
        id,
        UnitDoctrineMeta {
            entity_id: id,
            faction_id: tpl.faction_id,
            callsign,
            branch: tpl.branch,
            platform: tpl.platform,
            domain: tpl.domain,
            max_speed_mps: tpl.max_speed_mps,
            sensor_range_km: tpl.sensor_range_km,
            primary_sku: tpl.primary_sku,
            secondary_sku: tpl.secondary_sku,
            initial_hulls: tpl.hull_count,
        },
    );
    meta.dynamic_sensors_enabled = true;
    Ok(id)
}
