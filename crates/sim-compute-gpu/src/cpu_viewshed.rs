//! Deterministic CPU reference viewshed and radial LOS solver over WGS-84 geodesics.
//! Applies standard `4/3` effective Earth-radius curvature + atmospheric refraction drop
//! and monotonic horizon elevation-angle occlusion.

use crate::dem::ElevationDemGrid;
use crate::{GpuComputeError, ViewshedComputeEngine, ViewshedDispatchRequest, ViewshedMaskResult};
use serde::{Deserialize, Serialize};
use sim_geodesy::{GeodesicSolver, Wgs84Coord, Wgs84GeodesicSolver, WGS84_MEAN_RADIUS_M};

/// Standard radio/optical tropospheric refraction factor (`k = 4/3`).
pub const STANDARD_REFRACTION_K_FACTOR: f64 = 4.0 / 3.0;
/// Effective `4/3` Earth radius in meters (`(4/3) * WGS84_MEAN_RADIUS_M`).
pub const EFFECTIVE_EARTH_RADIUS_M: f64 = STANDARD_REFRACTION_K_FACTOR * WGS84_MEAN_RADIUS_M;
/// Fail-closed upper bound on radial polar cell count per single viewshed dispatch (`4096 x 4096`).
pub const MAX_DISPATCH_CELLS: u64 = 16_777_216;

fn invalid_param(msg: impl Into<String>) -> GpuComputeError {
    GpuComputeError::InvalidDispatchParameters(msg.into())
}

/// Computes combined Earth-curvature and `4/3` atmospheric refraction drop in meters:
/// `drop_m = (d^2) / (2 * (4/3) * R_earth)`.
pub fn earth_curvature_refraction_drop_m(distance_m: f64) -> f64 {
    (distance_m * distance_m) / (2.0 * EFFECTIVE_EARTH_RADIUS_M)
}

/// Computes the analytical `4/3`-Earth smooth-sphere horizon distance in meters for an observer
/// at `observer_height_m` above sea level: `sqrt(2 * (4/3) * R_earth * h)`.
pub fn smooth_sphere_horizon_distance_m(observer_height_m: f64) -> f64 {
    if !observer_height_m.is_finite() || observer_height_m <= 0.0 {
        0.0
    } else {
        (2.0 * EFFECTIVE_EARTH_RADIUS_M * observer_height_m).sqrt()
    }
}

/// Per-bin diagnostic sample along a single radial line-of-sight azimuth ray.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RaySampleVisibility {
    pub bin_index: u32,
    pub distance_m: f64,
    pub coord: Wgs84Coord,
    pub terrain_elevation_m: f64,
    pub curvature_drop_m: f64,
    pub elevation_angle_rad: f64,
    pub horizon_angle_rad: f64,
    pub visible: bool,
}

/// Full radial polar viewshed evaluation combining `ViewshedMaskResult` summary statistics
/// with a packed cell visibility bitmask (`az_idx * range_bins + bin_idx`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewshedGridEvaluation {
    pub summary: ViewshedMaskResult,
    pub azimuth_samples: u32,
    pub range_bins: u32,
    pub max_radius_m: f32,
    pub visibility_bitmask: Vec<u32>,
}

impl ViewshedGridEvaluation {
    /// Queries whether cell `(az_idx, bin_idx)` is visible (`true`) or occluded (`false`).
    pub fn is_cell_visible(&self, az_idx: u32, bin_idx: u32) -> bool {
        if az_idx >= self.azimuth_samples || bin_idx >= self.range_bins {
            return false;
        }
        let Some(idx) = az_idx
            .checked_mul(self.range_bins)
            .and_then(|b| b.checked_add(bin_idx))
        else {
            return false;
        };
        self.visibility_bitmask
            .get((idx >> 5) as usize)
            .is_some_and(|&word| ((word >> (idx & 31)) & 1) == 1)
    }

    /// Extracts unpacked boolean visibility values along ray `az_idx` across `0..range_bins`.
    pub fn ray_visibility(&self, az_idx: u32) -> Option<Vec<bool>> {
        (az_idx < self.azimuth_samples).then(|| {
            (0..self.range_bins)
                .map(|b| self.is_cell_visible(az_idx, b))
                .collect()
        })
    }

    /// Returns the packed little-endian `u32` bitmask slice matching the WGSL storage buffer layout.
    pub fn bitmask_words(&self) -> &[u32] {
        &self.visibility_bitmask
    }
}

pub(crate) fn validate_dispatch_against_dem(
    req: &ViewshedDispatchRequest,
    dem: &ElevationDemGrid,
) -> Result<(Wgs84Coord, f64, u32), GpuComputeError> {
    let o = req.observer;
    let obs =
        Wgs84Coord::new(o.lat_deg, o.lon_deg, o.alt_m).map_err(|e| invalid_param(e.to_string()))?;
    if !req.observer_height_agl_m.is_finite() || req.observer_height_agl_m < 0.0 {
        return Err(invalid_param("observer_height_agl_m must be >= 0"));
    }
    if !req.max_radius_m.is_finite() || req.max_radius_m <= 0.0 {
        return Err(invalid_param("max_radius_m must be > 0"));
    }
    if req.azimuth_samples == 0 || req.range_bins == 0 {
        return Err(invalid_param("azimuth_samples and range_bins must be >= 1"));
    }
    let total_u64 = u64::from(req.azimuth_samples) * u64::from(req.range_bins);
    if total_u64 > MAX_DISPATCH_CELLS {
        return Err(invalid_param("dispatch cell count exceeds cap"));
    }
    let ground_m = dem
        .sample_bilinear(obs.lat_deg, obs.lon_deg)
        .ok_or_else(|| invalid_param("observer outside DEM bounds"))?;
    let obs_elev_m = ground_m + f64::from(req.observer_height_agl_m);
    Ok((obs, obs_elev_m, total_u64 as u32))
}

