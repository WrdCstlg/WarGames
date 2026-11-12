//! Dynamic WGS-84 radar/sonar Fog-of-War (`SL-13`), BDA telemetry feed, reserve deployment,
//! and `HtnDoctrinePlanner` conventional AI opponent engine (`D-014`).

use crate::{
    theater_catalog::UnitDoctrineMeta,
    wargame_types::{BdaEventDto, SalvoVectorDto, TheaterRuntimeState},
    weapons_catalog::reserve_unit_templates,
    PerceptualTrackInput,
};
use polemos_schemas::CbmlGeoCoord;
use rand_core::RngCore;
use sim_ai_c2::planner::{DoctrineDirective, DoctrineOrderContext, HtnDoctrinePlanner};
use sim_core::{
    DeterministicWorldEcs, EngagementTelemetryRecord, SimulationScaleTier, UnitEcsComponent,
    UnitInitSpec,
};
use sim_geodesy::{GeodesicSolver, Wgs84Coord, Wgs84GeodesicSolver};

/// Recomputes noisy sensor-derived `PerceptualTrackInput` contacts across factions using WGS-84
/// Vincenty inverse range and `ChaCha8Rng` CEP perturbation so raw enemy `f64` coordinates never leak (`SL-13`).
pub fn recompute_sensor_fow_tracks(
    world: &DeterministicWorldEcs,
    meta: &TheaterRuntimeState,
) -> Vec<PerceptualTrackInput> {
    let solver = Wgs84GeodesicSolver;
    let mut out = Vec::new();
    let tick = world.tick_index();

    for viewer_fac in [1u16, 2u16, 3u16] {
        for (&tgt_id, tgt) in world.iter_units() {
            if tgt.is_disaggregated_container()
                || tgt.hull_count() == 0
                || tgt.faction_id() == viewer_fac
                || (viewer_fac == 3 && tgt.faction_id() != 3)
            {
                continue;
            }
            let is_sub = meta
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
                let base_km = om.map_or(45.0, |m| m.sensor_range_km);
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
                let seed_key = tgt_id ^ (u64::from(viewer_fac) << 32);
                let mut rng = world.rng_hierarchy().stream_for(tick, 2, seed_key);
                let az_deg = f64::from(rng.next_u32() % 3600) * 0.1;
                let offset_m = f64::from(cep_m) * 0.62 + 145.0;
                let mut noisy_pos = solver
                    .direct_geodesic_point(tgt.position(), az_deg, offset_m)
                    .unwrap_or(tgt.position());
                noisy_pos.alt_m = (tgt.position().alt_m / 25.0).round() * 25.0 + 5.0;
                out.push(PerceptualTrackInput {
                    track_id: tgt_id,
                    observer_faction_id: viewer_fac,
                    suspected_sidc_2525e: tgt.sidc_2525e().to_string(),
                    classification_confidence: (0.94 - (ratio as f32) * 0.36).clamp(0.42, 0.95),
                    estimated_pos: noisy_pos,
                    semi_major_m: cep_m,
                    semi_minor_m: cep_m * 0.58,
                    orientation_deg: az_deg as f32,
                    estimated_vel_mps: tgt.velocity_ecef(),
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

/// Runs up to 2 conventional AI tactical directives (`HtnDoctrinePlanner` -> `ValidatedOrder`) for `ai_faction`.
pub fn enqueue_ai_opponent_orders(
    world: &mut DeterministicWorldEcs,
    meta: &mut TheaterRuntimeState,
    tracks: &[PerceptualTrackInput],
    ai_faction: u16,
) {
    let solver = Wgs84GeodesicSolver;
    let planner = HtnDoctrinePlanner::new();
    let contacts: Vec<&PerceptualTrackInput> = tracks
        .iter()
        .filter(|t| t.observer_faction_id == ai_faction)
        .collect();
    if contacts.is_empty() {
        return;
    }
    let actor_ids: Vec<u64> = world
        .iter_units()
        .filter(|(_, u)| {
            !u.is_disaggregated_container() && u.faction_id() == ai_faction && u.hull_count() > 0
        })
        .map(|(&id, _)| id)
        .collect();

    let mut issued = 0usize;
    for uid in actor_ids {
        if issued >= 2 {
            break;
        }
        let Some(u) = world.get_unit(uid) else {
            continue;
        };
        let Some(um) = meta.unit_meta.get(&uid).cloned() else {
            continue;
        };
        if um.branch == "Logistics" || um.branch == "Neutral" {
            continue;
        }
        let idx = usize::try_from(world.tick_index() + uid).unwrap_or(0) % contacts.len();
        let tgt = contacts[idx];
        let dist_m = solver.inverse_geodesic_distance_m(u.position(), tgt.estimated_pos);
        let wpn_range_m = match um.primary_sku.as_str() {
            s if s.contains("120MM") => 18_000.0,
            s if s.contains("MK48") => 55_000.0,
            s if s.contains("M31") => 92_000.0,
            _ => 210_000.0,
        };

        let directive = if u.munition_rounds() >= 4 && dist_m <= wpn_range_m {
            DoctrineDirective::FiresSalvo {
                target_track_or_node_id: tgt.track_id,
                munition_sku_id: um.primary_sku.clone(),
                salvo_count: u.munition_rounds().min(6),
                max_range_m: wpn_range_m as f32,
            }
        } else if u.pending_waypoint_count() == 0 {
            let p = u.position();
            DoctrineDirective::Maneuver {
                waypoints: vec![CbmlGeoCoord {
                    lat_deg: p.lat_deg + (tgt.estimated_pos.lat_deg - p.lat_deg) * 0.45,
                    lon_deg: p.lon_deg + (tgt.estimated_pos.lon_deg - p.lon_deg) * 0.45,
                    alt_m: p.alt_m,
                }],
                speed_limit_mps: um.max_speed_mps,
                domain: um.domain.clone(),
            }
        } else {
            continue;
        };

        let ctx = DoctrineOrderContext {
            order_id: format!("AI-{ai_faction}-{}", meta.ai_seq),
            issuer_id: format!("AI-CMD-{ai_faction}"),
            faction_id: ai_faction,
            target_unit_ids: vec![uid],
            issued_tick: world.tick_index(),
            c2_channel: "Satcom".to_string(),
        };
        meta.ai_seq = meta.ai_seq.saturating_add(1);
        if let Ok(validated) = planner.plan_directive(&ctx, &directive) {
            if world.apply_validated_order(&validated).is_ok() {
                issued += 1;
            }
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
    let adj_pos =
        Wgs84Coord::new(lat_deg, lon_deg, tpl.default_alt_m).map_err(|e| e.to_string())?;
    let id = meta.next_dynamic_id;
    meta.next_dynamic_id = meta.next_dynamic_id.saturating_add(1);
    let callsign = format!("{}-{}", tpl.callsign_prefix, id % 1000);
    world.register_unit(
        UnitEcsComponent::new(UnitInitSpec {
            entity_id: id,
            faction_id: tpl.faction_id,
            sidc_2525e: tpl.sidc_2525e,
            position: adj_pos,
            readiness_pct: 0.98,
            cohesion_pct: 0.96,
            fuel_kg: tpl.fuel_kg,
            hull_count: tpl.hull_count,
            munition_rounds: tpl.munition_rounds,
        })
        .with_scale_tier(SimulationScaleTier::Operational),
    );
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
