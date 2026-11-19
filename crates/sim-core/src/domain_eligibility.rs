//! Target Domain Eligibility & Maritime Littoral Sea-Corridor Clamping (`D-027` / `D-035`).
//! Enforces physical shooter/weapon/target domain gates and prevents naval overland routing.

use crate::class_capabilities::{
    capability_profile, TargetEngagementBand, MASK_AIR_HIGH, MASK_AIR_LOW, MASK_ALL_BANDS,
    MASK_GROUND, MASK_SUBSURFACE, MASK_SURFACE_MARITIME,
};
use polemos_schemas::AggregateEquipmentClass;
use sim_geodesy::Wgs84Coord;

/// Infers a unit's physical target band from its `AggregateEquipmentClass` or SIDC/altitude fallback.
pub fn infer_unit_band(
    eq: Option<AggregateEquipmentClass>,
    sidc_2525e: &str,
    alt_m: f64,
) -> TargetEngagementBand {
    if let Some(c) = eq {
        return capability_profile(c).own_band;
    }
    let dom = sidc_2525e.get(4..6).unwrap_or("10");
    if alt_m < -5.0 || dom == "35" {
        TargetEngagementBand::Subsurface
    } else if alt_m >= 1_200.0 || (dom == "01" && alt_m >= 600.0) {
        TargetEngagementBand::AirHighFixedWing
    } else if alt_m >= 180.0 || dom == "01" {
        TargetEngagementBand::AirLowRotaryUcav
    } else if dom == "30" {
        TargetEngagementBand::SurfaceMaritime
    } else {
        TargetEngagementBand::Ground
    }
}

/// Returns the allowed `TargetEngagementBand` bitmask for a specific munition SKU and shooter band.
pub fn weapon_sku_domain_mask(sku: &str, shooter_band: TargetEngagementBand) -> u8 {
    let u = sku.to_ascii_uppercase();
    if u.contains("120MM")
        || u.contains("M829")
        || u.contains("125MM")
        || u.contains("JAVELIN")
        || u.contains("ATGM")
        || u.contains("KORNET")
    {
        MASK_GROUND | MASK_AIR_LOW
    } else if u.contains("155MM")
        || u.contains("152MM")
        || u.contains("M31")
        || u.contains("GMLRS")
        || u.contains("TORNADO")
        || u.contains("PRSM")
    {
        MASK_GROUND | MASK_SURFACE_MARITIME
    } else if u.contains("MK48") || u.contains("TORP") {
        MASK_SURFACE_MARITIME | MASK_SUBSURFACE
    } else if u.contains("LRASM")
        || u.contains("NSM")
        || u.contains("HARPOON")
        || u.contains("YJ18")
        || u.contains("KH35")
    {
        MASK_SURFACE_MARITIME | MASK_GROUND
    } else if u.contains("AIM120")
        || u.contains("R77")
        || u.contains("PL15")
        || u.contains("PAC3")
        || u.contains("48N6")
    {
        MASK_AIR_HIGH | MASK_AIR_LOW
    } else if u.contains("SM6") || u.contains("RIM174") {
        MASK_AIR_HIGH | MASK_AIR_LOW | MASK_SURFACE_MARITIME | MASK_GROUND
    } else if u.contains("JASSM")
        || u.contains("AARGM")
        || u.contains("BGM109")
        || u.contains("KH101")
    {
        if shooter_band == TargetEngagementBand::AirHighFixedWing {
            MASK_GROUND | MASK_SURFACE_MARITIME | MASK_AIR_HIGH | MASK_AIR_LOW
        } else {
            MASK_GROUND | MASK_SURFACE_MARITIME
        }
    } else {
        MASK_ALL_BANDS
    }
}

