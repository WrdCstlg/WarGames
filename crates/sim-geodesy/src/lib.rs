#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Ring 0 pure Rust WGS-84 ellipsoid and ECEF geodesy primitives and Vincenty solvers.
//! Zero I/O, zero async runtime dependencies, and full `wasm32-unknown-unknown` portability.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// WGS-84 semi-major axis `a` in meters.
pub const WGS84_SEMI_MAJOR_A_M: f64 = 6_378_137.0;

/// WGS-84 flattening factor `f`.
pub const WGS84_FLATTENING_F: f64 = 1.0 / 298.257_223_563;

/// WGS-84 semi-minor axis `b = a * (1 - f)` in meters.
pub const WGS84_SEMI_MINOR_B_M: f64 = WGS84_SEMI_MAJOR_A_M * (1.0 - WGS84_FLATTENING_F);

/// WGS-84 first eccentricity squared `e^2 = f * (2 - f)`.
pub const WGS84_ECCENTRICITY_SQ: f64 = WGS84_FLATTENING_F * (2.0 - WGS84_FLATTENING_F);

/// WGS-84 second eccentricity squared `e'^2 = (a^2 - b^2) / b^2`.
pub const WGS84_SECOND_ECCENTRICITY_SQ: f64 = (WGS84_SEMI_MAJOR_A_M * WGS84_SEMI_MAJOR_A_M
    - WGS84_SEMI_MINOR_B_M * WGS84_SEMI_MINOR_B_M)
    / (WGS84_SEMI_MINOR_B_M * WGS84_SEMI_MINOR_B_M);

/// IUGG authalic / mean Earth radius in meters used for deterministic near-antipodal fallback.
pub const WGS84_MEAN_RADIUS_M: f64 = 6_371_008.771_415_059;

/// Errors returned when validating or transforming geographic coordinates.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum GeodesyError {
    #[error("latitude {0} degrees is outside valid WGS-84 bounds [-90.0, 90.0]")]
    LatitudeOutOfBounds(f64),
    #[error("longitude {0} degrees is outside valid WGS-84 bounds [-180.0, 180.0]")]
    LongitudeOutOfBounds(f64),
    #[error("altitude {0} meters is non-finite or below physical core limit")]
    InvalidAltitude(f64),
    #[error("geodesic distance {distance_m} m or azimuth {azimuth_deg} deg is invalid")]
    InvalidDistanceOrAzimuth { distance_m: f64, azimuth_deg: f64 },
    #[error("ECEF coordinate ({x_m}, {y_m}, {z_m}) is non-finite or degenerate near Earth center")]
    InvalidEcefCoordinate { x_m: f64, y_m: f64, z_m: f64 },
}

/// Normalizes a longitude in degrees into the canonical `[-180.0, 180.0]` interval.
pub fn normalize_lon_deg(lon_deg: f64) -> f64 {
    let mut wrapped = (lon_deg + 180.0).rem_euclid(360.0) - 180.0;
    if (wrapped + 180.0).abs() < 1e-12 && lon_deg > 0.0 {
        wrapped = 180.0;
    }
    wrapped
}

