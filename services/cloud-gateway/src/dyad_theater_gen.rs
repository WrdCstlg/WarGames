//! Stage 2 Dynamic Any-Dyad WGS-84 Geodesic Theater Generator (`D-026` / `GW-T11`).
//! Derives theater centers, azimuth-aligned forward staging bases, adaptive zoom, bounding boxes,
//! and Boulding (`1962`) Loss-of-Strength Gradient multipliers for any recognized state coalition.

use crate::theater_catalog::{StrategicBaseDto, TheaterDescriptorDto};
use data_ingest::FrozenForceSnapshot;
use serde::{Deserialize, Serialize};
use sim_analytics::compute_boulding_lsg_multiplier;
use sim_geodesy::{normalize_azimuth_deg, GeodesicSolver, Wgs84Coord, Wgs84GeodesicSolver};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GenerateDyadTheaterReq {
    #[serde(default)]
    pub as_of_year: Option<u16>,
    pub side_a_iso3: Vec<String>,
    pub side_b_iso3: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeneratedDyadTheaterResp {
    pub theater: TheaterDescriptorDto,
    pub frontline_side_a_iso3: String,
    pub frontline_side_b_iso3: String,
    pub geodesic_distance_km: f64,
    pub initial_azimuth_deg: f64,
    pub bbox_min_lat_lon_max_lat_lon: [f64; 4],
    pub boulding_lsg_by_iso3: BTreeMap<String, f64>,
}

fn adaptive_zoom_for_span_km(dist_km: f64) -> u8 {
    if dist_km < 350.0 {
        7
    } else if dist_km < 950.0 {
        6
    } else if dist_km < 2_300.0 {
        5
    } else if dist_km < 5_200.0 {
        4
    } else {
        3
    }
}

/// Generates a deterministic WGS-84 geodesic operational theater from any two opposing ISO-3 coalitions.
pub fn generate_dyad_theater_from_snapshot(
    snap: &FrozenForceSnapshot,
    side_a_iso3: &[String],
    side_b_iso3: &[String],
) -> Result<GeneratedDyadTheaterResp, (String, String)> {
    if side_a_iso3.is_empty() || side_b_iso3.is_empty() {
        return Err((
            "COALITION_INVALID".to_string(),
            "Both Side A and Side B require at least one ISO-3 state".to_string(),
        ));
    }
    let set_a: BTreeSet<String> = side_a_iso3.iter().map(|s| s.to_ascii_uppercase()).collect();
    let set_b: BTreeSet<String> = side_b_iso3.iter().map(|s| s.to_ascii_uppercase()).collect();
    if !set_a.is_disjoint(&set_b) {
        return Err((
            "COALITION_INVALID".to_string(),
            "Side A and Side B cannot share member states".to_string(),
        ));
    }

    let solver = Wgs84GeodesicSolver;
    let mut best_pair: Option<(String, Wgs84Coord, String, Wgs84Coord, f64, f64)> = None;
    for iso_a in &set_a {
        let Some(pa) = snap.countries.get(iso_a) else {
            return Err((
                "UNKNOWN_COUNTRY".to_string(),
                format!("Unknown ISO-3 `{iso_a}`"),
            ));
        };
        let ca = Wgs84Coord::new(pa.capital_lat_deg, pa.capital_lon_deg, 0.0)
            .map_err(|e| ("GEODESY_ERR".to_string(), e.to_string()))?;
        for iso_b in &set_b {
            let Some(pb) = snap.countries.get(iso_b) else {
                return Err((
                    "UNKNOWN_COUNTRY".to_string(),
                    format!("Unknown ISO-3 `{iso_b}`"),
                ));
            };
            let cb = Wgs84Coord::new(pb.capital_lat_deg, pb.capital_lon_deg, 0.0)
                .map_err(|e| ("GEODESY_ERR".to_string(), e.to_string()))?;
            let inv = solver.inverse_geodesic(ca, cb);
            let replace = match &best_pair {
                None => true,
                Some((_, _, _, _, best_d, _)) => inv.distance_m < *best_d,
            };
            if replace {
                best_pair = Some((
                    iso_a.clone(),
                    ca,
                    iso_b.clone(),
                    cb,
                    inv.distance_m,
                    inv.initial_azimuth_deg,
                ));
            }
        }
    }

    let (front_a, cap_a, front_b, _cap_b, dist_m, az_ab) =
        best_pair.expect("non-empty Side A and Side B");
    let half_m = (dist_m * 0.5).max(20_000.0);
    let mid = solver
        .direct_geodesic_point(cap_a, az_ab, half_m)
        .map_err(|e| ("GEODESY_ERR".to_string(), e.to_string()))?;
    let stage_off_m = (dist_m * 0.28).clamp(40_000.0, 360_000.0);
    let d_a = (half_m - stage_off_m).max(10_000.0);
    let d_b = (half_m + stage_off_m).min(dist_m.max(30_000.0));

    let base_a_main = solver
        .direct_geodesic_point(cap_a, az_ab, d_a)
        .map_err(|e| ("GEODESY_ERR".to_string(), e.to_string()))?;
    let base_a_flank = solver
        .direct_geodesic_point(base_a_main, normalize_azimuth_deg(az_ab + 90.0), 32_000.0)
        .map_err(|e| ("GEODESY_ERR".to_string(), e.to_string()))?;
    let base_b_main = solver
        .direct_geodesic_point(cap_a, az_ab, d_b)
        .map_err(|e| ("GEODESY_ERR".to_string(), e.to_string()))?;
    let base_b_flank = solver
        .direct_geodesic_point(base_b_main, normalize_azimuth_deg(az_ab + 270.0), 32_000.0)
        .map_err(|e| ("GEODESY_ERR".to_string(), e.to_string()))?;

    let clamp_lat = |v: f64| v.clamp(-80.0, 80.0);
    let center_lat = clamp_lat(mid.lat_deg);
    let center_lon = mid.lon_deg.clamp(-179.9, 179.9);
    let dist_km = dist_m / 1_000.0;
    let zoom = adaptive_zoom_for_span_km(dist_km);

    let lats = [
        center_lat,
        clamp_lat(base_a_main.lat_deg),
        clamp_lat(base_b_main.lat_deg),
    ];
    let lons = [center_lon, base_a_main.lon_deg, base_b_main.lon_deg];
    let min_lat = (lats.into_iter().fold(90.0_f64, f64::min) - 1.5).clamp(-82.0, 82.0);
    let max_lat = (lats.into_iter().fold(-90.0_f64, f64::max) + 1.5).clamp(-82.0, 82.0);
    let min_lon = (lons.into_iter().fold(180.0_f64, f64::min) - 1.5).clamp(-180.0, 180.0);
    let max_lon = (lons.into_iter().fold(-180.0_f64, f64::max) + 1.5).clamp(-180.0, 180.0);

    let th_center = Wgs84Coord::new(center_lat, center_lon, 0.0).expect("clamped center");
    let mut lsg_by_iso3 = BTreeMap::new();
    for iso in set_a.iter().chain(set_b.iter()) {
        if let Some(cp) = snap.countries.get(iso) {
            if let Ok(cap) = Wgs84Coord::new(cp.capital_lat_deg, cp.capital_lon_deg, 0.0) {
                if let Ok((_, mult)) = compute_boulding_lsg_multiplier(cap, th_center, 0.045) {
                    lsg_by_iso3.insert(iso.clone(), mult);
                }
            }
        }
    }

    let theater = TheaterDescriptorDto {
        id: format!(
            "dyad:{}_{}",
            front_a.to_ascii_lowercase(),
            front_b.to_ascii_lowercase()
        ),
        name: format!("Dynamic Corridor: {front_a} <-> {front_b}"),
        subtitle: format!(
            "WGS-84 Geodesic Theater ({dist_km:.0} km frontline span, az {az_ab:.1} deg)"
        ),
        macro_region: "Dynamic Border / Maritime Corridor".to_string(),
        center_lat,
        center_lon,
        default_zoom: zoom,
        bases: vec![
            StrategicBaseDto {
                name: format!("{front_a} Joint Staging Hub"),
                kind: "JointBase".to_string(),
                faction_id: 1,
                lat_deg: clamp_lat(base_a_main.lat_deg),
                lon_deg: base_a_main.lon_deg,
            },
            StrategicBaseDto {
                name: format!("{front_a} Forward Air/Maritime Wing"),
                kind: "AirNavalSector".to_string(),
                faction_id: 1,
                lat_deg: clamp_lat(base_a_flank.lat_deg),
                lon_deg: base_a_flank.lon_deg,
            },
            StrategicBaseDto {
                name: format!("{front_b} Joint Staging Hub"),
                kind: "JointBase".to_string(),
                faction_id: 2,
                lat_deg: clamp_lat(base_b_main.lat_deg),
                lon_deg: base_b_main.lon_deg,
            },
            StrategicBaseDto {
                name: format!("{front_b} Forward Air/Maritime Wing"),
                kind: "AirNavalSector".to_string(),
                faction_id: 2,
                lat_deg: clamp_lat(base_b_flank.lat_deg),
                lon_deg: base_b_flank.lon_deg,
            },
        ],
    };

    Ok(GeneratedDyadTheaterResp {
        theater,
        frontline_side_a_iso3: front_a,
        frontline_side_b_iso3: front_b,
        geodesic_distance_km: dist_km,
        initial_azimuth_deg: az_ab,
        bbox_min_lat_lon_max_lat_lon: [min_lat, min_lon, max_lat, max_lon],
        boulding_lsg_by_iso3: lsg_by_iso3,
    })
}
