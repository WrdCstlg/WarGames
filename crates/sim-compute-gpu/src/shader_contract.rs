//! Canonical WGSL terrain viewshed compute shader contract and uniform buffer layout validator.

use crate::cpu_viewshed::{validate_dispatch_against_dem, EFFECTIVE_EARTH_RADIUS_M};
use crate::dem::ElevationDemGrid;
use crate::{GpuComputeError, ViewshedDispatchRequest};
use core::mem::{align_of, offset_of, size_of};
use serde::{Deserialize, Serialize};

/// Canonical workgroup width (`@workgroup_size(64, 1, 1)`) for azimuth-parallel LOS ray marching.
pub const VIEWSHED_WORKGROUP_SIZE_X: u32 = 64;
/// WebGPU base limit `maxComputeWorkgroupsPerDimension`.
pub const VIEWSHED_MAX_WORKGROUPS_PER_DIM: u32 = 65_535;
/// Exact byte size of `ViewshedUniforms` (`4 x 16` byte `vec4`-aligned uniform rows).
pub const VIEWSHED_UNIFORM_BUFFER_SIZE_BYTES: usize = 64;
/// Required WebGPU uniform struct address-space alignment in bytes.
pub const VIEWSHED_UNIFORM_ALIGNMENT_BYTES: usize = 16;
/// Entry-point function identifier inside `VIEWSHED_LOS_WGSL`.
pub const VIEWSHED_SHADER_ENTRY_POINT: &str = "viewshed_los_main";

fn err_layout(msg: impl Into<String>) -> GpuComputeError {
    GpuComputeError::InvalidDispatchParameters(msg.into())
}

