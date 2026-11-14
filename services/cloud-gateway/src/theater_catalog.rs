//! Multi-theater Joint Force Order-of-Battle catalog (`D-014` / `GW-T05a` `BP` refactor).
//! Reads provenance-tracked theater, base, and unit rows from `catalog_provenance_data`.

use crate::catalog_provenance_data::{
    PROVENANCED_BASE_ROWS, PROVENANCED_LEGACY_ROWS, PROVENANCED_THEATER_ROWS, PROVENANCED_UNIT_ROWS,
};
use crate::global_theaters_data::{
    macro_region_for_theater, seed_extra_global_theater_units, synthesized_bases_for_extra_theater,
    GLOBAL_EXTRA_THEATER_ROWS,
};
use crate::weapons_catalog::register_all_conventional_weapons;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use sim_core::{DeterministicWorldEcs, SimulationScaleTier, UnitEcsComponent, UnitInitSpec};
use sim_geodesy::Wgs84Coord;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StrategicBaseDto {
    pub name: String,
    pub kind: String,
    pub faction_id: u16,
    pub lat_deg: f64,
    pub lon_deg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TheaterDescriptorDto {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    #[serde(default)]
    pub macro_region: String,
    pub center_lat: f64,
    pub center_lon: f64,
    pub default_zoom: u8,
    pub bases: Vec<StrategicBaseDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnitDoctrineMeta {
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

fn parse_unit_meta(p: &[&str]) -> UnitDoctrineMeta {
    UnitDoctrineMeta {
        entity_id: p[1].parse().expect("id"),
        faction_id: p[2].parse().expect("fac"),
        branch: p[3].to_string(),
        callsign: p[4].to_string(),
        platform: p[5].to_string(),
        domain: p[7].to_string(),
        max_speed_mps: p[15].parse().expect("speed"),
        sensor_range_km: p[16].parse().expect("sensor"),
        primary_sku: p[17].to_string(),
        secondary_sku: p[18].to_string(),
        initial_hulls: p[12].parse().expect("hulls"),
    }
}

/// Lists all 4 playable Joint Multi-Domain theaters.
pub fn list_theaters() -> Vec<TheaterDescriptorDto> {
    PROVENANCED_THEATER_ROWS
        .iter()
        .map(|entry| {
            let p: Vec<&str> = entry.raw.split('|').collect();
            let tid = p[0];
            let bases = PROVENANCED_BASE_ROWS
                .iter()
                .filter_map(|b| {
                    let bp: Vec<&str> = b.raw.split('|').collect();
                    (bp[0] == tid).then(|| StrategicBaseDto {
                        name: bp[1].to_string(),
                        kind: bp[2].to_string(),
                        faction_id: bp[3].parse().expect("fac"),
                        lat_deg: bp[4].parse().expect("lat"),
                        lon_deg: bp[5].parse().expect("lon"),
                    })
                })
                .collect();
            TheaterDescriptorDto {
                id: tid.to_string(),
                name: p[1].to_string(),
                subtitle: p[2].to_string(),
                macro_region: macro_region_for_theater(tid).to_string(),
                center_lat: p[3].parse().expect("clat"),
                center_lon: p[4].parse().expect("clon"),
                default_zoom: p[5].parse().expect("zoom"),
                bases,
            }
        })
        .collect()
}

/// Lists all 24 Global Regional Operational Theaters (`D-029` / `GW-T15`).
pub fn list_global_theaters() -> Vec<TheaterDescriptorDto> {
    let mut all = list_theaters();
    for entry in GLOBAL_EXTRA_THEATER_ROWS {
        let p: Vec<&str> = entry.raw.split('|').collect();
        let tid = p[0];
        let tname = p[1];
        let clat: f64 = p[3].parse().expect("clat");
        let clon: f64 = p[4].parse().expect("clon");
        let bases = synthesized_bases_for_extra_theater(tid, tname, clat, clon)
            .into_iter()
            .map(
                |(name, kind, faction_id, lat_deg, lon_deg)| StrategicBaseDto {
                    name,
                    kind,
                    faction_id,
                    lat_deg,
                    lon_deg,
                },
            )
            .collect();
        all.push(TheaterDescriptorDto {
            id: tid.to_string(),
            name: tname.to_string(),
            subtitle: p[2].to_string(),
            macro_region: p[6].to_string(),
            center_lat: clat,
            center_lon: clon,
            default_zoom: p[5].parse().expect("zoom"),
            bases,
        });
    }
    all
}

/// Builds a full Joint Multi-Domain Conventional scenario for `theater_id` across all 24 global theaters.
pub fn build_joint_theater(
    theater_id: &str,
) -> Option<(
    TheaterDescriptorDto,
    DeterministicWorldEcs,
    IndexMap<u64, UnitDoctrineMeta>,
)> {
    let desc = list_global_theaters()
        .into_iter()
        .find(|t| t.id == theater_id)?;
    let mut world =
        DeterministicWorldEcs::new(format!("polemos-{theater_id}"), 0x504F_4C4D_2026_0014);
    register_all_conventional_weapons(&mut world);
    let mut m = IndexMap::new();
    for entry in PROVENANCED_UNIT_ROWS {
        let p: Vec<&str> = entry.raw.split('|').collect();
        if p[0] != theater_id {
            continue;
        }
        let meta = parse_unit_meta(&p);
        let tier = match p[8] {
            "Tac" => SimulationScaleTier::Tactical,
            "Str" => SimulationScaleTier::Strategic,
            _ => SimulationScaleTier::Operational,
        };
        let pos = Wgs84Coord::new(
            p[9].parse().expect("lat"),
            p[10].parse().expect("lon"),
            p[11].parse().expect("alt"),
        )
        .expect("valid theater WGS-84 coordinate");
        let burn = match meta.domain.as_str() {
            "Air" => 4.2,
            "Land" => 2.8,
            _ => 9.5,
        };
        world.register_unit(
            UnitEcsComponent::new(UnitInitSpec {
                entity_id: meta.entity_id,
                faction_id: meta.faction_id,
                sidc_2525e: p[6].to_string(),
                position: pos,
                readiness_pct: 0.96,
                cohesion_pct: 0.94,
                fuel_kg: p[14].parse().expect("fuel"),
                hull_count: meta.initial_hulls,
                munition_rounds: p[13].parse().expect("rounds"),
            })
            .with_scale_tier(tier)
            .with_fuel_burn_rate(burn),
        );
        m.insert(meta.entity_id, meta);
    }
    if m.is_empty() {
        seed_extra_global_theater_units(&desc, &mut world, &mut m);
    }
    Some((desc, world, m))
}

/// Metadata matching the 6-unit legacy `GatewayAppState::default()` seed.
pub fn build_legacy_seed_meta() -> (TheaterDescriptorDto, IndexMap<u64, UnitDoctrineMeta>) {
    let desc = list_theaters().into_iter().next().expect("suwalki");
    let mut m = IndexMap::new();
    for entry in PROVENANCED_LEGACY_ROWS {
        let p: Vec<&str> = entry.raw.split('|').collect();
        let meta = parse_unit_meta(&p);
        m.insert(meta.entity_id, meta);
    }
    (desc, m)
}
