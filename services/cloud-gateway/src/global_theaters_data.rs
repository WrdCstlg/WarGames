//! Global 24-Region Operational Theater Catalog (`D-029` / `GW-T15`).
//! Extends the 4 original `D-014` theaters with 20 additional strategic regions covering every continent
//! and maritime chokepoint so any dyad's Core Security Competition or Periphery theater is playable.

use crate::catalog_provenance_data::ProvenancedCatalogRow;
use crate::theater_catalog::{TheaterDescriptorDto, UnitDoctrineMeta};
use indexmap::IndexMap;
use sim_core::{DeterministicWorldEcs, SimulationScaleTier, UnitEcsComponent, UnitInitSpec};
use sim_geodesy::Wgs84Coord;

const fn osint_th(raw: &'static str) -> ProvenancedCatalogRow {
    ProvenancedCatalogRow {
        provenance_status: "OSINT_GEO_CURATED",
        source_ref: "SRC-NE-110M",
        raw,
    }
}

/// Format: `id|name|subtitle|center_lat|center_lon|default_zoom|macro_region`
pub const GLOBAL_EXTRA_THEATER_ROWS: &[ProvenancedCatalogRow] = &[
    osint_th("black_sea_pontic|Black Sea & Pontic Steppe|Littoral Anti-Ship Fires, Mechanized Steppe Maneuver, Air-Defense Umbrellas & Sea-Lane Control|45.35|33.60|6|Europe & Arctic"),
    osint_th("arctic_giuk|High North, Arctic & GIUK Gap|SSN Undersea Barriers, Maritime Patrol Aviation, Long-Range Strike & Northern Fleet Approaches|66.80|-8.50|4|Europe & Arctic"),
    osint_th("western_balkans|Western Balkans & Adriatic|Mountain-Valley Mechanized Corridors, Integrated Air Defense & Adriatic Littoral Support|43.65|19.15|7|Europe & Arctic"),
    osint_th("levant_mesopotamia|Levant & Mesopotamia Corridor|High-Intensity Air Superiority, Multi-Tier Missile Defense, Armored Maneuver & Long-Range Strike|33.20|38.40|6|Middle East & North Africa"),
    osint_th("persian_gulf_hormuz|Persian Gulf & Strait of Hormuz|Chokepoint Maritime Strike, Fast-Attack Littoral Craft, Integrated SAM Belts & Tanker Escort|26.45|55.20|6|Middle East & North Africa"),
    osint_th("red_sea_horn|Red Sea, Bab el-Mandeb & Horn|Maritime Chokepoint Escort, Coastal Anti-Ship Missiles, UCAV Swarms & Expeditionary Bases|13.40|42.80|6|Middle East & North Africa"),
    osint_th("maghreb_west_med|Maghreb & Western Mediterranean|Heavy Desert-Coastal Armor, Multirole Air Wings, Diesel Submarines & Strait Approaches|34.80|-1.80|6|Middle East & North Africa"),
    osint_th("south_caucasus|South Caucasus Mountain Corridor|Armed UCAV Strike, Loitering Munitions, Precision Rocket Artillery & Mountain Infantry|40.35|46.65|7|Eurasia & South Asia"),
    osint_th("central_asia|Central Asia & Fergana-Caspian|Rapid Reaction Air-Mobile Brigades, Mechanized Valleys, Border Artillery & Regional Air Wings|41.10|69.80|6|Eurasia & South Asia"),
    osint_th("himalayan_lac|Western Himalayas & Ladakh LAC|High-Altitude Mountain Infantry, Rocket Artillery, High-Elevation Airbases & AEW&C Patrols|34.15|78.45|7|Eurasia & South Asia"),
    osint_th("south_asia_punjab|Indo-Gangetic & Kashmir-Punjab|Massed Armored Corps, Mechanized Strike Formations, Tube/Rocket Artillery & Air Superiority|31.45|74.35|6|Eurasia & South Asia"),
    osint_th("south_china_sea|South China Sea & Malacca Approaches|Carrier & Cruiser Surface Action Groups, Reef Bastions, Subsurface Patrols & Aerial Refueling|11.80|114.20|5|Indo-Pacific"),
    osint_th("east_china_sea|East China Sea & Ryukyu Arc|5th-Gen Air Superiority, Island-Chain Anti-Ship Missile Batteries, Aegis Destroyers & SSKs|27.60|126.40|6|Indo-Pacific"),
    osint_th("southeast_asia_mekong|Mainland Southeast Asia & Mekong|Jungle-Riverine Light Infantry, Mechanized Columns, Tactical Air Support & Gulf Littorals|15.60|101.20|6|Indo-Pacific"),
    osint_th("oceania_coral_sea|Coral Sea, Australasia & South Pacific|Long-Range Expeditionary Maritime-Air Power, SSN Patrols, Tanker Bridges & Amphibious Lift|-14.50|152.50|5|Indo-Pacific"),
    osint_th("nile_east_africa|Nile Basin & East African Rift|Long-Range Strike Aviation, Mechanized Brigades, Riverine Infrastructure & Air Defense|12.50|35.80|5|Sub-Saharan Africa"),
    osint_th("sahel_west_africa|Sahel & Gulf of Guinea|Motorized Light Brigades, Armed ISR/UCAV Wings, Rotary Air Mobility & Littoral Patrols|11.20|2.40|5|Sub-Saharan Africa"),
    osint_th("southern_africa|Great Lakes & Southern Africa|Air-Mobile Infantry, Mechanized Columns, Tactical Transport & Regional Air Dominance|-8.80|26.50|5|Sub-Saharan Africa"),
    osint_th("caribbean_panama|Caribbean Basin & Panama Approaches|Amphibious Expeditionary Task Groups, Maritime Interdiction, Air Superiority & Canal Defense|15.20|-75.40|5|Americas"),
    osint_th("northern_andes_essequibo|Northern Andes, Essequibo & Atlantic|Jungle/Mountain Infantry, Air-Defense Umbrellas, Riverine-Littoral Patrols & Tactical Strike|6.60|-61.80|6|Americas"),
];