/// Canonical WGSL compute shader source for radial geodesic viewshed and `4/3`-Earth LOS occlusion.
pub const VIEWSHED_LOS_WGSL: &str = r#"
struct ViewshedUniforms {
    observer_lat_deg: f32, observer_lon_deg: f32, observer_abs_elev_m: f32, max_radius_m: f32,
    dem_min_lat_deg: f32, dem_max_lat_deg: f32, dem_min_lon_deg: f32, dem_max_lon_deg: f32,
    dem_rows: u32, dem_cols: u32, azimuth_samples: u32, range_bins: u32,
    effective_earth_radius_m: f32, bitmask_word_count: u32, reserved_pad0: u32, reserved_pad1: u32,
}
@group(0) @binding(0) var<uniform> params: ViewshedUniforms;
@group(0) @binding(1) var<storage, read> dem_elevations_m: array<f32>;
@group(0) @binding(2) var<storage, read_write> visibility_bitmask: array<atomic<u32>>;
@group(0) @binding(3) var<storage, read_write> visible_count: atomic<u32>;
const DEG_TO_RAD: f32 = 0.017453292519943295;
const RAD_TO_DEG: f32 = 57.29577951308232;
const WGS84_MEAN_RADIUS_M: f32 = 6371008.77;
fn sample_dem_bilinear(lat_deg: f32, lon_deg: f32) -> f32 {
    let mc = f32(params.dem_cols - 1u); let mr = f32(params.dem_rows - 1u);
    let u = clamp(((lon_deg - params.dem_min_lon_deg) / (params.dem_max_lon_deg - params.dem_min_lon_deg)) * mc, 0.0, mc);
    let v = clamp(((lat_deg - params.dem_min_lat_deg) / (params.dem_max_lat_deg - params.dem_min_lat_deg)) * mr, 0.0, mr);
    let c0 = min(u32(floor(u)), params.dem_cols - 2u); let r0 = min(u32(floor(v)), params.dem_rows - 2u);
    let tx = clamp(u - f32(c0), 0.0, 1.0); let ty = clamp(v - f32(r0), 0.0, 1.0);
    let i0 = r0 * params.dem_cols + c0; let i1 = (r0 + 1u) * params.dem_cols + c0;
    return mix(mix(dem_elevations_m[i0], dem_elevations_m[i0 + 1u], tx), mix(dem_elevations_m[i1], dem_elevations_m[i1 + 1u], tx), ty);
}
fn project_direct_wgs84(az_rad: f32, dist_m: f32) -> vec2<f32> {
    let lat1 = params.observer_lat_deg * DEG_TO_RAD; let lon1 = params.observer_lon_deg * DEG_TO_RAD;
    let ang = dist_m / WGS84_MEAN_RADIUS_M;
    let sin_lat2 = clamp(sin(lat1) * cos(ang) + cos(lat1) * sin(ang) * cos(az_rad), -1.0, 1.0);
    let lon2 = lon1 + atan2(sin(az_rad) * sin(ang) * cos(lat1), cos(ang) - sin(lat1) * sin_lat2);
    return vec2<f32>(asin(sin_lat2) * RAD_TO_DEG, lon2 * RAD_TO_DEG);
}
@compute @workgroup_size(64, 1, 1)
fn viewshed_los_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let az_idx = gid.x;
    if (az_idx >= params.azimuth_samples) { return; }
    let az_rad = (f32(az_idx) * 360.0 / f32(params.azimuth_samples)) * DEG_TO_RAD;
    let step_m = params.max_radius_m / f32(params.range_bins);
    var max_horizon_slope: f32 = -1.0e30; var ray_vis: u32 = 0u;
    for (var bin_idx: u32 = 0u; bin_idx < params.range_bins; bin_idx = bin_idx + 1u) {
        let dist_m = f32(bin_idx + 1u) * step_m;
        let ll = project_direct_wgs84(az_rad, dist_m);
        if (ll.x < params.dem_min_lat_deg || ll.x > params.dem_max_lat_deg || ll.y < params.dem_min_lon_deg || ll.y > params.dem_max_lon_deg) { continue; }
        let drop_m = (dist_m * dist_m) / (2.0 * params.effective_earth_radius_m);
        let slope = ((sample_dem_bilinear(ll.x, ll.y) - drop_m) - params.observer_abs_elev_m) / dist_m;
        if (slope >= max_horizon_slope) {
            max_horizon_slope = slope; ray_vis = ray_vis + 1u;
            let cell = az_idx * params.range_bins + bin_idx;
            if ((cell >> 5u) < params.bitmask_word_count) { atomicOr(&visibility_bitmask[cell >> 5u], 1u << (cell & 31u)); }
        }
    }
    if (ray_vis > 0u) { atomicAdd(&visible_count, ray_vis); }
}
"#;

/// Resource binding classification for `wgpu::BindGroupLayoutEntry` construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShaderBindingKind {
    UniformBuffer,
    StorageBufferReadOnly,
    StorageBufferReadWrite,
}

/// Metadata for a single `@group(0) @binding(N)` declaration in `VIEWSHED_LOS_WGSL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaderBindingDescriptor {
    pub group: u32,
    pub binding: u32,
    pub symbol_name: &'static str,
    pub kind: ShaderBindingKind,
    pub min_binding_size_bytes: u64,
}

macro_rules! bdesc {
    ($b:expr, $n:expr, $k:expr, $m:expr) => {
        ShaderBindingDescriptor {
            group: 0,
            binding: $b,
            symbol_name: $n,
            kind: $k,
            min_binding_size_bytes: $m,
        }
    };
}

/// Verified pipeline layout and bind-group metadata ready for `wgpu` compute pipeline binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewshedPipelineLayoutMetadata {
    pub entry_point: &'static str,
    pub workgroup_size: [u32; 3],
    pub uniform_size_bytes: usize,
    pub uniform_align_bytes: usize,
    pub bindings: [ShaderBindingDescriptor; 4],
}

