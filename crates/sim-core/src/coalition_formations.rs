//! Ring 1B Sealed `ValidatedForcePackage` Formation Builder & `ChaCha8Rng` Uncertainty Draws (`GW-T10`).
//! Pure deterministic Rust (`wasm32-unknown-unknown` clean); instantiates Operational and Strategic
//! ECS formations solely from a Ring 1A `ValidatedForcePackage` capability token.

use crate::{
    capability_profile, clamp_maritime_coord_to_sea, DeterministicRngHierarchy,
    DeterministicWorldEcs, SimulationScaleTier, SubsystemRngTag, UnitEcsComponent, UnitInitSpec,
};
use polemos_schemas::{AggregateEquipmentClass, SourcedValue};
use rand_core::RngCore;
use serde::{Deserialize, Serialize};
use sim_geodesy::{normalize_azimuth_deg, GeodesicSolver, Wgs84Coord, Wgs84GeodesicSolver};
use sim_invariants::ValidatedForcePackage;
use std::collections::BTreeMap;

/// Dedicated subsystem PRNG tag for coalition `SourcedValue` (`[low, value, high]`) draws.
pub const SUBSYSTEM_COALITION_UNCERTAINTY: u32 = SubsystemRngTag::CoalitionUncertainty as u32;

/// Metadata returned alongside each spawned ECS coalition formation for Ring 3 presentation/C2.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpawnedFormationDoctrine {
    pub entity_id: u64,
    pub faction_id: u16,
    pub callsign: String,
    pub branch: String,
    pub platform: String,
    pub domain: String,
    pub max_speed_mps: f32,
    pub sensor_range_km: f64,
    pub primary_sku: String,
    pub secondary_sku: String,
    pub initial_hulls: u32,
    #[serde(default)]
    pub equipment_class: Option<AggregateEquipmentClass>,
}

/// Samples a deterministic triangular variate on `[sv.low, sv.high]` with mode `sv.value`
/// using the `(master_seed, trial_index, SUBSYSTEM_COALITION_UNCERTAINTY, param_id)` stream.
pub fn sample_sourced_value_chacha8(
    master_seed: u64,
    trial_index: u64,
    param_id: u64,
    sv: &SourcedValue,
) -> f64 {
    let span = sv.high - sv.low;
    if span <= 1e-12 {
        return sv.value;
    }
    let mut rng = DeterministicRngHierarchy::new(master_seed).stream_for(
        trial_index,
        SUBSYSTEM_COALITION_UNCERTAINTY,
        param_id,
    );
    let u = (rng.next_u64() as f64) / (u64::MAX as f64);
    let mode = sv.value.clamp(sv.low, sv.high);
    let fc = ((mode - sv.low) / span).clamp(0.0, 1.0);
    let raw = if u <= fc && fc > 0.0 {
        sv.low + (u * span * (mode - sv.low)).max(0.0).sqrt()
    } else if fc < 1.0 {
        sv.high - ((1.0 - u) * span * (sv.high - mode)).max(0.0).sqrt()
    } else {
        mode
    };
    raw.clamp(sv.low, sv.high)
}

fn echeloned_spawn_coord(
    eq: AggregateEquipmentClass,
    faction_id: u16,
    slot: usize,
    base_anchor: (f64, f64),
    theater_center: (f64, f64),
    alt_m: f64,
) -> Wgs84Coord {
    use AggregateEquipmentClass as E;
    let solver = Wgs84GeodesicSolver;
    let anchor = Wgs84Coord::new(
        base_anchor.0.clamp(-80.0, 80.0),
        base_anchor.1.clamp(-179.0, 179.0),
        alt_m,
    )
    .expect("valid base anchor");
    let center = Wgs84Coord::new(
        theater_center.0.clamp(-80.0, 80.0),
        theater_center.1.clamp(-179.0, 179.0),
        alt_m,
    )
    .expect("valid theater center");
    let inv = solver.inverse_geodesic(anchor, center);
    let fwd_az = if inv.distance_m > 1_000.0 {
        inv.initial_azimuth_deg
    } else if faction_id == 1 {
        90.0
    } else {
        270.0
    };

    let depth_m: f64 = match eq {
        E::ArmedUcavDroneWing => 24_000.0,
        E::MotorizedLightInfantry => 4_000.0,
        E::InfantryFightingVehicleApc | E::MainBattleTank => 0.0,
        E::AttackHelicopter => -8_000.0,
        E::ShortMediumRangeSam => -16_000.0,
        E::SelfPropelledArtillery => -25_000.0,
        E::MultipleLaunchRocketSystem => -38_000.0,
        E::LongRangeSam | E::ConventionalTheaterMissileEw => -56_000.0,
        E::MultiroleFighter | E::StrikeBomberConventional => -78_000.0,
        E::AewAndIsrAircraft | E::TankerTransportAircraft => -115_000.0,
        E::AttackSubmarineDiesel | E::AttackSubmarineNuclearPowered => 18_000.0,
        E::FrigateCorvette | E::CruiserDestroyer => -12_000.0,
        E::AircraftCarrier => -95_000.0,
        E::AmphibiousSealiftShip => -140_000.0,
    };
    let along_az = if depth_m >= 0.0 {
        fwd_az
    } else {
        normalize_azimuth_deg(fwd_az + 180.0)
    };
    let staged = solver
        .direct_geodesic_point(anchor, along_az, depth_m.abs())
        .unwrap_or(anchor);
    let lane_idx = (slot % 7) as f64 - 3.0;
    let lat_az = if lane_idx >= 0.0 {
        normalize_azimuth_deg(fwd_az + 90.0)
    } else {
        normalize_azimuth_deg(fwd_az - 90.0)
    };
    let mut dispersed = solver
        .direct_geodesic_point(staged, lat_az, lane_idx.abs() * 11_500.0)
        .unwrap_or(staged);
    dispersed.alt_m = alt_m;

    if matches!(
        eq,
        E::AircraftCarrier
            | E::CruiserDestroyer
            | E::FrigateCorvette
            | E::AmphibiousSealiftShip
            | E::AttackSubmarineDiesel
            | E::AttackSubmarineNuclearPowered
    ) {
        dispersed = clamp_maritime_coord_to_sea(dispersed, faction_id, slot);
    }
    dispersed
}

