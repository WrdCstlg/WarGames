//! Strict `SL-13` Perceptual Fog-of-War Guard Helpers (`RM-T01` / `D-045`).
//! Centralizes opaque sensor track ID derivation, coarse track SIDCs, noisy track velocities,
//! role-scoped ledger/BDA/salvo redaction, adaptive `dt_s` track isolation, and order-oracle protection.

use crate::{
    coalition_types::{AssumptionLedgerEntry, CoalitionRunRecord},
    wargame_types::{BdaEventDto, SalvoVectorDto},
    PerceptualTrackInput, SessionRole,
};
use polemos_schemas::{CbmlOrderEnvelope, CbmlOrderPayload};
use sim_core::DeterministicWorldEcs;
use sim_geodesy::{EcefVec3, GeodesicSolver, Wgs84GeodesicSolver};

fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn fnv1a_str(s: &str) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325_u64;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01B3);
    }
    h
}

/// Derives an opaque, deterministic, per-observer sensor track ID in `9_000_000..98_999_999` (`OBS-20-5`).
pub fn opaque_sensor_track_id(
    run_id: &str,
    master_seed: u64,
    observer_fac: u16,
    entity_id: u64,
) -> u64 {
    let key = fnv1a_str(run_id)
        ^ master_seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (u64::from(observer_fac) << 40)
        ^ 0xD1B5_4A32_D192_ED03;
    9_000_000 + (mix64(key ^ entity_id) % 90_000_000)
}

/// Resolves an opaque `track_id` (or detected legacy ID) back to a live enemy entity ID ONLY if held in `tracks`.
pub fn resolve_held_track_entity_id(
    world: &DeterministicWorldEcs,
    tracks: &[PerceptualTrackInput],
    observer_fac: u16,
    requested_id: u64,
) -> Option<u64> {
    let seed = world.rng_hierarchy().master_seed();
    let rid = world.run_id();
    for trk in tracks
        .iter()
        .filter(|t| t.observer_faction_id == observer_fac)
    {
        if trk.track_id == requested_id {
            if let Some(uid) = resolve_track_entity_id_in_world(world, observer_fac, trk.track_id) {
                return Some(uid);
            }
        }
    }
    // Permit legacy/node ID only when an active observer track covers that unit (`api::tests`, `wargame_campaign_e2e`).
    if let Some(u) = world
        .get_unit(requested_id)
        .filter(|u| !u.is_disaggregated_container() && u.faction_id() != observer_fac)
    {
        let mapped = opaque_sensor_track_id(rid, seed, observer_fac, requested_id);
        let solver = Wgs84GeodesicSolver;
        let covered = tracks
            .iter()
            .filter(|t| t.observer_faction_id == observer_fac)
            .any(|t| {
                t.track_id == mapped
                    || solver.inverse_geodesic_distance_m(t.estimated_pos, u.position())
                        <= f64::from(t.semi_major_m).max(1_000.0)
            });
        if covered {
            return Some(requested_id);
        }
    }
    None
}

/// Resolves a single server-side `track_id` inside `doctrine_bridge` back to its underlying `entity_id`.
pub fn resolve_track_entity_id_in_world(
    world: &DeterministicWorldEcs,
    observer_fac: u16,
    track_id: u64,
) -> Option<u64> {
    if world.get_unit(track_id).is_some() {
        return Some(track_id);
    }
    let seed = world.rng_hierarchy().master_seed();
    let rid = world.run_id();
    for (&uid, u) in world.iter_units() {
        if !u.is_disaggregated_container()
            && u.faction_id() != observer_fac
            && opaque_sensor_track_id(rid, seed, observer_fac, uid) == track_id
        {
            return Some(uid);
        }
    }
    None
}

