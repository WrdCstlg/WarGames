//! Deterministic WGS-84 Digital Elevation Model (DEM) post grid and bilinear sampler.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Minimum physically plausible DEM post elevation in meters (below Mariana Trench floor).
pub const MIN_VALID_DEM_ELEVATION_M: f32 = -15_000.0;

/// Maximum physically plausible DEM post elevation in meters (Karman-line upper bound).
pub const MAX_VALID_DEM_ELEVATION_M: f32 = 100_000.0;

/// Fail-closed validation and sampling errors for `ElevationDemGrid`.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum DemGridError {
    #[error("DEM dimensions ({rows}x{cols}) must be at least 2x2 and not overflow")]
    InvalidDimensions { rows: usize, cols: usize },
    #[error("DEM post count {actual} does not match expected rows*cols ({expected})")]
    PostCountMismatch { expected: usize, actual: usize },
    #[error(
        "invalid WGS-84 DEM bounds lat=[{min_lat_deg}, {max_lat_deg}], lon=[{min_lon_deg}, {max_lon_deg}]"
    )]
    InvalidGeographicBounds {
        min_lat_deg: f64,
        max_lat_deg: f64,
        min_lon_deg: f64,
        max_lon_deg: f64,
    },
    #[error("DEM post at index {index} has non-finite or unphysical elevation {elevation_m} m")]
    InvalidPostElevation { index: usize, elevation_m: f32 },
    #[error("query coordinate ({lat_deg}, {lon_deg}) lies outside DEM tile bounds")]
    SampleOutOfBounds { lat_deg: f64, lon_deg: f64 },
}

#[derive(Debug, Clone, Deserialize)]
struct RawDemGrid {
    min_lat_deg: f64,
    max_lat_deg: f64,
    min_lon_deg: f64,
    max_lon_deg: f64,
    rows: usize,
    cols: usize,
    elevations_m: Vec<f32>,
}

impl TryFrom<RawDemGrid> for ElevationDemGrid {
    type Error = DemGridError;
    fn try_from(r: RawDemGrid) -> Result<Self, Self::Error> {
        Self::new(
            r.min_lat_deg,
            r.max_lat_deg,
            r.min_lon_deg,
            r.max_lon_deg,
            r.rows,
            r.cols,
            r.elevations_m,
        )
    }
}

/// Validated row-major geographic Digital Elevation Model post lattice (`south -> north`, `west -> east`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawDemGrid")]
pub struct ElevationDemGrid {
    min_lat_deg: f64,
    max_lat_deg: f64,
    min_lon_deg: f64,
    max_lon_deg: f64,
    rows: usize,
    cols: usize,
    elevations_m: Vec<f32>,
}

impl ElevationDemGrid {
    /// Constructs a validated `ElevationDemGrid` failing closed on invalid bounds, dimensions, or NaN/Inf posts.
    pub fn new(
        min_lat_deg: f64,
        max_lat_deg: f64,
        min_lon_deg: f64,
        max_lon_deg: f64,
        rows: usize,
        cols: usize,
        elevations_m: Vec<f32>,
    ) -> Result<Self, DemGridError> {
        let Some(expected) = (rows >= 2 && cols >= 2)
            .then(|| rows.checked_mul(cols))
            .flatten()
        else {
            return Err(DemGridError::InvalidDimensions { rows, cols });
        };
        if elevations_m.len() != expected {
            return Err(DemGridError::PostCountMismatch {
                expected,
                actual: elevations_m.len(),
            });
        }
        let valid_lat = min_lat_deg.is_finite()
            && max_lat_deg.is_finite()
            && min_lat_deg >= -90.0
            && max_lat_deg <= 90.0
            && min_lat_deg < max_lat_deg;
        let valid_lon = min_lon_deg.is_finite()
            && max_lon_deg.is_finite()
            && min_lon_deg >= -180.0
            && max_lon_deg <= 180.0
            && min_lon_deg < max_lon_deg;
        if !valid_lat || !valid_lon {
            return Err(DemGridError::InvalidGeographicBounds {
                min_lat_deg,
                max_lat_deg,
                min_lon_deg,
                max_lon_deg,
            });
        }
        for (index, &elevation_m) in elevations_m.iter().enumerate() {
            if !elevation_m.is_finite()
                || !(MIN_VALID_DEM_ELEVATION_M..=MAX_VALID_DEM_ELEVATION_M).contains(&elevation_m)
            {
                return Err(DemGridError::InvalidPostElevation { index, elevation_m });
            }
        }
        Ok(Self {
            min_lat_deg,
            max_lat_deg,
            min_lon_deg,
            max_lon_deg,
            rows,
            cols,
            elevations_m,
        })
    }

    /// Constructs a constant-elevation DEM tile (useful for flat sea-level curvature benchmarks).
    pub fn uniform(
        min_lat_deg: f64,
        max_lat_deg: f64,
        min_lon_deg: f64,
        max_lon_deg: f64,
        rows: usize,
        cols: usize,
        elevation_m: f32,
    ) -> Result<Self, DemGridError> {
        let Some(total) = rows.checked_mul(cols) else {
            return Err(DemGridError::InvalidDimensions { rows, cols });
        };
        Self::new(
            min_lat_deg,
            max_lat_deg,
            min_lon_deg,
            max_lon_deg,
            rows,
            cols,
            vec![elevation_m; total],
        )
    }