/// 64-byte, 16-byte-aligned uniform buffer mirroring WGSL `struct ViewshedUniforms`.
#[repr(C, align(16))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ViewshedUniforms {
    pub observer_lat_deg: f32,
    pub observer_lon_deg: f32,
    pub observer_abs_elev_m: f32,
    pub max_radius_m: f32,
    pub dem_min_lat_deg: f32,
    pub dem_max_lat_deg: f32,
    pub dem_min_lon_deg: f32,
    pub dem_max_lon_deg: f32,
    pub dem_rows: u32,
    pub dem_cols: u32,
    pub azimuth_samples: u32,
    pub range_bins: u32,
    pub effective_earth_radius_m: f32,
    pub bitmask_word_count: u32,
    pub reserved_pad0: u32,
    pub reserved_pad1: u32,
}

impl ViewshedUniforms {
    /// Builds and validates a GPU uniform payload from a `ViewshedDispatchRequest` and `ElevationDemGrid`.
    pub fn from_dispatch(
        req: &ViewshedDispatchRequest,
        dem: &ElevationDemGrid,
    ) -> Result<Self, GpuComputeError> {
        let (obs, obs_elev_m, total) = validate_dispatch_against_dem(req, dem)?;
        let dem_rows =
            u32::try_from(dem.rows()).map_err(|_| err_layout("DEM rows overflow u32"))?;
        let dem_cols =
            u32::try_from(dem.cols()).map_err(|_| err_layout("DEM cols overflow u32"))?;
        let u = Self {
            observer_lat_deg: obs.lat_deg as f32,
            observer_lon_deg: obs.lon_deg as f32,
            observer_abs_elev_m: obs_elev_m as f32,
            max_radius_m: req.max_radius_m,
            dem_min_lat_deg: dem.min_lat_deg() as f32,
            dem_max_lat_deg: dem.max_lat_deg() as f32,
            dem_min_lon_deg: dem.min_lon_deg() as f32,
            dem_max_lon_deg: dem.max_lon_deg() as f32,
            dem_rows,
            dem_cols,
            azimuth_samples: req.azimuth_samples,
            range_bins: req.range_bins,
            effective_earth_radius_m: EFFECTIVE_EARTH_RADIUS_M as f32,
            bitmask_word_count: total.div_ceil(32),
            reserved_pad0: 0,
            reserved_pad1: 0,
        };
        u.validate()?;
        Ok(u)
    }

    /// Validates uniform buffer invariants, padding zeroes, and WebGPU workgroup dispatch limits.
    pub fn validate(&self) -> Result<(), GpuComputeError> {
        let finite_ok = self.observer_lat_deg.is_finite()
            && self.observer_lon_deg.is_finite()
            && self.observer_abs_elev_m.is_finite()
            && self.max_radius_m.is_finite()
            && self.effective_earth_radius_m.is_finite();
        let words = (u64::from(self.azimuth_samples) * u64::from(self.range_bins)).div_ceil(32);
        if !finite_ok
            || self.max_radius_m <= 0.0
            || self.effective_earth_radius_m <= 0.0
            || self.dem_rows < 2
            || self.dem_cols < 2
            || self.azimuth_samples == 0
            || self.range_bins == 0
            || self.dem_min_lat_deg >= self.dem_max_lat_deg
            || self.dem_min_lon_deg >= self.dem_max_lon_deg
            || u64::from(self.bitmask_word_count) != words
            || (self.reserved_pad0 | self.reserved_pad1) != 0
        {
            return Err(err_layout("ViewshedUniforms failed invariant check"));
        }
        self.workgroup_dispatch_counts().map(|_| ())
    }

    /// Computes `[x, y, z]` workgroup counts for `wgpu::ComputePass::dispatch_workgroups`.
    pub fn workgroup_dispatch_counts(&self) -> Result<[u32; 3], GpuComputeError> {
        let gx = self.azimuth_samples.div_ceil(VIEWSHED_WORKGROUP_SIZE_X);
        if self.azimuth_samples == 0 || gx > VIEWSHED_MAX_WORKGROUPS_PER_DIM {
            return Err(err_layout(format!("invalid workgroup count {gx}")));
        }
        Ok([gx, 1, 1])
    }

