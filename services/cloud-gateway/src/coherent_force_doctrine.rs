//! Terrain-Archetype & Periphery-Lift-Aware Force Allocation Solver (`D-031` / `GW-T18`).

use crate::security_competition::MemberTheaterRoleDto;
use data_ingest::FrozenForceSnapshot;
use polemos_schemas::{AggregateEquipmentClass, ServiceBranchKind, TheaterEngagementPosture};
use std::collections::{BTreeMap, BTreeSet};

pub fn classify_archetype(tid: &str) -> &'static str {
    const MARITIME: &str = "taiwan_strait,south_china_sea,east_china_sea,arctic_giuk,southeast_asia_mekong,caribbean_panama,southern_cone_atlantic,oceania_coral_sea";
    const LITTORAL: &str =
        "eastern_med,black_sea_pontic,persian_gulf_hormuz,horn_of_africa_bab,gulf_of_guinea";
    const MOUNTAIN: &str = "himalayan_lac,south_caucasus,northern_andes_essequibo,levant_golan";
    const EXPED: &str = "sahel_west_africa,great_lakes_central_africa,central_asia,southern_africa";
    if MARITIME.split(',').any(|x| x == tid) {
        "MARITIME_ARCHIPELAGIC"
    } else if LITTORAL.split(',').any(|x| x == tid) {
        "LITTORAL_CHOKEPOINT"
    } else if MOUNTAIN.split(',').any(|x| x == tid) {
        "MOUNTAIN_HIGH_ALTITUDE"
    } else if EXPED.split(',').any(|x| x == tid) {
        "EXPEDITIONARY_MANEUVER"
    } else {
        "CONTINENTAL_COMBINED_ARMS"
    }
}

fn base_share_for_archetype(arch: &str, eq: AggregateEquipmentClass) -> f64 {
    use AggregateEquipmentClass as E;
    match arch {
        "MARITIME_ARCHIPELAGIC" => match eq {
            E::MainBattleTank | E::SelfPropelledArtillery => 0.24,
            E::InfantryFightingVehicleApc | E::MultipleLaunchRocketSystem => 0.34,
            E::MotorizedLightInfantry => 0.52,
            E::AttackHelicopter => 0.48,
            E::StrikeBomberConventional => 0.68,
            E::FrigateCorvette | E::AttackSubmarineDiesel => 0.74,
            E::ShortMediumRangeSam | E::LongRangeSam | E::ConventionalTheaterMissileEw => 0.70,
            _ if eq.service_branch() == ServiceBranchKind::AirForce => 0.76,
            _ => 0.80,
        },
        "LITTORAL_CHOKEPOINT" => match eq.service_branch() {
            ServiceBranchKind::GroundForces => 0.46,
            ServiceBranchKind::AirForce => 0.68,
            ServiceBranchKind::NavalForces => 0.72,
            ServiceBranchKind::JointEnablers => 0.74,
        },
        "MOUNTAIN_HIGH_ALTITUDE" => match eq {
            E::MotorizedLightInfantry | E::ArmedUcavDroneWing => 0.80,
            E::SelfPropelledArtillery | E::MultipleLaunchRocketSystem | E::AttackHelicopter => 0.74,
            E::MainBattleTank | E::InfantryFightingVehicleApc => 0.34,
            _ if eq.service_branch() == ServiceBranchKind::NavalForces => 0.18,
            _ if eq.service_branch() == ServiceBranchKind::AirForce => 0.66,
            _ => 0.70,
        },
        "EXPEDITIONARY_MANEUVER" => match eq {
            E::MotorizedLightInfantry | E::ArmedUcavDroneWing | E::TankerTransportAircraft => 0.76,
            E::MainBattleTank | E::SelfPropelledArtillery => 0.36,
            _ if eq.service_branch() == ServiceBranchKind::NavalForces => 0.25,
            _ => 0.60,
        },
        _ => match eq.service_branch() {
            ServiceBranchKind::GroundForces => 0.72,
            ServiceBranchKind::AirForce => 0.68,
            ServiceBranchKind::NavalForces => 0.38,
            ServiceBranchKind::JointEnablers => 0.75,
        },
    }
}