    /// Constructs a DEM tile from a deterministic `(row, col, lat_deg, lon_deg) -> elevation_m` function.
    pub fn from_fn<F>(
        min_lat_deg: f64,
        max_lat_deg: f64,
        min_lon_deg: f64,
        max_lon_deg: f64,
        rows: usize,
        cols: usize,
        mut generator: F,
    ) -> Result<Self, DemGridError>
    where
        F: FnMut(usize, usize, f64, f64) -> f32,
    {
        let Some(total) = (rows >= 2 && cols >= 2)
            .then(|| rows.checked_mul(cols))
            .flatten()
        else {
            return Err(DemGridError::InvalidDimensions { rows, cols });
        };
        let mut elevations_m = Vec::with_capacity(total);
        for row in 0..rows {
            let lat = min_lat_deg + (row as f64 / (rows - 1) as f64) * (max_lat_deg - min_lat_deg);
            for col in 0..cols {
                let lon =
                    min_lon_deg + (col as f64 / (cols - 1) as f64) * (max_lon_deg - min_lon_deg);
                elevations_m.push(generator(row, col, lat, lon));
            }
        }
        Self::new(
            min_lat_deg,
            max_lat_deg,
            min_lon_deg,
            max_lon_deg,
            rows,
            cols,
            elevations_m,
        )
    }

    pub fn min_lat_deg(&self) -> f64 {
        self.min_lat_deg
    }
    pub fn max_lat_deg(&self) -> f64 {
        self.max_lat_deg
    }
    pub fn min_lon_deg(&self) -> f64 {
        self.min_lon_deg
    }
    pub fn max_lon_deg(&self) -> f64 {
        self.max_lon_deg
    }
    pub fn rows(&self) -> usize {
        self.rows
    }
    pub fn cols(&self) -> usize {
        self.cols
    }
    pub fn elevations_m(&self) -> &[f32] {
        &self.elevations_m
    }

    /// Returns `true` if `(lat_deg, lon_deg)` is finite and lies inside `[min_lat, max_lat] x [min_lon, max_lon]`.
    pub fn contains(&self, lat_deg: f64, lon_deg: f64) -> bool {
        lat_deg.is_finite()
            && lon_deg.is_finite()
            && (self.min_lat_deg..=self.max_lat_deg).contains(&lat_deg)
            && (self.min_lon_deg..=self.max_lon_deg).contains(&lon_deg)
    }

    /// Returns the raw post elevation at `(row, col)` if indices are within bounds.
    pub fn post_elevation_m(&self, row: usize, col: usize) -> Option<f32> {
        (row < self.rows && col < self.cols).then(|| self.elevations_m[row * self.cols + col])
    }

    /// Deterministically interpolates terrain elevation in meters using bilinear post weights.
    pub fn sample_bilinear(&self, lat_deg: f64, lon_deg: f64) -> Option<f64> {
        if !self.contains(lat_deg, lon_deg) {
            return None;
        }
        let max_col_f = (self.cols - 1) as f64;
        let max_row_f = (self.rows - 1) as f64;
        let u = (((lon_deg - self.min_lon_deg) / (self.max_lon_deg - self.min_lon_deg))
            * max_col_f)
            .clamp(0.0, max_col_f);
        let v = (((lat_deg - self.min_lat_deg) / (self.max_lat_deg - self.min_lat_deg))
            * max_row_f)
            .clamp(0.0, max_row_f);

        let col0 = (u.floor() as usize).min(self.cols - 2);
        let row0 = (v.floor() as usize).min(self.rows - 2);
        let tx = (u - col0 as f64).clamp(0.0, 1.0);
        let ty = (v - row0 as f64).clamp(0.0, 1.0);

        let z00 = f64::from(self.elevations_m[row0 * self.cols + col0]);
        let z10 = f64::from(self.elevations_m[row0 * self.cols + col0 + 1]);
        let z01 = f64::from(self.elevations_m[(row0 + 1) * self.cols + col0]);
        let z11 = f64::from(self.elevations_m[(row0 + 1) * self.cols + col0 + 1]);

        let z_south = z00 * (1.0 - tx) + z10 * tx;
        let z_north = z01 * (1.0 - tx) + z11 * tx;
        Some(z_south * (1.0 - ty) + z_north * ty)
    }

    /// Checked wrapper around `sample_bilinear` returning `DemGridError::SampleOutOfBounds` when outside bounds.
    pub fn sample_bilinear_checked(&self, lat_deg: f64, lon_deg: f64) -> Result<f64, DemGridError> {
        self.sample_bilinear(lat_deg, lon_deg)
            .ok_or(DemGridError::SampleOutOfBounds { lat_deg, lon_deg })
    }
}