    /// Encodes all 16 scalar fields into canonical 64-byte little-endian WGSL uniform memory order.
    pub fn to_le_bytes(&self) -> [u8; VIEWSHED_UNIFORM_BUFFER_SIZE_BYTES] {
        let s = self;
        let p0 = [s.observer_lat_deg, s.observer_lon_deg].map(f32::to_bits);
        let p1 = [s.observer_abs_elev_m, s.max_radius_m].map(f32::to_bits);
        let p2 = [s.dem_min_lat_deg, s.dem_max_lat_deg].map(f32::to_bits);
        let p3 = [s.dem_min_lon_deg, s.dem_max_lon_deg].map(f32::to_bits);
        let p4 = [s.dem_rows, s.dem_cols];
        let p5 = [s.azimuth_samples, s.range_bins];
        let p6 = [s.effective_earth_radius_m.to_bits(), s.bitmask_word_count];
        let p7 = [s.reserved_pad0, s.reserved_pad1];
        let mut buf = [0u8; VIEWSHED_UNIFORM_BUFFER_SIZE_BYTES];
        for (i, w) in [p0, p1, p2, p3, p4, p5, p6, p7]
            .into_iter()
            .flatten()
            .enumerate()
        {
            buf[i * 4..(i + 1) * 4].copy_from_slice(&w.to_le_bytes());
        }
        buf
    }
}

/// Validates host `ViewshedUniforms` ABI layout and WGSL binding contract metadata for `wgpu`.
pub fn validate_viewshed_shader_contract() -> Result<ViewshedPipelineLayoutMetadata, GpuComputeError>
{
    let sz = size_of::<ViewshedUniforms>();
    let al = align_of::<ViewshedUniforms>();
    if sz != VIEWSHED_UNIFORM_BUFFER_SIZE_BYTES
        || !sz.is_multiple_of(16)
        || al != VIEWSHED_UNIFORM_ALIGNMENT_BYTES
    {
        return Err(err_layout(format!("ABI mismatch size={sz} align={al}")));
    }
    if offset_of!(ViewshedUniforms, observer_lat_deg) != 0
        || offset_of!(ViewshedUniforms, dem_min_lat_deg) != 16
        || offset_of!(ViewshedUniforms, dem_rows) != 32
        || offset_of!(ViewshedUniforms, effective_earth_radius_m) != 48
        || offset_of!(ViewshedUniforms, reserved_pad1) != 60
    {
        return Err(err_layout("uniform vec4 row offset drift"));
    }
    for tok in [
        "struct ViewshedUniforms",
        "@group(0) @binding(0) var<uniform> params: ViewshedUniforms;",
        "@group(0) @binding(1) var<storage, read> dem_elevations_m: array<f32>;",
        "@group(0) @binding(2) var<storage, read_write> visibility_bitmask: array<atomic<u32>>;",
        "@group(0) @binding(3) var<storage, read_write> visible_count: atomic<u32>;",
        "@compute @workgroup_size(64, 1, 1)",
        "fn viewshed_los_main(",
    ] {
        if !VIEWSHED_LOS_WGSL.contains(tok) {
            return Err(err_layout(format!("missing WGSL token: {tok}")));
        }
    }
    use ShaderBindingKind::{
        StorageBufferReadOnly as Ro, StorageBufferReadWrite as Rw, UniformBuffer as Ub,
    };
    Ok(ViewshedPipelineLayoutMetadata {
        entry_point: VIEWSHED_SHADER_ENTRY_POINT,
        workgroup_size: [VIEWSHED_WORKGROUP_SIZE_X, 1, 1],
        uniform_size_bytes: sz,
        uniform_align_bytes: al,
        bindings: [
            bdesc!(0, "params", Ub, 64),
            bdesc!(1, "dem_elevations_m", Ro, 16),
            bdesc!(2, "visibility_bitmask", Rw, 4),
            bdesc!(3, "visible_count", Rw, 4),
        ],
    })
}