fn ready_count(snap: &FrozenForceSnapshot, iso: &str, eq: AggregateEquipmentClass) -> f64 {
    snap.inventories
        .get(iso)
        .and_then(|inv| inv.entries.iter().find(|e| e.equipment_class == eq))
        .map_or(0.0, |e| {
            (e.inventory_count.value * e.readiness_rate.value).floor()
        })
}

pub fn solve_side_shares(
    snap: &FrozenForceSnapshot,
    members: &[String],
    fac: u16,
    roles: &[MemberTheaterRoleDto],
    posture: TheaterEngagementPosture,
    arch: &str,
) -> (
    BTreeMap<AggregateEquipmentClass, f64>,
    BTreeMap<ServiceBranchKind, f64>,
) {
    let mut map = BTreeMap::new();
    for eq in AggregateEquipmentClass::ALL {
        map.insert(eq, base_share_for_archetype(arch, eq));
    }
    let has_local = roles
        .iter()
        .any(|r| r.faction_id == fac && r.is_local_homeland);
    let dist_isos: BTreeSet<&str> = roles
        .iter()
        .filter(|r| r.faction_id == fac && !r.is_local_homeland)
        .map(|r| r.iso3.as_str())
        .collect();

    if posture == TheaterEngagementPosture::PeripheryExpeditionary && !dist_isos.is_empty() {
        map.insert(AggregateEquipmentClass::TankerTransportAircraft, 0.85);
        map.insert(AggregateEquipmentClass::AmphibiousSealiftShip, 0.85);
        map.insert(AggregateEquipmentClass::AircraftCarrier, 0.80);
        map.insert(AggregateEquipmentClass::AttackSubmarineNuclearPowered, 0.78);
        map.insert(AggregateEquipmentClass::MotorizedLightInfantry, 0.68);

        let sum_cls = |cls: AggregateEquipmentClass| -> u32 {
            members
                .iter()
                .map(|i| (ready_count(snap, i, cls) * 0.85).round() as u32)
                .sum()
        };
        let air = sum_cls(AggregateEquipmentClass::TankerTransportAircraft);
        let sea = sum_cls(AggregateEquipmentClass::AmphibiousSealiftShip);
        let lift_cap = (dist_isos.len() as u32)
            .saturating_mul(16)
            .saturating_add(air.saturating_mul(8))
            .saturating_add(sea.saturating_mul(45));
        let total_ready_heavy: f64 = dist_isos
            .iter()
            .flat_map(|iso| {
                AggregateEquipmentClass::ALL
                    .iter()
                    .filter(|c| c.is_heavy_continental_ground())
                    .map(move |&c| ready_count(snap, iso, c))
            })
            .sum();
        if total_ready_heavy > 0.0 {
            let cap_share = ((f64::from(lift_cap) * 0.90) / total_ready_heavy).clamp(0.01, 0.75);
            for &eq in AggregateEquipmentClass::ALL
                .iter()
                .filter(|c| c.is_heavy_continental_ground())
            {
                let cur = map.get(&eq).copied().unwrap_or(0.4);
                map.insert(eq, (cur.min(cap_share) * 100.0).round() / 100.0);
            }
        }
    } else if has_local {
        map.insert(AggregateEquipmentClass::LongRangeSam, 0.82);
        map.insert(AggregateEquipmentClass::ShortMediumRangeSam, 0.78);
    }

    let mut br_map = BTreeMap::new();
    for br in [
        ServiceBranchKind::GroundForces,
        ServiceBranchKind::AirForce,
        ServiceBranchKind::NavalForces,
        ServiceBranchKind::JointEnablers,
    ] {
        let vals: Vec<f64> = AggregateEquipmentClass::ALL
            .iter()
            .filter(|c| c.service_branch() == br)
            .filter_map(|c| map.get(c).copied())
            .collect();
        let mean = if vals.is_empty() {
            0.5
        } else {
            vals.iter().sum::<f64>() / vals.len() as f64
        };
        br_map.insert(br, (mean * 100.0).round() / 100.0);
    }
    (map, br_map)
}
