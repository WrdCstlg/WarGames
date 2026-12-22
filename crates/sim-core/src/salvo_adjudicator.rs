//! Sub-Stepped Hughes Salvo Adjudicator with Domain & Combined-Arms Modifiers (`D-035`).

use crate::{
    canonical_f32_bits, canonical_f64_bits, class_capabilities::capability_profile,
    combined_arms::evaluate_combined_arms_salvo_modifiers,
    domain_eligibility::is_engagement_domain_eligible, resolve_tactical_salvo,
    solve_lanchester_rk4, sustainment::compute_range_pk_multiplier, DeterministicWorldEcs,
    EngagementTelemetryRecord, LanchesterEngagementInput, LanchesterEngagementResult,
    LanchesterLaw, PendingSalvoEvent, SalvoEngagementContext, SalvoWeaponProfile, SimCoreError,
    SimulationScaleTier, SubsystemRngTag,
};
use sha2::{Digest, Sha256};
use sim_geodesy::{GeodesicSolver, Wgs84GeodesicSolver};

pub(crate) fn adjudicate_substep_salvos(
    world: &mut DeterministicWorldEcs,
    solver: &Wgs84GeodesicSolver,
    sub_idx: usize,
    total_substeps: usize,
) {
    let queued = std::mem::take(&mut world.pending_salvos);
    let mut deferred: Vec<PendingSalvoEvent> = Vec::new();

    for salvo in queued {
        let Some((sh_pos, sh_rd, sh_cont, sh_eq, sh_sidc)) =
            world.units.get(&salvo.shooter_entity_id).map(|u| {
                (
                    u.position,
                    u.readiness_pct,
                    u.is_disaggregated_container,
                    u.equipment_class,
                    u.sidc_2525e.clone(),
                )
            })
        else {
            continue;
        };
        let Some((tg_fac, tg_pos, tg_hulls, tg_sup, tg_cont, tg_eq, tg_sidc)) =
            world.units.get(&salvo.target_entity_id).map(|u| {
                (
                    u.faction_id,
                    u.position,
                    u.hull_count,
                    u.suppression_pct,
                    u.is_disaggregated_container,
                    u.equipment_class,
                    u.sidc_2525e.clone(),
                )
            })
        else {
            continue;
        };
        if sh_cont || tg_cont || salvo.shooter_faction_id == tg_fac {
            continue;
        }
        if !is_engagement_domain_eligible(
            sh_eq,
            &sh_sidc,
            sh_pos.alt_m,
            tg_eq,
            &tg_sidc,
            tg_pos.alt_m,
            &salvo.munition_sku_id,
        ) {
            continue;
        }

        let base_wpn = world
            .weapon_profiles
            .get(&salvo.munition_sku_id)
            .cloned()
            .unwrap_or_else(|| SalvoWeaponProfile {
                munition_sku_id: salvo.munition_sku_id.clone(),
                max_range_m: salvo.max_range_m,
                ..SalvoWeaponProfile::default()
            });
        let mut weapon = evaluate_combined_arms_salvo_modifiers(
            &world.units,
            salvo.shooter_entity_id,
            salvo.target_entity_id,
            &base_wpn,
        );
        if salvo.max_range_m < base_wpn.max_range_m {
            weapon.max_range_m = weapon.max_range_m.min(salvo.max_range_m);
        }

        let dist_m = solver.inverse_geodesic_distance_m(sh_pos, tg_pos);
        if let Some(eq) = sh_eq {
            let cp = capability_profile(eq);
            if dist_m < cp.min_range_m {
                continue;
            }
            let r_mult =
                compute_range_pk_multiplier(dist_m, cp.effective_range_m, weapon.max_range_m);
            weapon.base_pk = (weapon.base_pk * r_mult).clamp(0.03, 0.97);
        }
        if dist_m > weapon.max_range_m && sub_idx + 1 < total_substeps {
            deferred.push(salvo);
            continue;
        }

        // Note (D-048): `tick_index * 1_000 + sub_idx` aliases `(tick 0, sub_idx 1)` with `(tick 1, sub_idx 0)`;
        // left unchanged per owner decision to keep this cleanup docs/comments-only.
        let rng_tick = if sub_idx == 0 {
            world.tick_index
        } else {
            world
                .tick_index
                .wrapping_mul(1_000)
                .wrapping_add(sub_idx as u64)
        };
        let mut rng = world.rng_hierarchy.stream_for(
            rng_tick,
            SubsystemRngTag::SalvoAdjudication as u32,
            salvo.shooter_entity_id,
        );
        let outcome = resolve_tactical_salvo(
            solver,
            &mut rng,
            SalvoEngagementContext {
                shooter_pos: sh_pos,
                shooter_readiness_pct: sh_rd,
                target_pos: tg_pos,
                target_hulls: tg_hulls,
                target_suppression_pct: tg_sup,
                salvo_fired: salvo.salvo_count,
            },
            &weapon,
        );
        let kills = outcome.kills_inflicted.min(tg_hulls);
        if let Some(target_mut) = world.units.get_mut(&salvo.target_entity_id) {
            target_mut.hull_count -= kills;
            target_mut.suppression_pct =
                (target_mut.suppression_pct + outcome.suppression_delta).clamp(0.0, 1.0);
            if tg_hulls > 0 && kills > 0 {
                let loss_ratio = (kills as f32) / (tg_hulls as f32);
                target_mut.cohesion_pct =
                    (target_mut.cohesion_pct * (1.0 - 0.5 * loss_ratio)).clamp(0.05, 1.0);
            }
        }
        world.total_hulls_destroyed = world.total_hulls_destroyed.saturating_add(kills);
        world.telemetry_buffer.push(EngagementTelemetryRecord {
            run_id: world.run_id.clone(),
            tick_index: world.tick_index,
            shooter_entity_id: salvo.shooter_entity_id,
            target_entity_id: salvo.target_entity_id,
            munition_sku_id: salvo.munition_sku_id,
            geodesic_range_m: outcome.geodesic_range_m,
            hit_probability: outcome.effective_hit_probability,
            kills_inflicted: kills,
        });
    }
    world.pending_salvos = deferred;
}

