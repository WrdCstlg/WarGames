//! Multi-scale WGS-84 spatial dispersion and hull-weighted centroid re-aggregation (`Ring 1B`).

use rand_chacha::ChaCha8Rng;
use rand_core::RngCore;
use sim_geodesy::{EcefVec3, GeodesicSolver, GeodesyError, Wgs84Coord, Wgs84GeodesicSolver};

fn sample_unit_f64(rng: &mut ChaCha8Rng) -> f64 {
    let bits53 = rng.next_u64() >> 11;
    (bits53 as f64) * (1.0 / ((1u64 << 53) as f64))
}

/// Disperses `sub_count` tactical sub-elements deterministically around a parent formation's
/// `centroid` on the WGS-84 ellipsoid using `ChaCha8Rng` jittered azimuth spokes.
pub fn disaggregate_positions_around_centroid(
    solver: &Wgs84GeodesicSolver,
    rng: &mut ChaCha8Rng,
    centroid: Wgs84Coord,
    sub_count: usize,
    dispersion_radius_m: f64,
) -> Result<Vec<Wgs84Coord>, GeodesyError> {
    let mut positions = Vec::with_capacity(sub_count);
    let safe_radius_m = dispersion_radius_m.max(0.0);
    if sub_count == 0 {
        return Ok(positions);
    }
    if safe_radius_m <= 1e-6 || sub_count == 1 {
        positions.resize(sub_count, centroid);
        return Ok(positions);
    }

    let sector_deg = 360.0 / (sub_count as f64);
    for idx in 0..sub_count {
        let jitter_az = (sample_unit_f64(rng) - 0.5) * 0.25 * sector_deg;
        let azimuth_deg = (idx as f64) * sector_deg + jitter_az;
        let radius_m = safe_radius_m * (0.65 + 0.35 * sample_unit_f64(rng));
        let pt = solver.direct_geodesic_point(centroid, azimuth_deg, radius_m)?;
        positions.push(pt);
    }
    Ok(positions)
}

/// Computes the hull-weighted WGS-84 geodetic centroid of surviving tactical sub-elements,
/// projecting the 3D ECEF mean onto the ellipsoid while preserving hull-weighted ellipsoidal altitude
/// so wide-area chord sag never depresses formation altitude below terrain.
pub fn hull_weighted_wgs84_centroid(
    elements: &[(Wgs84Coord, u32)],
    fallback: Wgs84Coord,
) -> Result<Wgs84Coord, GeodesyError> {
    if elements.is_empty() {
        return Ok(fallback);
    }

    let total_hulls: u64 = elements.iter().map(|(_, h)| u64::from(*h)).sum();
    let use_equal_weights = total_hulls == 0;
    let denom = if use_equal_weights {
        elements.len() as f64
    } else {
        total_hulls as f64
    };

    let mut sum_x = 0.0f64;
    let mut sum_y = 0.0f64;
    let mut sum_z = 0.0f64;
    let mut sum_alt = 0.0f64;

    for &(coord, hulls) in elements {
        let w = if use_equal_weights {
            1.0
        } else {
            f64::from(hulls)
        };
        let ecef = coord.to_ecef();
        sum_x += w * ecef.x_m;
        sum_y += w * ecef.y_m;
        sum_z += w * ecef.z_m;
        sum_alt += w * coord.alt_m;
    }

    let mean_ecef = EcefVec3 {
        x_m: sum_x / denom,
        y_m: sum_y / denom,
        z_m: sum_z / denom,
    };
    let projected = Wgs84Coord::from_ecef(mean_ecef)?;
    Wgs84Coord::new(projected.lat_deg, projected.lon_deg, sum_alt / denom)
}