/// Instantiates conserved `Operational` combat formations and `Strategic` neutral observer groups
/// into `DeterministicWorldEcs` exclusively from a sealed Ring 1A `ValidatedForcePackage`.
pub fn instantiate_validated_force_package(
    world: &mut DeterministicWorldEcs,
    pkg: &ValidatedForcePackage,
    faction_anchors: &BTreeMap<u16, (f64, f64)>,
    theater_center: (f64, f64),
    neutrals: &[String],
    lsg_by_iso3: &BTreeMap<String, f64>,
) -> Vec<SpawnedFormationDoctrine> {
    let mut spawned = Vec::new();
    for (idx, al) in pkg
        .allocations()
        .iter()
        .filter(|a| a.allocated_units > 0)
        .enumerate()
    {
        let base_anchor = faction_anchors
            .get(&al.faction_id)
            .copied()
            .unwrap_or(theater_center);
        let cp = capability_profile(al.equipment_class);
        let aff = if al.faction_id == 1 { "1003" } else { "1006" };
        let sidc = format!("{aff}{}", cp.sidc_suffix);
        let pos = echeloned_spawn_coord(
            al.equipment_class,
            al.faction_id,
            idx,
            base_anchor,
            theater_center,
            cp.default_alt_m,
        );
        let lsg = lsg_by_iso3.get(&al.iso3).copied().unwrap_or(0.90) as f32;
        let readiness = (0.86 + 0.12 * lsg.clamp(0.0, 1.0)).clamp(0.86, 0.99);
        let cohesion = (0.85 + 0.12 * lsg.clamp(0.0, 1.0)).clamp(0.85, 0.98);
        let hulls = al.allocated_units.max(1);
        let entity_id = 3_001_u64 + (idx as u64);
        let (pri_sku, sec_sku) = if al.faction_id == 1 {
            (cp.primary_blue_sku, cp.secondary_blue_sku)
        } else {
            (cp.primary_red_sku, cp.secondary_red_sku)
        };
        let best_sensor_km = cp
            .surface_sensor_m
            .max(cp.air_sensor_m)
            .max(cp.subsurface_sensor_m)
            / 1_000.0;
        world.register_unit(
            UnitEcsComponent::new(UnitInitSpec {
                entity_id,
                faction_id: al.faction_id,
                sidc_2525e: sidc,
                position: pos,
                readiness_pct: readiness,
                cohesion_pct: cohesion,
                fuel_kg: (hulls as f32) * cp.fuel_per_hull_kg,
                hull_count: hulls,
                munition_rounds: hulls.saturating_mul(cp.rounds_per_hull),
            })
            .with_scale_tier(SimulationScaleTier::Operational)
            .with_fuel_burn_rate(cp.fuel_burn_kg_per_km_per_hull)
            .with_equipment_class(al.equipment_class),
        );
        spawned.push(SpawnedFormationDoctrine {
            entity_id,
            faction_id: al.faction_id,
            callsign: format!(
                "{}-{}-{entity_id}",
                al.iso3,
                al.equipment_class.class_code()
            ),
            branch: cp.branch_label.to_string(),
            platform: al.platform_label.clone(),
            domain: al.equipment_class.domain_name().to_string(),
            max_speed_mps: cp.march_speed_mps,
            sensor_range_km: best_sensor_km,
            primary_sku: pri_sku.to_string(),
            secondary_sku: sec_sku.to_string(),
            initial_hulls: hulls,
            equipment_class: Some(al.equipment_class),
        });
    }

    for (n_idx, n_iso) in neutrals.iter().enumerate() {
        let entity_id = 9_001 + (n_idx as u64);
        let raw_pos = Wgs84Coord::new(
            (theater_center.0 + 0.35 + (n_idx as f64) * 0.1).clamp(-80.0, 80.0),
            (theater_center.1 - 0.35).clamp(-179.0, 179.0),
            0.0,
        )
        .expect("valid neutral coord");
        let pos = clamp_maritime_coord_to_sea(raw_pos, 3, n_idx);
        world.register_unit(
            UnitEcsComponent::new(UnitInitSpec {
                entity_id,
                faction_id: 3,
                sidc_2525e: "10043000181200000000".to_string(),
                position: pos,
                readiness_pct: 0.95,
                cohesion_pct: 0.95,
                fuel_kg: 45_000.0,
                hull_count: 4,
                munition_rounds: 0,
            })
            .with_scale_tier(SimulationScaleTier::Strategic)
            .with_tactical_task("NEUTRAL_OBSERVER"),
        );
        spawned.push(SpawnedFormationDoctrine {
            entity_id,
            faction_id: 3,
            callsign: format!("{n_iso}-NEUTRAL-OBS"),
            branch: "Neutral".to_string(),
            platform: "Neutral Observer Group".to_string(),
            domain: "MaritimeSurface".to_string(),
            max_speed_mps: 9.0,
            sensor_range_km: 55.0,
            primary_sku: "SKU-120MM-APFSDS".to_string(),
            secondary_sku: "SKU-120MM-APFSDS".to_string(),
            initial_hulls: 4,
            equipment_class: None,
        });
    }
    spawned
}
