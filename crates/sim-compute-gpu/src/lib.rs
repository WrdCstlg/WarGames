#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Ring 2 GPU Compute Pipeline Adapter (`sim-compute-gpu`).
//! Defines interface contracts, deterministic CPU reference viewshed solver, DEM elevation grid,
//! and WGSL compute shader layout metadata for Phase 3 wgpu terrain viewshed and line-of-sight.

pub mod cpu_viewshed;
pub mod dem;
pub mod shader_contract;

pub use cpu_viewshed::{
    earth_curvature_refraction_drop_m, smooth_sphere_horizon_distance_m,
    CpuReferenceViewshedEngine, RaySampleVisibility, ViewshedGridEvaluation,
    EFFECTIVE_EARTH_RADIUS_M, STANDARD_REFRACTION_K_FACTOR,
};
pub use dem::{DemGridError, ElevationDemGrid};
pub use shader_contract::{
    validate_viewshed_shader_contract, ShaderBindingDescriptor, ShaderBindingKind,
    ViewshedPipelineLayoutMetadata, ViewshedUniforms, VIEWSHED_LOS_WGSL,
    VIEWSHED_SHADER_ENTRY_POINT, VIEWSHED_UNIFORM_ALIGNMENT_BYTES,
    VIEWSHED_UNIFORM_BUFFER_SIZE_BYTES, VIEWSHED_WORKGROUP_SIZE_X,
};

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