/// Normalizes a forward bearing / azimuth in degrees into `[0.0, 360.0)`.
pub fn normalize_azimuth_deg(azimuth_deg: f64) -> f64 {
    let wrapped = azimuth_deg.rem_euclid(360.0);
    if (wrapped - 360.0).abs() < 1e-12 {
        0.0
    } else {
        wrapped
    }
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

    /// Converts an ECEF 3D Cartesian coordinate back to a validated WGS-84 geodetic coordinate
    /// using 5-step Newton-Bowring refinement (sub-0.1 mm precision from sea floor to orbit).
    pub fn from_ecef(ecef: EcefVec3) -> Result<Self, GeodesyError> {
        if !ecef.x_m.is_finite() || !ecef.y_m.is_finite() || !ecef.z_m.is_finite() {
            return Err(GeodesyError::InvalidEcefCoordinate {
                x_m: ecef.x_m,
                y_m: ecef.y_m,
                z_m: ecef.z_m,
            });
        }

        let p = (ecef.x_m * ecef.x_m + ecef.y_m * ecef.y_m).sqrt();
        let r = (p * p + ecef.z_m * ecef.z_m).sqrt();
        if r < 1_000_000.0 {
            return Err(GeodesyError::InvalidEcefCoordinate {
                x_m: ecef.x_m,
                y_m: ecef.y_m,
                z_m: ecef.z_m,
            });
        }

        if p < 1e-9 {
            let lat_deg = if ecef.z_m >= 0.0 { 90.0 } else { -90.0 };
            let alt_m = ecef.z_m.abs() - WGS84_SEMI_MINOR_B_M;
            return Self::new(lat_deg, 0.0, alt_m);
        }

        let lon_rad = ecef.y_m.atan2(ecef.x_m);
        let theta = (ecef.z_m * WGS84_SEMI_MAJOR_A_M).atan2(p * WGS84_SEMI_MINOR_B_M);
        let sin_t = theta.sin();
        let cos_t = theta.cos();
        let mut lat_rad = (ecef.z_m
            + WGS84_SECOND_ECCENTRICITY_SQ * WGS84_SEMI_MINOR_B_M * sin_t * sin_t * sin_t)
            .atan2(p - WGS84_ECCENTRICITY_SQ * WGS84_SEMI_MAJOR_A_M * cos_t * cos_t * cos_t);

        for _ in 0..5 {
            let sin_lat = lat_rad.sin();
            let n = WGS84_SEMI_MAJOR_A_M / (1.0 - WGS84_ECCENTRICITY_SQ * sin_lat * sin_lat).sqrt();
            lat_rad = (ecef.z_m + WGS84_ECCENTRICITY_SQ * n * sin_lat).atan2(p);
        }

        let sin_lat = lat_rad.sin();
        let cos_lat = lat_rad.cos();
        let n = WGS84_SEMI_MAJOR_A_M / (1.0 - WGS84_ECCENTRICITY_SQ * sin_lat * sin_lat).sqrt();
        let alt_m = if cos_lat.abs() > 1e-5 {
            p / cos_lat - n
        } else {
            ecef.z_m.abs() / sin_lat.abs() - n * (1.0 - WGS84_ECCENTRICITY_SQ)
        };

        let lat_deg = lat_rad.to_degrees().clamp(-90.0, 90.0);
        let lon_deg = normalize_lon_deg(lon_rad.to_degrees());
        Self::new(lat_deg, lon_deg, alt_m)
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

/// Complete solution to the WGS-84 inverse geodesic problem between two points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct InverseGeodesicSolution {
    /// Ellipsoidal surface geodesic distance in meters.
    pub distance_m: f64,
    /// Initial forward azimuth at origin in degrees `[0.0, 360.0)` clockwise from true North.
    pub initial_azimuth_deg: f64,
    /// Final forward azimuth upon arrival at destination in degrees `[0.0, 360.0)`.
    pub final_azimuth_deg: f64,
}

/// Trait for ellipsoid geodesic solvers (Vincenty / Karney inverse and direct problems).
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

/// Production deterministic WGS-84 ellipsoid geodesic solver (Vincenty 1975 direct & inverse
/// with exact meridian-antipodal and spherical-authalic near-antipodal fallback).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Wgs84GeodesicSolver;

impl Wgs84GeodesicSolver {
    /// Computes reduced latitude `(sin U, cos U)` safely including exact geographic poles.
    fn reduced_latitude_sin_cos(lat_deg: f64) -> (f64, f64) {
        if (90.0 - lat_deg.abs()) < 1e-12 {
            (lat_deg.signum(), 0.0)
        } else {
            let tan_u = (1.0 - WGS84_FLATTENING_F) * lat_deg.to_radians().tan();
            let cos_u = 1.0 / (1.0 + tan_u * tan_u).sqrt();
            let sin_u = tan_u * cos_u;
            (sin_u, cos_u)
        }
    }

    /// Computes Vincenty series coefficients `(a_coeff, b_coeff)` from `cos_sq_alpha`.
    fn series_coefficients(cos_sq_alpha: f64) -> (f64, f64) {
        let u_sq = cos_sq_alpha * WGS84_SECOND_ECCENTRICITY_SQ;
        let a_coeff =
            1.0 + (u_sq / 16_384.0) * (4_096.0 + u_sq * (-768.0 + u_sq * (320.0 - 175.0 * u_sq)));
        let b_coeff = (u_sq / 1_024.0) * (256.0 + u_sq * (-128.0 + u_sq * (74.0 - 47.0 * u_sq)));
        (a_coeff, b_coeff)
    }

    /// Solves the full WGS-84 inverse geodesic problem returning distance and forward/final azimuths.
    pub fn inverse_geodesic(
        &self,
        origin: Wgs84Coord,
        destination: Wgs84Coord,
    ) -> InverseGeodesicSolution {
        let delta_lon_deg = normalize_lon_deg(destination.lon_deg - origin.lon_deg);
        if (origin.lat_deg - destination.lat_deg).abs() < 1e-13 && delta_lon_deg.abs() < 1e-13 {
            return InverseGeodesicSolution {
                distance_m: 0.0,
                initial_azimuth_deg: 0.0,
                final_azimuth_deg: 0.0,
            };
        }

        let (sin_u1, cos_u1) = Self::reduced_latitude_sin_cos(origin.lat_deg);
        let (sin_u2, cos_u2) = Self::reduced_latitude_sin_cos(destination.lat_deg);
        let l_rad = delta_lon_deg.to_radians();

        let mut lambda = l_rad;
        for _ in 0..200 {
            let sin_lambda = lambda.sin();
            let cos_lambda = lambda.cos();

            let term1 = cos_u2 * sin_lambda;
            let term2 = cos_u1 * sin_u2 - sin_u1 * cos_u2 * cos_lambda;
            let sin_sigma = (term1 * term1 + term2 * term2).sqrt();
            let cos_sigma = sin_u1 * sin_u2 + cos_u1 * cos_u2 * cos_lambda;

            if sin_sigma < 1e-14 {
                if cos_sigma > 0.0 {
                    return InverseGeodesicSolution {
                        distance_m: 0.0,
                        initial_azimuth_deg: 0.0,
                        final_azimuth_deg: 0.0,
                    };
                }
                // Exact meridional / polar antipodal case (`cos^2(alpha) = 1`, `sigma = pi`)
                let (a_coeff, b_coeff) = Self::series_coefficients(1.0);
                let cos_2sigma_m: f64 = 1.0;
                let delta_sigma = b_coeff
                    * 0.0
                    * (cos_2sigma_m
                        + (b_coeff / 4.0)
                            * (cos_sigma * (-1.0 + 2.0 * cos_2sigma_m * cos_2sigma_m)));
                let distance_m =
                    WGS84_SEMI_MINOR_B_M * a_coeff * (core::f64::consts::PI - delta_sigma);
                let az = if origin.lat_deg <= destination.lat_deg {
                    0.0
                } else {
                    180.0
                };
                return InverseGeodesicSolution {
                    distance_m,
                    initial_azimuth_deg: az,
                    final_azimuth_deg: normalize_azimuth_deg(az + 180.0),
                };
            }

            let sigma = sin_sigma.atan2(cos_sigma);
            let sin_alpha = (cos_u1 * cos_u2 * sin_lambda) / sin_sigma;
            let cos_sq_alpha = (1.0 - sin_alpha * sin_alpha).max(0.0);
            let cos_2sigma_m = if cos_sq_alpha > 1e-14 {
                cos_sigma - (2.0 * sin_u1 * sin_u2) / cos_sq_alpha
            } else {
                0.0
            };

            let c_factor = (WGS84_FLATTENING_F / 16.0)
                * cos_sq_alpha
                * (4.0 + WGS84_FLATTENING_F * (4.0 - 3.0 * cos_sq_alpha));
            let lambda_next = l_rad
                + (1.0 - c_factor)
                    * WGS84_FLATTENING_F
                    * sin_alpha
                    * (sigma
                        + c_factor
                            * sin_sigma
                            * (cos_2sigma_m
                                + c_factor
                                    * cos_sigma
                                    * (-1.0 + 2.0 * cos_2sigma_m * cos_2sigma_m)));

            if (lambda_next - lambda).abs() < 1e-12 {
                let (a_coeff, b_coeff) = Self::series_coefficients(cos_sq_alpha);
                let cos2_sq = cos_2sigma_m * cos_2sigma_m;
                let delta_sigma = b_coeff
                    * sin_sigma
                    * (cos_2sigma_m
                        + (b_coeff / 4.0)
                            * (cos_sigma * (-1.0 + 2.0 * cos2_sq)
                                - (b_coeff / 6.0)
                                    * cos_2sigma_m
                                    * (-3.0 + 4.0 * sin_sigma * sin_sigma)
                                    * (-3.0 + 4.0 * cos2_sq)));

                let distance_m = WGS84_SEMI_MINOR_B_M * a_coeff * (sigma - delta_sigma);
                let alpha1 = term1.atan2(term2).to_degrees();
                let alpha2 = (cos_u1 * sin_lambda)
                    .atan2(-sin_u1 * cos_u2 + cos_u1 * sin_u2 * cos_lambda)
                    .to_degrees();

                return InverseGeodesicSolution {
                    distance_m: distance_m.max(0.0),
                    initial_azimuth_deg: normalize_azimuth_deg(alpha1),
                    final_azimuth_deg: normalize_azimuth_deg(alpha2),
                };
            }

            lambda = lambda_next;
        }

        // Deterministic near-antipodal fallback via spherical normal-vector central angle
        let lat1 = origin.lat_deg.to_radians();
        let lat2 = destination.lat_deg.to_radians();
        let dlon = delta_lon_deg.to_radians();
        let y = dlon.sin() * lat2.cos();
        let x = lat1.cos() * lat2.sin() - lat1.sin() * lat2.cos() * dlon.cos();
        let central_angle = ((y * y + x * x).sqrt())
            .atan2(lat1.sin() * lat2.sin() + lat1.cos() * lat2.cos() * dlon.cos());
        let az1 = normalize_azimuth_deg(y.atan2(x).to_degrees());
        InverseGeodesicSolution {
            distance_m: central_angle * WGS84_MEAN_RADIUS_M,
            initial_azimuth_deg: az1,
            final_azimuth_deg: normalize_azimuth_deg(az1 + 180.0),
        }
    }
}

impl GeodesicSolver for Wgs84GeodesicSolver {
    fn inverse_geodesic_distance_m(&self, origin: Wgs84Coord, destination: Wgs84Coord) -> f64 {
        self.inverse_geodesic(origin, destination).distance_m
    }

    fn direct_geodesic_point(
        &self,
        origin: Wgs84Coord,
        azimuth_deg: f64,
        distance_m: f64,
    ) -> Result<Wgs84Coord, GeodesyError> {
        if !azimuth_deg.is_finite() || !distance_m.is_finite() || distance_m < 0.0 {
            return Err(GeodesyError::InvalidDistanceOrAzimuth {
                distance_m,
                azimuth_deg,
            });
        }
        if distance_m <= 1e-12 {
            return Ok(origin);
        }

        let alpha1 = normalize_azimuth_deg(azimuth_deg).to_radians();
        let sin_alpha1 = alpha1.sin();
        let cos_alpha1 = alpha1.cos();

        let (sin_u1, cos_u1) = Self::reduced_latitude_sin_cos(origin.lat_deg);
        let sigma1 = sin_u1.atan2(cos_u1 * cos_alpha1);
        let sin_alpha = cos_u1 * sin_alpha1;
        let cos_sq_alpha = (1.0 - sin_alpha * sin_alpha).max(0.0);
        let (a_coeff, b_coeff) = Self::series_coefficients(cos_sq_alpha);

        let mut sigma = distance_m / (WGS84_SEMI_MINOR_B_M * a_coeff);
        for _ in 0..200 {
            let two_sigma_m = 2.0 * sigma1 + sigma;
            let cos_2sigma_m = two_sigma_m.cos();
            let cos2_sq = cos_2sigma_m * cos_2sigma_m;
            let sin_sigma = sigma.sin();
            let cos_sigma = sigma.cos();

            let delta_sigma = b_coeff
                * sin_sigma
                * (cos_2sigma_m
                    + (b_coeff / 4.0)
                        * (cos_sigma * (-1.0 + 2.0 * cos2_sq)
                            - (b_coeff / 6.0)
                                * cos_2sigma_m
                                * (-3.0 + 4.0 * sin_sigma * sin_sigma)
                                * (-3.0 + 4.0 * cos2_sq)));

            let sigma_next = distance_m / (WGS84_SEMI_MINOR_B_M * a_coeff) + delta_sigma;
            if (sigma_next - sigma).abs() < 1e-12 {
                sigma = sigma_next;
                break;
            }
            sigma = sigma_next;
        }

        let two_sigma_m = 2.0 * sigma1 + sigma;
        let cos_2sigma_m = two_sigma_m.cos();
        let cos2_sq = cos_2sigma_m * cos_2sigma_m;
        let sin_sigma = sigma.sin();
        let cos_sigma = sigma.cos();

        let tmp = sin_u1 * sin_sigma - cos_u1 * cos_sigma * cos_alpha1;
        let lat2_rad = (sin_u1 * cos_sigma + cos_u1 * sin_sigma * cos_alpha1)
            .atan2((1.0 - WGS84_FLATTENING_F) * (sin_alpha * sin_alpha + tmp * tmp).sqrt());
        let lambda =
            (sin_sigma * sin_alpha1).atan2(cos_u1 * cos_sigma - sin_u1 * sin_sigma * cos_alpha1);
        let c_factor = (WGS84_FLATTENING_F / 16.0)
            * cos_sq_alpha
            * (4.0 + WGS84_FLATTENING_F * (4.0 - 3.0 * cos_sq_alpha));
        let l_rad = lambda
            - (1.0 - c_factor)
                * WGS84_FLATTENING_F
                * sin_alpha
                * (sigma
                    + c_factor
                        * sin_sigma
                        * (cos_2sigma_m + c_factor * cos_sigma * (-1.0 + 2.0 * cos2_sq)));

        let lat_deg = lat2_rad.to_degrees().clamp(-90.0, 90.0);
        let lon_deg = normalize_lon_deg(origin.lon_deg + l_rad.to_degrees());
        Wgs84Coord::new(lat_deg, lon_deg, origin.alt_m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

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

    #[test]
    fn wgs84_ecef_bowring_roundtrip_submillimeter_across_latitudes_and_poles() {
        let samples = [
            (0.0, 0.0, 0.0),
            (54.7104, 20.5101, 45.0),
            (-33.8688, 151.2093, 120.0),
            (89.9999, -135.0, 8_500.0),
            (90.0, 0.0, 150.0),
            (-90.0, 0.0, 2_835.0),
        ];
        for (lat, lon, alt) in samples {
            let orig = Wgs84Coord::new(lat, lon, alt).expect("valid sample");
            let recovered = Wgs84Coord::from_ecef(orig.to_ecef()).expect("recover from ECEF");
            assert!((orig.lat_deg - recovered.lat_deg).abs() < 1e-9);
            if orig.lat_deg.abs() < 89.99999 {
                assert!((orig.lon_deg - recovered.lon_deg).abs() < 1e-9);
            }
            assert!((orig.alt_m - recovered.alt_m).abs() < 1e-4);
        }
    }

    #[test]
    fn vincenty_benchmarks_flinders_peak_buninyong_and_pole_to_pole() {
        let solver = Wgs84GeodesicSolver;

        // Geoscience Australia canonical Vincenty test vector: Flinders Peak -> Buninyong (WGS-84)
        // Flinders Peak: 37 deg 57' 03.72030" S, 144 deg 25' 29.52440" E
        // Buninyong:     37 deg 39' 10.15610" S, 143 deg 55' 35.38390" E
        // Reference WGS-84 ellipsoidal distance: 54_972.271 m
        let flinders = Wgs84Coord::new(
            -(37.0 + 57.0 / 60.0 + 3.72030 / 3600.0),
            144.0 + 25.0 / 60.0 + 29.52440 / 3600.0,
            0.0,
        )
        .unwrap();
        let buninyong = Wgs84Coord::new(
            -(37.0 + 39.0 / 60.0 + 10.15610 / 3600.0),
            143.0 + 55.0 / 60.0 + 35.38390 / 3600.0,
            0.0,
        )
        .unwrap();

        let inv = solver.inverse_geodesic(flinders, buninyong);
        assert!(
            (inv.distance_m - 54_972.271).abs() < 0.005,
            "expected ~54972.271 m, got {}",
            inv.distance_m
        );

        let projected = solver
            .direct_geodesic_point(flinders, inv.initial_azimuth_deg, inv.distance_m)
            .unwrap();
        assert!((projected.lat_deg - buninyong.lat_deg).abs() < 1e-8);
        assert!((projected.lon_deg - buninyong.lon_deg).abs() < 1e-8);

        // Pole-to-pole meridian half-circumference (~20,003,931.458 m) & antipodal stability
        let north_pole = Wgs84Coord::new(90.0, 0.0, 0.0).unwrap();
        let south_pole = Wgs84Coord::new(-90.0, 0.0, 0.0).unwrap();
        let pole_dist = solver.inverse_geodesic_distance_m(north_pole, south_pole);
        assert!(
            (pole_dist - 20_003_931.458).abs() < 1.0,
            "unexpected pole-to-pole distance {pole_dist}"
        );

        // Near-antipodal equatorial pair must converge or fall back cleanly without NaN
        let eq_a = Wgs84Coord::new(0.0, 0.0, 0.0).unwrap();
        let eq_b = Wgs84Coord::new(0.001, 179.999, 0.0).unwrap();
        let anti_dist = solver.inverse_geodesic_distance_m(eq_a, eq_b);
        assert!(anti_dist.is_finite() && anti_dist > 19_900_000.0);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(500))]

        #[test]
        fn prop_direct_then_inverse_geodesic_reciprocity(
            lat in -80.0f64..80.0f64,
            lon in -179.0f64..179.0f64,
            azimuth in 0.0f64..360.0f64,
            dist_m in 1.0f64..2_500_000.0f64,
        ) {
            let solver = Wgs84GeodesicSolver;
            let origin = Wgs84Coord::new(lat, lon, 100.0).unwrap();
            let dest = solver.direct_geodesic_point(origin, azimuth, dist_m).unwrap();
            let inv = solver.inverse_geodesic(origin, dest);
            prop_assert!(
                (inv.distance_m - dist_m).abs() < 0.05,
                "reciprocity error: projected {dist_m} m, recovered {} m",
                inv.distance_m
            );
        }
    }
}