/// Returns the macro-region label for any curated or dynamic theater ID.
pub fn macro_region_for_theater(theater_id: &str) -> &'static str {
    match theater_id {
        "suwalki_baltic" | "black_sea_pontic" | "arctic_giuk" | "western_balkans" => {
            "Europe & Arctic"
        }
        "eastern_med"
        | "levant_mesopotamia"
        | "persian_gulf_hormuz"
        | "red_sea_horn"
        | "maghreb_west_med" => "Middle East & North Africa",
        "south_caucasus" | "central_asia" | "himalayan_lac" | "south_asia_punjab" => {
            "Eurasia & South Asia"
        }
        "taiwan_strait"
        | "south_china_sea"
        | "east_china_sea"
        | "korean_peninsula"
        | "southeast_asia_mekong"
        | "oceania_coral_sea" => "Indo-Pacific",
        "nile_east_africa" | "sahel_west_africa" | "southern_africa" => "Sub-Saharan Africa",
        "caribbean_panama" | "northern_andes_essequibo" => "Americas",
        _ => "Dynamic Border / Maritime Corridor",
    }
}

/// Generates 4 deterministic regional staging bases (`2 Blue`, `2 Red`) around `(clat, clon)`
/// for the 20 additional regional theaters when no hand-seeded `PROVENANCED_BASE_ROWS` exist.
pub fn synthesized_bases_for_extra_theater(
    theater_id: &str,
    theater_name: &str,
    clat: f64,
    clon: f64,
) -> Vec<(String, String, u16, f64, f64)> {
    let span = match theater_id {
        "arctic_giuk" | "south_china_sea" | "oceania_coral_sea" | "caribbean_panama" => 2.2,
        "western_balkans" | "south_caucasus" | "himalayan_lac" => 0.85,
        _ => 1.35,
    };
    let short = theater_name
        .split(['&', '('])
        .next()
        .unwrap_or("Regional")
        .trim();
    vec![
        (
            format!("{short} West/South Joint Airbase"),
            "Airbase".to_string(),
            1,
            (clat - span * 0.45).clamp(-80.0, 80.0),
            (clon - span).clamp(-179.0, 179.0),
        ),
        (
            format!("{short} Blue Forward Logistics & Maritime Hub"),
            "JointBase".to_string(),
            1,
            (clat + span * 0.35).clamp(-80.0, 80.0),
            (clon - span * 0.75).clamp(-179.0, 179.0),
        ),
        (
            format!("{short} East/North Joint Airbase"),
            "Airbase".to_string(),
            2,
            (clat + span * 0.45).clamp(-80.0, 80.0),
            (clon + span).clamp(-179.0, 179.0),
        ),
        (
            format!("{short} Red Forward Command & Fires Hub"),
            "CommandHub".to_string(),
            2,
            (clat - span * 0.35).clamp(-80.0, 80.0),
            (clon + span * 0.75).clamp(-179.0, 179.0),
        ),
    ]
}

