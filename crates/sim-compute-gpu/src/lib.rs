#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Ring 2 GPU Compute Pipeline Adapter (`sim-compute-gpu`).
//! Defines interface contracts for Phase 3 wgpu terrain viewshed and batch line-of-sight shaders.

use serde::{Deserialize, Serialize};
use sim_geodesy::Wgs84Coord;
use thiserror::Error;

/// Configuration for a terrain viewshed compute dispatch over a digital elevation tile.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ViewshedDispatchRequest {
    pub observer: Wgs84Coord,
    pub observer_height_agl_m: f32,
    pub max_radius_m: f32,
    pub azimuth_samples: u32,
    pub range_bins: u32,
}

/// Output summary from a viewshed dispatch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewshedMaskResult {
    pub observer: Wgs84Coord,
    pub visible_cell_count: u32,
    pub total_cell_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GpuComputeError {
    #[error("invalid viewshed dispatch parameters: {0}")]
    InvalidDispatchParameters(String),
}

/// Port trait for GPU-accelerated viewshed and batch LOS evaluation (Phase 3 wgpu implementation).
pub trait ViewshedComputeEngine {
    fn evaluate_viewshed(
        &self,
        request: &ViewshedDispatchRequest,
    ) -> Result<ViewshedMaskResult, GpuComputeError>;
}
