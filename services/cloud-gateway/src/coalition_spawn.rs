//! Conserved Multi-Country ECS Unit Spawner (`GW-T05b`).

use crate::theater_catalog::{TheaterDescriptorDto, UnitDoctrineMeta};
use indexmap::IndexMap;
use polemos_schemas::AggregateEquipmentClass;
use sim_core::{DeterministicWorldEcs, SimulationScaleTier, UnitEcsComponent, UnitInitSpec};
use sim_geodesy::Wgs84Coord;
use sim_invariants::AllocatedFrontForce;
use std::collections::BTreeMap;

fn unit_profile_for_class(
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
        | AggregateEquipmentClass::FrigateCorvette => (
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
        AggregateEquipmentClass::LongRangeSam | AggregateEquipmentClass::ShortMediumRangeSam => (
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

pub fn spawn_coalition_units(
    world: &mut DeterministicWorldEcs,
    desc: &TheaterDescriptorDto,
    allocs: &[AllocatedFrontForce],
    neutrals: &[String],
    lsg_by_iso3: &BTreeMap<String, f64>,
) -> IndexMap<u64, UnitDoctrineMeta> {
    let mut unit_meta = IndexMap::new();
    for (idx, al) in allocs.iter().filter(|a| a.allocated_units > 0).enumerate() {
        let base_anchor = desc
            .bases
            .iter()
            .find(|b| b.faction_id == al.faction_id)
            .map_or((desc.center_lat, desc.center_lon), |b| {
                (b.lat_deg, b.lon_deg)
            });
        let ring = ((idx % 7) as f64 - 3.0) * 0.16;
        let band = if al.faction_id == 1 { -0.22 } else { 0.22 } + ((idx / 7) as f64) * 0.09;
        let (branch, sidc, alt_m, speed, sensor_km, sku, r_per_h, f_per_h) =
            unit_profile_for_class(al.equipment_class, al.faction_id);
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
        unit_meta.insert(
            entity_id,
            UnitDoctrineMeta {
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
            },
        );
    }
    for (n_idx, n_iso) in neutrals.iter().enumerate() {
        let entity_id = 9_001 + (n_idx as u64);
        let pos = Wgs84Coord::new(
            (desc.center_lat + 0.35 + (n_idx as f64) * 0.1).clamp(-80.0, 80.0),
            (desc.center_lon - 0.35).clamp(-179.0, 179.0),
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
        unit_meta.insert(
            entity_id,
            UnitDoctrineMeta {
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
            },
        );
    }
    unit_meta
}