pub(crate) fn compute_world_sha256(world: &DeterministicWorldEcs) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(world.run_id.as_bytes());
    hasher.update(world.tick_index.to_le_bytes());
    if world.tick_index > 0 {
        hasher.update(canonical_f64_bits(world.sim_elapsed_seconds));
    }
    for (entity_id, unit) in &world.units {
        let tier_byte: u8 = match unit.scale_tier {
            SimulationScaleTier::Tactical => 0,
            SimulationScaleTier::Operational => 1,
            SimulationScaleTier::Strategic => 2,
        };
        hasher.update(entity_id.to_le_bytes());
        hasher.update(unit.faction_id.to_le_bytes());
        hasher.update(unit.sidc_2525e.as_bytes());
        hasher.update([tier_byte, u8::from(unit.is_disaggregated_container)]);
        hasher.update(unit.parent_formation_id.to_le_bytes());
        hasher.update(canonical_f64_bits(unit.position.lat_deg));
        hasher.update(canonical_f64_bits(unit.position.lon_deg));
        hasher.update(canonical_f64_bits(unit.position.alt_m));
        hasher.update(canonical_f64_bits(unit.velocity_ecef.x_m));
        hasher.update(canonical_f64_bits(unit.velocity_ecef.y_m));
        hasher.update(canonical_f64_bits(unit.velocity_ecef.z_m));
        hasher.update(canonical_f32_bits(unit.readiness_pct));
        hasher.update(canonical_f32_bits(unit.cohesion_pct));
        hasher.update(canonical_f32_bits(unit.suppression_pct));
        hasher.update(canonical_f64_bits(unit.fuel_kg_exact));
        hasher.update(unit.hull_count.to_le_bytes());
        hasher.update(unit.munition_rounds.to_le_bytes());
        if world.tick_index > 0 {
            hasher.update(canonical_f32_bits(unit.weapon_cooldown_remaining_s));
        }
    }
    let digest = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

pub(crate) fn adjudicate_lanchester_on_world(
    world: &mut DeterministicWorldEcs,
    blue_entity_id: u64,
    red_entity_id: u64,
    law: LanchesterLaw,
    blue_attrition_coeff_per_s: f64,
    red_attrition_coeff_per_s: f64,
    duration_s: f64,
) -> Result<LanchesterEngagementResult, SimCoreError> {
    let b = world
        .units
        .get(&blue_entity_id)
        .ok_or(SimCoreError::EntityNotFound(blue_entity_id))?;
    let r = world
        .units
        .get(&red_entity_id)
        .ok_or(SimCoreError::EntityNotFound(red_entity_id))?;
    if b.is_disaggregated_container {
        return Err(SimCoreError::InactiveDisaggregatedContainer(blue_entity_id));
    }
    if r.is_disaggregated_container {
        return Err(SimCoreError::InactiveDisaggregatedContainer(red_entity_id));
    }
    if blue_entity_id == red_entity_id || b.faction_id == r.faction_id {
        return Err(SimCoreError::SameFactionEngagement {
            blue_id: blue_entity_id,
            red_id: red_entity_id,
        });
    }
    let (blue_hulls, blue_pos, blue_coh) = (b.hull_count, b.position, b.cohesion_pct);
    let (red_hulls, red_pos, red_coh) = (r.hull_count, r.position, r.cohesion_pct);
    let result = solve_lanchester_rk4(LanchesterEngagementInput {
        law,
        blue_initial_hulls: blue_hulls,
        red_initial_hulls: red_hulls,
        blue_attrition_coeff_per_s,
        red_attrition_coeff_per_s,
        blue_cohesion_pct: blue_coh,
        red_cohesion_pct: red_coh,
        duration_s,
    });
    world.units.get_mut(&blue_entity_id).unwrap().hull_count = result.blue_surviving_hulls;
    world.units.get_mut(&red_entity_id).unwrap().hull_count = result.red_surviving_hulls;
    world.total_hulls_destroyed = world
        .total_hulls_destroyed
        .saturating_add(result.blue_hulls_lost)
        .saturating_add(result.red_hulls_lost);
    let range_m = Wgs84GeodesicSolver.inverse_geodesic_distance_m(blue_pos, red_pos);
    let law_sku = match law {
        LanchesterLaw::AimedSquare => "LANCHESTER-AIMED-SQUARE",
        LanchesterLaw::AreaLinear => "LANCHESTER-AREA-LINEAR",
    };
    for (sh_id, tg_id, lost, init_h) in [
        (
            blue_entity_id,
            red_entity_id,
            result.red_hulls_lost,
            red_hulls,
        ),
        (
            red_entity_id,
            blue_entity_id,
            result.blue_hulls_lost,
            blue_hulls,
        ),
    ] {
        world.telemetry_buffer.push(EngagementTelemetryRecord {
            run_id: world.run_id.clone(),
            tick_index: world.tick_index,
            shooter_entity_id: sh_id,
            target_entity_id: tg_id,
            munition_sku_id: law_sku.to_string(),
            geodesic_range_m: range_m,
            hit_probability: if init_h > 0 {
                (lost as f32) / (init_h as f32)
            } else {
                0.0
            },
            kills_inflicted: lost,
        });
    }
    Ok(result)
}
