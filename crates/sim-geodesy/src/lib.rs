#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Ring 0 pure Rust WGS-84 ellipsoid and ECEF geodesy primitives.
//! Zero I/O, zero async runtime dependencies, and full `wasm32-unknown-unknown` portability.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// WGS-84 semi-major axis `a` in meters.
pub const WGS84_SEMI_MAJOR_A_M: f64 = 6_378_137.0;

/// WGS-84 flattening factor `f`.
pub const WGS84_FLATTENING_F: f64 = 1.0 / 298.257_223_563;

/// WGS-84 first eccentricity squared `e^2 = f * (2 - f)`.
pub const WGS84_ECCENTRICITY_SQ: f64 = WGS84_FLATTENING_F * (2.0 - WGS84_FLATTENING_F);

/// Errors returned when validating or transforming geographic coordinates.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum GeodesyError {
    #[error("latitude {0} degrees is outside valid WGS-84 bounds [-90.0, 90.0]")]
    LatitudeOutOfBounds(f64),
    #[error("longitude {0} degrees is outside valid WGS-84 bounds [-180.0, 180.0]")]
    LongitudeOutOfBounds(f64),
    #[error("altitude {0} meters is non-finite or below physical core limit")]
    InvalidAltitude(f64),
}

/// Canonical WGS-84 geodetic coordinate in degrees and altitude above ellipsoid in meters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Wgs84Coord {
    pub lat_deg: f64,
    pub lon_deg: f64,
    pub alt_m: f64,
}

impl Wgs84Coord {
    /// Constructs and validates a `Wgs84Coord` within strict WGS-84 bounds.
    pub fn new(lat_deg: f64, lon_deg: f64, alt_m: f64) -> Result<Self, GeodesyError> {
        if !lat_deg.is_finite() || !(-90.0..=90.0).contains(&lat_deg) {
            return Err(GeodesyError::LatitudeOutOfBounds(lat_deg));
        }
        if !lon_deg.is_finite() || !(-180.0..=180.0).contains(&lon_deg) {
            return Err(GeodesyError::LongitudeOutOfBounds(lon_deg));
        }
        if !alt_m.is_finite() || alt_m < -15_000.0 {
            return Err(GeodesyError::InvalidAltitude(alt_m));
        }
        Ok(Self {
            lat_deg,
            lon_deg,
            alt_m,
        })
    }

    /// Converts a validated WGS-84 geodetic point to Earth-Centered, Earth-Fixed (ECEF) meters.
    pub fn to_ecef(&self) -> EcefVec3 {
        let lat_rad = self.lat_deg.to_radians();
        let lon_rad = self.lon_deg.to_radians();
        let sin_lat = lat_rad.sin();
        let cos_lat = lat_rad.cos();
        let sin_lon = lon_rad.sin();
        let cos_lon = lon_rad.cos();

        let prime_vertical_n =
            WGS84_SEMI_MAJOR_A_M / (1.0 - WGS84_ECCENTRICITY_SQ * sin_lat * sin_lat).sqrt();

        let x_m = (prime_vertical_n + self.alt_m) * cos_lat * cos_lon;
        let y_m = (prime_vertical_n + self.alt_m) * cos_lat * sin_lon;
        let z_m = (prime_vertical_n * (1.0 - WGS84_ECCENTRICITY_SQ) + self.alt_m) * sin_lat;

        EcefVec3 { x_m, y_m, z_m }
    }
}

/// Earth-Centered, Earth-Fixed (ECEF) 3D Cartesian vector in meters (or velocity in m/s).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EcefVec3 {
    pub x_m: f64,
    pub y_m: f64,
    pub z_m: f64,
}

impl EcefVec3 {
    pub const ZERO: Self = Self {
        x_m: 0.0,
        y_m: 0.0,
        z_m: 0.0,
    };

    /// Computes Euclidean 3D chord distance in meters between two ECEF coordinates.
    pub fn chord_distance_m(&self, other: &Self) -> f64 {
        let dx = self.x_m - other.x_m;
        let dy = self.y_m - other.y_m;
        let dz = self.z_m - other.z_m;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

/// Trait stub for Phase 2 ellipsoid geodesic solvers (Vincenty / Karney inverse and direct problems).
pub trait GeodesicSolver {
    /// Computes the surface geodesic distance in meters along the WGS-84 ellipsoid.
    fn inverse_geodesic_distance_m(&self, origin: Wgs84Coord, destination: Wgs84Coord) -> f64;

    /// Projects a point along an initial forward azimuth (degrees) and geodesic distance (meters).
    fn direct_geodesic_point(
        &self,
        origin: Wgs84Coord,
        azimuth_deg: f64,
        distance_m: f64,
    ) -> Result<Wgs84Coord, GeodesyError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_wgs84_bounds() {
        assert!(Wgs84Coord::new(38.8977, -77.0365, 18.0).is_ok());
        assert!(Wgs84Coord::new(91.0, 0.0, 0.0).is_err());
        assert!(Wgs84Coord::new(0.0, -181.0, 0.0).is_err());
    }

    #[test]
    fn converts_equator_prime_meridian_to_ecef() {
        let pt = Wgs84Coord::new(0.0, 0.0, 0.0).expect("valid origin");
        let ecef = pt.to_ecef();
        assert!((ecef.x_m - WGS84_SEMI_MAJOR_A_M).abs() < 1e-6);
        assert!(ecef.y_m.abs() < 1e-6);
        assert!(ecef.z_m.abs() < 1e-6);
    }
}