/// Coarsens a truth 2525E SIDC into a generic Suspect (`05`) domain track symbol (`OBS-20-5`).
pub fn coarse_hostile_track_sidc(truth_sidc: &str, alt_m: f64, modality_mask: u32) -> String {
    let dom = truth_sidc.get(4..6).unwrap_or("10");
    if alt_m < -5.0 || dom == "35" {
        "10053500001100000000".to_string()
    } else if dom == "01" || alt_m >= 180.0 {
        "10050100001100000000".to_string()
    } else if dom == "30" {
        "10053000001100000000".to_string()
    } else if truth_sidc.contains("1401") && (modality_mask & 4) != 0 {
        "10051000001401000000".to_string()
    } else {
        "10051000001100000000".to_string()
    }
}

/// Perturbs and quantizes ECEF velocity so tracks never copy exact `tgt.velocity_ecef()` (`OBS-20-5`).
pub fn noisy_track_velocity(vel: EcefVec3, noise_bits: u32, cep_m: f32) -> EcefVec3 {
    let mag_sq = vel.x_m * vel.x_m + vel.y_m * vel.y_m + vel.z_m * vel.z_m;
    if mag_sq < 4.0 {
        return EcefVec3::ZERO;
    }
    let scale = f64::from(cep_m).clamp(50.0, 1_200.0) * 0.012;
    let dx = ((f64::from(noise_bits & 0xFF) / 127.5) - 1.0) * scale;
    let dy = ((f64::from((noise_bits >> 8) & 0xFF) / 127.5) - 1.0) * scale;
    let dz = ((f64::from((noise_bits >> 16) & 0xFF) / 127.5) - 1.0) * scale;
    let q = |v: f64| (v / 5.0).round() * 5.0;
    EcefVec3 {
        x_m: q(vel.x_m + dx),
        y_m: q(vel.y_m + dy),
        z_m: q(vel.z_m + dz),
    }
}

/// Filters the Assumption Ledger strictly by `SessionRole` (`OBS-20-2`).
pub fn filter_ledger_for_role(
    entries: &[AssumptionLedgerEntry],
    role: SessionRole,
) -> Vec<AssumptionLedgerEntry> {
    if role.is_white_cell() {
        return entries.to_vec();
    }
    if role == SessionRole::GreenNeutral {
        return Vec::new();
    }
    let role_name = format!("{role:?}");
    entries
        .iter()
        .filter(|e| e.actor_role == role_name)
        .cloned()
        .collect()
}

/// Redacts opposing IDs, callsigns, and exact target coordinates in COP BDA & salvos (`OBS-20-7`).
pub fn redact_bda_and_salvos_for_role(
    meta_bda: impl Iterator<Item = BdaEventDto>,
    meta_salvos: impl Iterator<Item = SalvoVectorDto>,
    role: SessionRole,
) -> (Vec<BdaEventDto>, Vec<SalvoVectorDto>) {
    if role.is_white_cell() {
        return (meta_bda.collect(), meta_salvos.collect());
    }
    if role == SessionRole::GreenNeutral {
        return (Vec::new(), Vec::new());
    }
    let viewer = role.viewer_faction_id();
    let bda = meta_bda
        .filter(|e| e.shooter_faction == viewer || e.target_faction == viewer)
        .map(|mut e| {
            if e.shooter_faction != viewer {
                e.shooter_id = 0;
                e.shooter_callsign = "HOSTILE-CONTACT".to_string();
            }
            if e.target_faction != viewer {
                e.target_id = 0;
                e.target_callsign = "HOSTILE-CONTACT".to_string();
            }
            e
        })
        .collect();
    let salvos = meta_salvos
        .filter(|s| s.shooter_faction == viewer)
        .map(|mut s| {
            s.to_lat = (s.to_lat * 50.0).round() / 50.0;
            s.to_lon = (s.to_lon * 50.0).round() / 50.0;
            s
        })
        .collect();
    (bda, salvos)
}

