//! Conserved Multi-Country ECS Unit Spawner delegating to Ring 1B `sim_core` (`GW-T05b` / `GW-T10`).

use crate::theater_catalog::{TheaterDescriptorDto, UnitDoctrineMeta};
use indexmap::IndexMap;
use sim_core::{instantiate_validated_force_package, DeterministicWorldEcs};
use sim_invariants::ValidatedForcePackage;
use std::collections::BTreeMap;

pub fn spawn_coalition_units(
    world: &mut DeterministicWorldEcs,
    desc: &TheaterDescriptorDto,
    pkg: &ValidatedForcePackage,
    neutrals: &[String],
    lsg_by_iso3: &BTreeMap<String, f64>,
) -> IndexMap<u64, UnitDoctrineMeta> {
    let mut anchors = BTreeMap::new();
    for b in &desc.bases {
        anchors
            .entry(b.faction_id)
            .or_insert((b.lat_deg, b.lon_deg));
    }
    let spawned = instantiate_validated_force_package(
        world,
        pkg,
        &anchors,
        (desc.center_lat, desc.center_lon),
        neutrals,
        lsg_by_iso3,
    );
    let mut unit_meta = IndexMap::with_capacity(spawned.len());
    for doc in spawned {
        unit_meta.insert(
            doc.entity_id,
            UnitDoctrineMeta {
                entity_id: doc.entity_id,
                faction_id: doc.faction_id,
                callsign: doc.callsign,
                branch: doc.branch,
                platform: doc.platform,
                domain: doc.domain,
                max_speed_mps: doc.max_speed_mps,
                sensor_range_km: doc.sensor_range_km,
                primary_sku: doc.primary_sku,
                secondary_sku: doc.secondary_sku,
                initial_hulls: doc.initial_hulls,
            },
        );
    }
    unit_meta
}