#[derive(Clone, Copy)]
struct RayMarchSpec {
    observer: Wgs84Coord,
    obs_elev_m: f64,
    max_radius_m: f32,
    range_bins: u32,
}

/// Deterministic CPU reference implementation of `ViewshedComputeEngine` over an `ElevationDemGrid`.
#[derive(Debug, Clone)]
pub struct CpuReferenceViewshedEngine {
    dem: ElevationDemGrid,
    solver: Wgs84GeodesicSolver,
}

impl CpuReferenceViewshedEngine {
    /// Creates a new CPU viewshed engine backed by the validated `ElevationDemGrid`.
    pub fn new(dem: ElevationDemGrid) -> Self {
        Self {
            dem,
            solver: Wgs84GeodesicSolver,
        }
    }

    /// Borrows the underlying `ElevationDemGrid`.
    pub fn dem(&self) -> &ElevationDemGrid {
        &self.dem
    }

    fn march_ray<F>(
        &self,
        spec: RayMarchSpec,
        azimuth_deg: f64,
        mut on_sample: F,
    ) -> Result<(), GpuComputeError>
    where
        F: FnMut(RaySampleVisibility),
    {
        let step_m = f64::from(spec.max_radius_m) / f64::from(spec.range_bins);
        let mut max_horizon_slope = f64::NEG_INFINITY;
        for bin_index in 0..spec.range_bins {
            let distance_m = f64::from(bin_index + 1) * step_m;
            let coord = self
                .solver
                .direct_geodesic_point(spec.observer, azimuth_deg, distance_m)
                .map_err(|e| invalid_param(e.to_string()))?;
            let curvature_drop_m = earth_curvature_refraction_drop_m(distance_m);
            let (terrain_elevation_m, elevation_angle_rad, visible) =
                if let Some(z_m) = self.dem.sample_bilinear(coord.lat_deg, coord.lon_deg) {
                    let slope = ((z_m - curvature_drop_m) - spec.obs_elev_m) / distance_m;
                    let vis = slope >= max_horizon_slope;
                    if vis {
                        max_horizon_slope = slope;
                    }
                    (z_m, slope.atan(), vis)
                } else {
                    (0.0, -core::f64::consts::FRAC_PI_2, false)
                };
            on_sample(RaySampleVisibility {
                bin_index,
                distance_m,
                coord,
                terrain_elevation_m,
                curvature_drop_m,
                elevation_angle_rad,
                horizon_angle_rad: max_horizon_slope.atan(),
                visible,
            });
        }
        Ok(())
    }

    /// Evaluates per-bin line-of-sight geometry along a single geodesic azimuth ray (`[0.0, 360.0)`).
    pub fn evaluate_ray_los(
        &self,
        observer: Wgs84Coord,
        observer_height_agl_m: f32,
        azimuth_deg: f64,
        max_radius_m: f32,
        range_bins: u32,
    ) -> Result<Vec<RaySampleVisibility>, GpuComputeError> {
        if !azimuth_deg.is_finite() {
            return Err(invalid_param("azimuth_deg must be finite"));
        }
        let req = ViewshedDispatchRequest {
            observer,
            observer_height_agl_m,
            max_radius_m,
            azimuth_samples: 1,
            range_bins,
        };
        let (obs, obs_elev_m, _) = validate_dispatch_against_dem(&req, &self.dem)?;
        let spec = RayMarchSpec {
            observer: obs,
            obs_elev_m,
            max_radius_m,
            range_bins,
        };
        let mut samples = Vec::with_capacity(range_bins as usize);
        self.march_ray(spec, azimuth_deg, |s| samples.push(s))?;
        Ok(samples)
    }

    /// Evaluates the full `azimuth_samples x range_bins` polar viewshed, returning packed bitmask + summary.
    pub fn evaluate_viewshed_grid(
        &self,
        request: &ViewshedDispatchRequest,
    ) -> Result<ViewshedGridEvaluation, GpuComputeError> {
        let (observer, obs_elev_m, total_cell_count) =
            validate_dispatch_against_dem(request, &self.dem)?;
        let mut visibility_bitmask = vec![0u32; (total_cell_count as usize).div_ceil(32)];
        let mut visible_cell_count = 0u32;
        let spec = RayMarchSpec {
            observer,
            obs_elev_m,
            max_radius_m: request.max_radius_m,
            range_bins: request.range_bins,
        };
        let az_denom = f64::from(request.azimuth_samples);

        for az_idx in 0..request.azimuth_samples {
            let azimuth_deg = (f64::from(az_idx) * 360.0) / az_denom;
            self.march_ray(spec, azimuth_deg, |sample| {
                if sample.visible {
                    visible_cell_count += 1;
                    let cell_idx = az_idx * request.range_bins + sample.bin_index;
                    visibility_bitmask[(cell_idx >> 5) as usize] |= 1u32 << (cell_idx & 31);
                }
            })?;
        }

        Ok(ViewshedGridEvaluation {
            summary: ViewshedMaskResult {
                observer,
                visible_cell_count,
                total_cell_count,
            },
            azimuth_samples: request.azimuth_samples,
            range_bins: request.range_bins,
            max_radius_m: request.max_radius_m,
            visibility_bitmask,
        })
    }
}

impl ViewshedComputeEngine for CpuReferenceViewshedEngine {
    fn evaluate_viewshed(
        &self,
        request: &ViewshedDispatchRequest,
    ) -> Result<ViewshedMaskResult, GpuComputeError> {
        self.evaluate_viewshed_grid(request).map(|g| g.summary)
    }
}
