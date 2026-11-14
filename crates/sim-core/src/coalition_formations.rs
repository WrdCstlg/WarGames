//! Ring 1B Sealed `ValidatedForcePackage` Formation Builder & `ChaCha8Rng` Uncertainty Draws (`GW-T10`).
//! Pure deterministic Rust (`wasm32-unknown-unknown` clean); instantiates Operational and Strategic
//! ECS formations solely from a Ring 1A `ValidatedForcePackage` capability token.

use crate::{
    DeterministicRngHierarchy, DeterministicWorldEcs, SimulationScaleTier, SubsystemRngTag,
    UnitEcsComponent, UnitInitSpec,
};
use polemos_schemas::{AggregateEquipmentClass, SourcedValue};
use rand_core::RngCore;
use serde::{Deserialize, Serialize};
use sim_geodesy::Wgs84Coord;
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

fn formation_profile_for_class(
    eq: AggregateEquipmentClass,
    faction_id: u16,
) -> (&'static str, String, f64, f32, f64, &'static str, u32, f32) {
    let aff = if faction_id == 1 { "1003" } else { "1006" };
    let air_sku = if faction_id == 1 {
        "SKU-AIM120D"
    } else {
        "SKU-R77-1"
    };
    let nav_sku = if faction_id == 1 {
        "SKU-RGM184-NSM"
    } else {
        "SKU-KH35U-CONV"
    };
    let arty_sku = if faction_id == 1 {
        "SKU-M31-GMLRS"
    } else {
        "SKU-152MM-KRASNOPOL"
    };
    match eq {
        AggregateEquipmentClass::MultiroleFighter
        | AggregateEquipmentClass::StrikeBomberConventional
        | AggregateEquipmentClass::ArmedUcavDroneWing
        | AggregateEquipmentClass::AewAndIsrAircraft
        | AggregateEquipmentClass::TankerTransportAircraft => (
            "AirForce",
            format!("{aff}0100151101000000"),
            8_800.0,
            280.0,
            225.0,
            air_sku,
            6,
            4_000.0,
        ),
        AggregateEquipmentClass::AircraftCarrier
        | AggregateEquipmentClass::CruiserDestroyer
        | AggregateEquipmentClass::FrigateCorvette
        | AggregateEquipmentClass::AmphibiousSealiftShip => (
            "Navy",
            format!("{aff}3000151202000000"),
            0.0,
            15.0,
            260.0,
            nav_sku,
            48,
            60_000.0,
        ),
        AggregateEquipmentClass::AttackSubmarineDiesel
        | AggregateEquipmentClass::AttackSubmarineNuclearPowered => (
            "Subsurface",
            format!("{aff}3500141101000000"),
            -95.0,
            12.0,
            110.0,
            "SKU-MK48-ADCAP",
            24,
            28_000.0,
        ),
        AggregateEquipmentClass::LongRangeSam
        | AggregateEquipmentClass::ShortMediumRangeSam
        | AggregateEquipmentClass::ConventionalTheaterMissileEw => (
            "AirDefense",
            format!("{aff}1000161401000000"),
            90.0,
            10.0,
            230.0,
            "SKU-SM6-DUAL2",
            24,
            4_200.0,
        ),
        AggregateEquipmentClass::SelfPropelledArtillery
        | AggregateEquipmentClass::MultipleLaunchRocketSystem => (
            "Artillery",
            format!("{aff}1000161301000000"),
            95.0,
            14.0,
            65.0,
            arty_sku,
            24,
            2_400.0,
        ),
        AggregateEquipmentClass::MainBattleTank => (
            "Armor",
            format!("{aff}1000161211000000"),
            110.0,
            14.5,
            38.0,
            "SKU-120MM-APFSDS",
            36,
            1_400.0,
        ),
        AggregateEquipmentClass::InfantryFightingVehicleApc
        | AggregateEquipmentClass::MotorizedLightInfantry
        | AggregateEquipmentClass::AttackHelicopter => (
            "Infantry",
            format!("{aff}1000181210000000"),
            85.0,
            16.0,
            42.0,
            "SKU-120MM-APFSDS",
            30,
            1_100.0,
        ),
    }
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
        let ring = ((idx % 7) as f64 - 3.0) * 0.16;
        let band = if al.faction_id == 1 { -0.22 } else { 0.22 } + ((idx / 7) as f64) * 0.09;
        let (branch, sidc, alt_m, speed, sensor_km, sku, r_per_h, f_per_h) =
            formation_profile_for_class(al.equipment_class, al.faction_id);
        let lat = (base_anchor.0 + ring).clamp(-80.0, 80.0);
        let lon = (base_anchor.1 + band).clamp(-179.0, 179.0);
        let pos = Wgs84Coord::new(lat, lon, alt_m).expect("valid coalition spawn coord");
        let lsg = lsg_by_iso3.get(&al.iso3).copied().unwrap_or(0.85) as f32;
        let hulls = al.allocated_units.clamp(1, 500);
        let entity_id = 3_001_u64 + (idx as u64);
        world.register_unit(
            UnitEcsComponent::new(UnitInitSpec {
                entity_id,
                faction_id: al.faction_id,
                sidc_2525e: sidc,
                position: pos,
                readiness_pct: (0.94 * lsg).clamp(0.35, 0.99),
                cohesion_pct: (0.92 * lsg).clamp(0.40, 0.98),
                fuel_kg: (hulls as f32) * f_per_h,
                hull_count: hulls,
                munition_rounds: hulls.saturating_mul(r_per_h),
            })
            .with_scale_tier(SimulationScaleTier::Operational),
        );
        spawned.push(SpawnedFormationDoctrine {
            entity_id,
            faction_id: al.faction_id,
            callsign: format!(
                "{}-{}-{entity_id}",
                al.iso3,
                al.equipment_class.class_code()
            ),
            branch: branch.to_string(),
            platform: al.platform_label.clone(),
            domain: al.equipment_class.domain_name().to_string(),
            max_speed_mps: speed,
            sensor_range_km: sensor_km,
            primary_sku: sku.to_string(),
            secondary_sku: sku.to_string(),
            initial_hulls: hulls,
        });
    }

    for (n_idx, n_iso) in neutrals.iter().enumerate() {
        let entity_id = 9_001 + (n_idx as u64);
        let pos = Wgs84Coord::new(
            (theater_center.0 + 0.35 + (n_idx as f64) * 0.1).clamp(-80.0, 80.0),
            (theater_center.1 - 0.35).clamp(-179.0, 179.0),
            0.0,
        )
        .expect("valid neutral coord");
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
            .with_scale_tier(SimulationScaleTier::Strategic),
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
        });
    }
    spawned
}