/// Computes `auto_adaptive` step `dt_s` for a faction strictly from own units and visible sensor tracks (`OBS-20-7`).
pub fn recommend_adaptive_dt_for_role(
    world: &DeterministicWorldEcs,
    tracks: &[PerceptualTrackInput],
    role: SessionRole,
) -> f64 {
    if role.is_white_cell() {
        return world.recommend_adaptive_dt_s();
    }
    let viewer = role.viewer_faction_id();
    let solver = Wgs84GeodesicSolver;
    let mut min_surface_m = f64::MAX;
    let mut min_any_m = f64::MAX;
    for (_, u) in world.iter_units() {
        if u.is_disaggregated_container() || u.hull_count() == 0 || u.faction_id() != viewer {
            continue;
        }
        for t in tracks.iter().filter(|t| t.observer_faction_id == viewer) {
            let d = solver.inverse_geodesic_distance_m(u.position(), t.estimated_pos);
            min_any_m = min_any_m.min(d);
            if u.position().alt_m <= 500.0 && t.estimated_pos.alt_m <= 500.0 {
                min_surface_m = min_surface_m.min(d);
            }
        }
    }
    if min_surface_m <= 42_000.0 {
        30.0
    } else if min_any_m <= 280_000.0 {
        300.0
    } else {
        1_800.0
    }
}

/// Rewrites track-targeted orders for faction roles and blocks unit/target existence oracles (`OBS-20-5`).
pub fn authorize_and_resolve_role_order(
    world: &DeterministicWorldEcs,
    tracks: &[PerceptualTrackInput],
    role: SessionRole,
    mut env: CbmlOrderEnvelope,
) -> Result<String, &'static str> {
    if role.is_white_cell() {
        return serde_json::to_string(&env).map_err(|_| "Invalid order envelope");
    }
    let viewer = role.viewer_faction_id();
    for &uid in &env.target_unit_ids {
        let Some(u) = world.get_unit(uid) else {
            return Err("Invalid or unauthorized command unit");
        };
        if u.faction_id() != viewer || u.is_disaggregated_container() {
            return Err("Invalid or unauthorized command unit");
        }
    }
    match &mut env.payload {
        CbmlOrderPayload::EngageOrder {
            target_track_or_node_id,
            ..
        }
        | CbmlOrderPayload::StrikePackageOrder {
            target_track_or_node_id,
            ..
        } => {
            let Some(resolved) =
                resolve_held_track_entity_id(world, tracks, viewer, *target_track_or_node_id)
            else {
                return Err("Target track is not currently held by friendly sensors");
            };
            *target_track_or_node_id = resolved;
        }
        _ => {}
    }
    serde_json::to_string(&env).map_err(|_| "Invalid order envelope")
}

/// Validates, authorizes, resolves sensor tracks, and applies an order to `world` with sanitized errors (`OBS-20-5`).
pub fn apply_role_scoped_order(
    world: &mut DeterministicWorldEcs,
    tracks: &[PerceptualTrackInput],
    role: SessionRole,
    validated: sim_invariants::ValidatedOrder,
) -> Result<(), &'static str> {
    if role.is_white_cell() {
        return world
            .apply_validated_order(&validated)
            .map_err(|_| "White-Cell order rejected by ECS invariant");
    }
    let rewritten =
        authorize_and_resolve_role_order(world, tracks, role, validated.envelope().clone())?;
    let reval = sim_invariants::OrderValidator::validate_json(&rewritten)
        .map_err(|_| "Order conflict under fog of war")?;
    world
        .apply_validated_order(&reval)
        .map_err(|_| "Order rejected due to magazine, cooldown, or target-domain constraint")
}

/// Counts explicit `MODEL_PRIOR` parameters participating in a coalition run (`OBS-20-13`).
pub fn count_run_model_priors(rec: &CoalitionRunRecord) -> usize {
    let member_priors: usize = rec.scenario.sides.iter().map(|s| s.members.len()).sum();
    let weapon_priors: usize = 15;
    member_priors.saturating_add(weapon_priors)
}