/// Checks whether a shooter unit and munition SKU can physically engage `target` across domains.
pub fn is_engagement_domain_eligible(
    shooter_eq: Option<AggregateEquipmentClass>,
    shooter_sidc: &str,
    shooter_alt_m: f64,
    target_eq: Option<AggregateEquipmentClass>,
    target_sidc: &str,
    target_alt_m: f64,
    munition_sku: &str,
) -> bool {
    let sh_band = infer_unit_band(shooter_eq, shooter_sidc, shooter_alt_m);
    let tg_band = infer_unit_band(target_eq, target_sidc, target_alt_m);
    let shooter_mask = if let Some(c) = shooter_eq {
        capability_profile(c).target_domain_mask
    } else if shooter_sidc.contains("1401") {
        MASK_AIR_HIGH | MASK_AIR_LOW | MASK_SURFACE_MARITIME
    } else {
        match sh_band {
            TargetEngagementBand::Ground | TargetEngagementBand::AirLowRotaryUcav => {
                MASK_GROUND | MASK_AIR_LOW | MASK_SURFACE_MARITIME
            }
            TargetEngagementBand::AirHighFixedWing => {
                MASK_AIR_HIGH | MASK_AIR_LOW | MASK_GROUND | MASK_SURFACE_MARITIME
            }
            TargetEngagementBand::SurfaceMaritime => MASK_ALL_BANDS,
            TargetEngagementBand::Subsurface => {
                MASK_SURFACE_MARITIME | MASK_SUBSURFACE | MASK_GROUND
            }
        }
    };
    let sku_mask = weapon_sku_domain_mask(munition_sku, sh_band);
    let bit = tg_band.bit();
    (shooter_mask & bit) != 0 && (sku_mask & bit) != 0
}

/// Returns `true` if `(lat, lon)` lies inside a continental landmass interior rather than sea water.
pub fn is_continental_landmass_interior(lat: f64, lon: f64) -> bool {
    let inland_na = (26.0..=62.0).contains(&lat) && (-123.0..=-71.5).contains(&lon);
    let inland_eu_asia = (36.0..=66.0).contains(&lat)
        && ((20.5..=30.0).contains(&lon) || (42.0..=118.0).contains(&lon));
    let inland_af = (-26.0..=30.0).contains(&lat) && (-12.0..=37.0).contains(&lon);
    let inland_sa = (-32.0..=6.0).contains(&lat) && (-74.0..=-44.0).contains(&lon);
    let inland_s_asia = (21.0..=36.0).contains(&lat) && (69.0..=86.0).contains(&lon);
    let inland_korea = (35.3..=41.5).contains(&lat) && (126.4..=128.6).contains(&lon);
    let inland_taiwan = (22.6..=25.0).contains(&lat) && (120.5..=121.6).contains(&lon);
    inland_na
        || inland_eu_asia
        || inland_af
        || inland_sa
        || inland_s_asia
        || inland_korea
        || inland_taiwan
}

/// Projects naval/subsurface coordinates off continental interiors onto the nearest littoral sea corridor.
pub fn clamp_maritime_coord_to_sea(
    candidate: Wgs84Coord,
    faction_id: u16,
    slot: usize,
) -> Wgs84Coord {
    const SEA_HUBS: &[(f64, f64)] = &[
        (55.6, 18.8),
        (43.2, -67.2),
        (65.5, -4.0),
        (43.5, 34.0),
        (34.3, 32.2),
        (37.2, 4.5),
        (14.5, 42.3),
        (25.8, 55.6),
        (23.0, 66.5),
        (14.0, 85.0),
        (15.5, 114.5),
        (24.5, 119.6),
        (28.2, 125.2),
        (36.5, 124.2),
        (38.2, 131.5),
        (17.5, -74.5),
        (-35.5, -52.0),
        (3.2, 3.5),
    ];
    let (lat, lon) = (candidate.lat_deg, candidate.lon_deg);
    if !is_continental_landmass_interior(lat, lon) {
        return candidate;
    }
    let mut best = SEA_HUBS[0];
    let mut best_d2 = f64::MAX;
    for &(slat, slon) in SEA_HUBS {
        let d2 = (lat - slat).powi(2) + (lon - slon).powi(2);
        if d2 < best_d2 {
            best_d2 = d2;
            best = (slat, slon);
        }
    }
    let side_sign = if faction_id == 1 { -1.0 } else { 1.0 };
    let spread = ((slot % 5) as f64 - 2.0) * 0.14;
    Wgs84Coord::new(
        (best.0 + side_sign * 0.28 + spread).clamp(-80.0, 80.0),
        (best.1 + side_sign * 0.35 - spread).clamp(-179.5, 179.5),
        candidate.alt_m,
    )
    .unwrap_or(candidate)
}