/// Seeds 8 deterministic conventional multi-domain units (`4 Blue`, `4 Red`) around `desc.bases`
/// for any of the 20 additional regional theaters when loaded standalone on `/api/v1/scenario`.
pub fn seed_extra_global_theater_units(
    desc: &TheaterDescriptorDto,
    world: &mut DeterministicWorldEcs,
    meta_out: &mut IndexMap<u64, UnitDoctrineMeta>,
) {
    let maritime = matches!(
        desc.id.as_str(),
        "black_sea_pontic"
            | "arctic_giuk"
            | "persian_gulf_hormuz"
            | "red_sea_horn"
            | "maghreb_west_med"
            | "south_china_sea"
            | "east_china_sea"
            | "oceania_coral_sea"
            | "caribbean_panama"
    );
    let base_at = |idx: usize, dlat: f64, dlon: f64| {
        desc.bases
            .get(idx)
            .map_or((desc.center_lat + dlat, desc.center_lon + dlon), |b| {
                (b.lat_deg, b.lon_deg)
            })
    };
    let b_air = base_at(0, 0.0, -1.0);
    let b_fwd = base_at(1, 0.3, -0.6);
    let r_air = base_at(2, 0.0, 1.0);
    let r_fwd = base_at(3, -0.3, 0.6);

    let specs = [
        ("101|1|AirForce|BLUE-CAP-1|Multirole Fighter Wing|10030100001101000000|Air|16|96|64000|290|260|SKU-AIM120D-AMRAAM|SKU-AGM158B-JASSM", (b_air.0 + 0.12, b_air.1 + 0.15, 8500.0)),
        ("102|1|Armor|BLUE-ARM-2|Combined-Arms Armored Brigade|10031000001205000000|Land|44|220|38000|14.5|55|SKU-120MM-APFSDS|SKU-FGM148-JAVELIN", (b_fwd.0, b_fwd.1 + 0.18, 40.0)),
        ("103|1|AirDefense|BLUE-IADS-3|Integrated Long-Range SAM Bn|10031000001401000000|Land|8|64|18000|10|290|SKU-PAC3-MSE|SKU-RIM174-SM6", (b_air.0 - 0.08, b_air.1 + 0.08, 35.0)),
        (if maritime { "104|1|Navy|BLUE-SAG-4|Multi-Mission Destroyer Group|10033000001202030000|Sea|4|64|95000|16|240|SKU-RGM84-HARPOON|SKU-RIM174-SM6" } else { "104|1|Artillery|BLUE-FIRES-4|Precision Rocket Artillery Bn|10031000001301000000|Land|18|108|24000|16|90|SKU-M31-GMLRS|SKU-155MM-EXCALIBUR" }, (b_fwd.0 - 0.18, b_fwd.1 + 0.22, if maritime { 0.0 } else { 45.0 })),
        ("201|2|AirForce|RED-CAP-1|Tactical Air Superiority Regiment|10060100001101000000|Air|16|96|62000|285|245|SKU-PL15-BVR|SKU-KH101-CONV", (r_air.0 - 0.12, r_air.1 - 0.15, 8400.0)),
        ("202|2|Armor|RED-ARM-2|Shock Mechanized & Tank Regiment|10061000001205000000|Land|48|240|39000|14|52|SKU-125MM-SBM60|SKU-152MM-KRASNOPOL", (r_fwd.0, r_fwd.1 - 0.18, 40.0)),
        ("203|2|AirDefense|RED-IADS-3|Strategic Surface-to-Air Regiment|10061000001401000000|Land|8|64|18000|10|280|SKU-48N6-SAM|SKU-PL15-BVR", (r_air.0 + 0.08, r_air.1 - 0.08, 35.0)),
        (if maritime { "204|2|Navy|RED-SAG-4|Guided-Missile Surface Flotilla|10063000001202030000|Sea|4|64|92000|15.5|220|SKU-YJ18-ASCM|SKU-48N6-SAM" } else { "204|2|Artillery|RED-FIRES-4|Heavy Multiple Rocket Brigade|10061000001301000000|Land|18|120|25000|15.5|85|SKU-300MM-TORNADO-S|SKU-152MM-KRASNOPOL" }, (r_fwd.0 + 0.18, r_fwd.1 - 0.22, if maritime { 0.0 } else { 45.0 })),
    ];

    for (raw, (lat, lon, alt)) in specs {
        let p: Vec<&str> = raw.split('|').collect();
        let eid: u64 = p[0].parse().expect("eid");
        let fac: u16 = p[1].parse().expect("fac");
        let hulls: u32 = p[7].parse().expect("hulls");
        let pos = Wgs84Coord::new(lat.clamp(-82.0, 82.0), lon.clamp(-179.5, 179.5), alt)
            .expect("clamped extra theater coordinate");
        let burn = match p[6] {
            "Air" => 4.2,
            "Land" => 2.8,
            _ => 9.5,
        };
        world.register_unit(
            UnitEcsComponent::new(UnitInitSpec {
                entity_id: eid,
                faction_id: fac,
                sidc_2525e: p[5].to_string(),
                position: pos,
                readiness_pct: 0.95,
                cohesion_pct: 0.93,
                fuel_kg: p[9].parse().expect("fuel"),
                hull_count: hulls,
                munition_rounds: p[8].parse().expect("rounds"),
            })
            .with_scale_tier(SimulationScaleTier::Operational)
            .with_fuel_burn_rate(burn),
        );
        meta_out.insert(
            eid,
            UnitDoctrineMeta {
                entity_id: eid,
                faction_id: fac,
                callsign: p[3].to_string(),
                branch: p[2].to_string(),
                platform: p[4].to_string(),
                domain: p[6].to_string(),
                max_speed_mps: p[10].parse().expect("speed"),
                sensor_range_km: p[11].parse().expect("sensor"),
                primary_sku: p[12].to_string(),
                secondary_sku: p[13].to_string(),
                initial_hulls: hulls,
            },
        );
    }
}
