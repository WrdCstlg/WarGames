#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Unit and adversarial integration tests for `sim-compute-gpu`:
//! - Over-the-horizon radar/optical dropoff on a flat sea-level DEM due to `4/3` Earth curvature.
//! - Sharp terrain ridge shadow occlusion with high-altitude background peak visibility.
//! - Observer AGL height monotonicity (global count and pointwise cell bitmask superset).
//! - Fail-closed rejection of invalid and adversarial dispatch and DEM parameters.
//! - Deterministic bit-identical viewshed bitmasks and WGSL uniform contract layout.

use sim_compute_gpu::{
    earth_curvature_refraction_drop_m, smooth_sphere_horizon_distance_m,
    validate_viewshed_shader_contract, CpuReferenceViewshedEngine, DemGridError, ElevationDemGrid,
    GpuComputeError, ShaderBindingKind, ViewshedComputeEngine, ViewshedDispatchRequest,
    ViewshedUniforms, EFFECTIVE_EARTH_RADIUS_M, VIEWSHED_LOS_WGSL, VIEWSHED_SHADER_ENTRY_POINT,
    VIEWSHED_UNIFORM_ALIGNMENT_BYTES, VIEWSHED_UNIFORM_BUFFER_SIZE_BYTES,
    VIEWSHED_WORKGROUP_SIZE_X,
};
use sim_geodesy::{GeodesicSolver, Wgs84Coord, Wgs84GeodesicSolver, WGS84_MEAN_RADIUS_M};

#[test]
fn flat_sea_level_dem_exhibits_four_thirds_earth_curvature_horizon_dropoff() {
    let sea_dem = ElevationDemGrid::uniform(-1.0, 1.0, -1.0, 1.0, 129, 129, 0.0)
        .expect("construct flat sea-level DEM");
    let engine = CpuReferenceViewshedEngine::new(sea_dem);
    let observer = Wgs84Coord::new(0.0, 0.0, 0.0).expect("equatorial observer");

    let expected_eff_radius = (4.0 / 3.0) * WGS84_MEAN_RADIUS_M;
    assert!((EFFECTIVE_EARTH_RADIUS_M - expected_eff_radius).abs() < 1e-6);

    let drop_40km = earth_curvature_refraction_drop_m(40_000.0);
    let analytic_drop_40km = (40_000.0 * 40_000.0) / (2.0 * expected_eff_radius);
    assert!(
        (drop_40km - analytic_drop_40km).abs() < 1e-9 && drop_40km > 90.0 && drop_40km < 98.0,
        "unexpected 40 km curvature drop: {drop_40km} m"
    );

    // 20 m mast over flat ocean: smooth-sphere 4/3-Earth horizon is ~18,433.3 m (~184 bins at 100 m step)
    let mast_agl_m = 20.0_f32;
    let max_radius_m = 40_000.0_f32;
    let range_bins = 400_u32;
    let azimuth_samples = 36_u32;
    let analytic_horizon_m = smooth_sphere_horizon_distance_m(f64::from(mast_agl_m));
    assert!(
        (analytic_horizon_m - 18_433.316).abs() < 1.0,
        "unexpected 20 m mast horizon distance: {analytic_horizon_m} m"
    );

    let request = ViewshedDispatchRequest {
        observer,
        observer_height_agl_m: mast_agl_m,
        max_radius_m,
        azimuth_samples,
        range_bins,
    };
    let summary = engine
        .evaluate_viewshed(&request)
        .expect("trait viewshed dispatch");
    let grid = engine
        .evaluate_viewshed_grid(&request)
        .expect("grid viewshed dispatch");
    assert_eq!(summary, grid.summary);
    assert_eq!(summary.total_cell_count, azimuth_samples * range_bins);

    for az_idx in 0..azimuth_samples {
        let ray = grid.ray_visibility(az_idx).expect("valid azimuth ray");
        // All bins safely inside the 18.43 km horizon (100 m .. 18,000 m => bins 0..180) must be visible
        assert!(
            ray[..180].iter().all(|&vis| vis),
            "azimuth spoke {az_idx} unexpectedly occluded inside smooth-sphere horizon"
        );
        // All bins beyond the 18.43 km horizon (19,000 m .. 40,000 m => bins 189..400) must be occluded
        assert!(
            ray[189..].iter().all(|&vis| !vis),
            "azimuth spoke {az_idx} leaked visibility beyond 4/3-Earth curvature horizon"
        );

        let visible_in_spoke = ray.iter().filter(|&&v| v).count();
        let expected_bins = (analytic_horizon_m / 100.0).floor() as usize;
        assert!(
            visible_in_spoke.abs_diff(expected_bins) <= 1,
            "spoke {az_idx} visible bins {visible_in_spoke} drifted from analytic {expected_bins}"
        );
    }

    // Verify radar sqrt(h) horizon law: quadrupling mast height (10 m -> 40 m) doubles horizon range
    let low_req = ViewshedDispatchRequest {
        observer_height_agl_m: 10.0,
        max_radius_m: 40_000.0,
        azimuth_samples: 8,
        range_bins: 400,
        observer,
    };
    let high_req = ViewshedDispatchRequest {
        observer_height_agl_m: 40.0,
        ..low_req
    };
    let low_vis = engine
        .evaluate_viewshed(&low_req)
        .unwrap()
        .visible_cell_count;
    let high_vis = engine
        .evaluate_viewshed(&high_req)
        .unwrap()
        .visible_cell_count;
    let ratio = f64::from(high_vis) / f64::from(low_vis);
    assert!(
        (ratio - 2.0).abs() < 0.03,
        "expected ~2.0x visible range when mast height quadruples, got ratio {ratio}"
    );
}

#[test]
fn sharp_terrain_ridge_occludes_shadow_valley_while_higher_background_peak_remains_visible() {
    let solver = Wgs84GeodesicSolver;
    let observer = Wgs84Coord::new(35.00, -116.00, 0.0).expect("observer coord");

    // Precompute exact latitudes due North of observer at 4 km (ridge crest) and 14 km (high peak)
    let ridge_center_lat = solver
        .direct_geodesic_point(observer, 0.0, 4_000.0)
        .expect("4 km point")
        .lat_deg;
    let peak_center_lat = solver
        .direct_geodesic_point(observer, 0.0, 14_000.0)
        .expect("14 km point")
        .lat_deg;

    // Fine 501x101 DEM (~55 m post spacing in latitude) from 34.98 N to 35.23 N
    let dem = ElevationDemGrid::from_fn(
        34.98,
        35.23,
        -116.10,
        -115.90,
        501,
        101,
        |_row, _col, lat_deg, _lon_deg| {
            let d_ridge = (lat_deg - ridge_center_lat).abs();
            let d_peak = (lat_deg - peak_center_lat).abs();
            // Sharp east-west knife-edge ridge at 4 km rising to 320 m
            let ridge_m = 320.0 * (-((d_ridge / 0.0025).powi(2))).exp();
            // High background mountain range at 14 km rising to 1,650 m
            let peak_m = 1_650.0 * (-((d_peak / 0.0060).powi(2))).exp();
            // Valley floor between ridge and peak sits at 15 m
            let valley_m = if lat_deg > ridge_center_lat + 0.004 {
                15.0
            } else {
                0.0
            };
            (ridge_m.max(peak_m).max(valley_m)) as f32
        },
    )
    .expect("construct ridge-and-peak DEM");

    let engine = CpuReferenceViewshedEngine::new(dem);
    let ray_samples = engine
        .evaluate_ray_los(observer, 2.0, 0.0, 20_000.0, 200)
        .expect("evaluate due-North ray LOS");
    assert_eq!(ray_samples.len(), 200);

    // Monotonic horizon angle invariant across all 200 range bins (100 m spacing)
    for pair in ray_samples.windows(2) {
        assert!(
            pair[1].horizon_angle_rad >= pair[0].horizon_angle_rad - 1e-12,
            "horizon angle decreased from {} to {} at bin {}",
            pair[0].horizon_angle_rad,
            pair[1].horizon_angle_rad,
            pair[1].bin_index
        );
    }

    // 1. Foreground desert floor & upslope up to the 4,000 m ridge crest (bin 39 => 4,000 m): visible
    assert!(
        ray_samples[39].visible && ray_samples[39].terrain_elevation_m > 300.0,
        "ridge crest at 4,000 m should be visible: {:?}",
        ray_samples[39]
    );

    // 2. Shadow zone behind the ridge crest (5,000 m .. 9,500 m => bins 49..95): strictly occluded
    for sample in &ray_samples[49..95] {
        assert!(
            !sample.visible,
            "shadow valley cell at {} m (elev {} m) behind 320 m ridge must be occluded",
            sample.distance_m, sample.terrain_elevation_m
        );
    }

    // 3. High-altitude peak behind the ridge (~14,000 m => bin 139): rises above ridge shadow cone -> visible
    assert!(
        ray_samples[139].visible && ray_samples[139].terrain_elevation_m > 1_550.0,
        "1,650 m peak at 14,000 m should clear the 320 m ridge shadow: {:?}",
        ray_samples[139]
    );

    // 4. Far valley behind the 1,650 m peak (17,500 m .. 20,000 m => bins 174..200): occluded again
    for sample in &ray_samples[174..200] {
        assert!(
            !sample.visible,
            "backslope shadow cell at {} m behind 1,650 m peak must be occluded",
            sample.distance_m
        );
    }

    // Confirm polar grid spoke 0 (azimuth 0 deg) matches evaluate_ray_los bit-for-bit
    let grid = engine
        .evaluate_viewshed_grid(&ViewshedDispatchRequest {
            observer,
            observer_height_agl_m: 2.0,
            max_radius_m: 20_000.0,
            azimuth_samples: 16,
            range_bins: 200,
        })
        .expect("grid evaluation on ridge DEM");
    for (bin_idx, sample) in ray_samples.iter().enumerate() {
        assert_eq!(
            grid.is_cell_visible(0, bin_idx as u32),
            sample.visible,
            "grid spoke 0 mismatch at bin {bin_idx}"
        );
    }
}

#[test]
fn observer_agl_height_monotonicity_holds_pointwise_and_globally() {
    let rugged_dem = ElevationDemGrid::from_fn(
        54.40,
        54.90,
        20.10,
        20.90,
        161,
        161,
        |_r, _c, lat_deg, lon_deg| {
            let hills = ((lat_deg * 95.0).sin() * (lon_deg * 80.0).cos()) * 140.0;
            let escarpment = ((lat_deg - 54.65) * 180.0).sin().abs() * 210.0;
            (250.0 + hills + escarpment) as f32
        },
    )
    .expect("construct rugged undulating DEM");

    let engine = CpuReferenceViewshedEngine::new(rugged_dem);
    let observer = Wgs84Coord::new(54.65, 20.50, 0.0).expect("observer in center");
    let mast_heights_m = [0.0_f32, 2.0, 8.0, 25.0, 90.0, 300.0, 800.0];

    let mut previous_grid = None;
    for &agl_m in &mast_heights_m {
        let grid = engine
            .evaluate_viewshed_grid(&ViewshedDispatchRequest {
                observer,
                observer_height_agl_m: agl_m,
                max_radius_m: 22_000.0,
                azimuth_samples: 72,
                range_bins: 150,
            })
            .expect("evaluate viewshed for mast height");

        if let Some((prev_agl, prev)) = &previous_grid {
            let prev: &sim_compute_gpu::ViewshedGridEvaluation = prev;
            assert!(
                grid.summary.visible_cell_count >= prev.summary.visible_cell_count,
                "AGL monotonicity violated: {} m saw {} cells < {} m ({} cells)",
                agl_m,
                grid.summary.visible_cell_count,
                prev_agl,
                prev.summary.visible_cell_count
            );
            // Pointwise superset check: every bit set in `prev` must also remain set in `grid`
            for (word_idx, (&low_word, &high_word)) in prev
                .bitmask_words()
                .iter()
                .zip(grid.bitmask_words().iter())
                .enumerate()
            {
                assert_eq!(
                    low_word & !high_word,
                    0,
                    "pointwise cell visibility regressed at word {word_idx} when raising mast {prev_agl} m -> {agl_m} m"
                );
            }
        }
        previous_grid = Some((agl_m, grid));
    }

    let min_vis = engine
        .evaluate_viewshed(&ViewshedDispatchRequest {
            observer,
            observer_height_agl_m: 0.0,
            max_radius_m: 22_000.0,
            azimuth_samples: 72,
            range_bins: 150,
        })
        .unwrap()
        .visible_cell_count;
    let max_vis = previous_grid.unwrap().1.summary.visible_cell_count;
    assert!(
        max_vis > min_vis + 1_000,
        "800 m airborne sensor ({max_vis}) must see substantially more terrain than 0 m ground sensor ({min_vis})"
    );
}

#[test]
fn rejects_all_invalid_and_adversarial_dispatch_and_dem_parameters_fail_closed() {
    // 1. Adversarial DEM construction rejections
    assert!(matches!(
        ElevationDemGrid::uniform(0.0, 1.0, 0.0, 1.0, 1, 4, 0.0),
        Err(DemGridError::InvalidDimensions { .. })
    ));
    assert!(matches!(
        ElevationDemGrid::new(0.0, 1.0, 0.0, 1.0, 3, 3, vec![0.0; 8]),
        Err(DemGridError::PostCountMismatch {
            expected: 9,
            actual: 8
        })
    ));
    assert!(matches!(
        ElevationDemGrid::uniform(10.0, 5.0, 0.0, 1.0, 4, 4, 0.0),
        Err(DemGridError::InvalidGeographicBounds { .. })
    ));
    assert!(matches!(
        ElevationDemGrid::uniform(-95.0, 5.0, 0.0, 1.0, 4, 4, 0.0),
        Err(DemGridError::InvalidGeographicBounds { .. })
    ));
    assert!(matches!(
        ElevationDemGrid::new(0.0, 1.0, 0.0, 1.0, 2, 2, vec![0.0, f32::NAN, 1.0, 2.0]),
        Err(DemGridError::InvalidPostElevation { index: 1, .. })
    ));
    assert!(matches!(
        ElevationDemGrid::new(0.0, 1.0, 0.0, 1.0, 2, 2, vec![0.0, 0.0, f32::INFINITY, 0.0]),
        Err(DemGridError::InvalidPostElevation { index: 2, .. })
    ));

    let dem = ElevationDemGrid::new(10.0, 11.0, 20.0, 21.0, 2, 2, vec![0.0, 100.0, 200.0, 300.0])
        .expect("valid 2x2 bilinear DEM");
    assert!((dem.sample_bilinear(10.5, 20.5).unwrap() - 150.0).abs() < 1e-9);
    assert!(matches!(
        dem.sample_bilinear_checked(11.5, 20.5),
        Err(DemGridError::SampleOutOfBounds { .. })
    ));

    // 2. Adversarial ViewshedDispatchRequest rejections
    let engine = CpuReferenceViewshedEngine::new(dem.clone());
    let valid = ViewshedDispatchRequest {
        observer: Wgs84Coord::new(10.5, 20.5, 0.0).unwrap(),
        observer_height_agl_m: 15.0,
        max_radius_m: 5_000.0,
        azimuth_samples: 36,
        range_bins: 50,
    };

    let bad_requests = [
        ViewshedDispatchRequest {
            azimuth_samples: 0,
            ..valid
        },
        ViewshedDispatchRequest {
            range_bins: 0,
            ..valid
        },
        ViewshedDispatchRequest {
            max_radius_m: 0.0,
            ..valid
        },
        ViewshedDispatchRequest {
            max_radius_m: -100.0,
            ..valid
        },
        ViewshedDispatchRequest {
            max_radius_m: f32::NAN,
            ..valid
        },
        ViewshedDispatchRequest {
            max_radius_m: f32::INFINITY,
            ..valid
        },
        ViewshedDispatchRequest {
            observer_height_agl_m: -0.01,
            ..valid
        },
        ViewshedDispatchRequest {
            observer_height_agl_m: f32::NAN,
            ..valid
        },
        ViewshedDispatchRequest {
            observer_height_agl_m: f32::INFINITY,
            ..valid
        },
        ViewshedDispatchRequest {
            observer_height_agl_m: f32::NEG_INFINITY,
            ..valid
        },
        // Raw unvalidated Wgs84Coord struct literals with NaN/Inf/out-of-bounds
        ViewshedDispatchRequest {
            observer: Wgs84Coord {
                lat_deg: f64::NAN,
                lon_deg: 20.5,
                alt_m: 0.0,
            },
            ..valid
        },
        ViewshedDispatchRequest {
            observer: Wgs84Coord {
                lat_deg: 10.5,
                lon_deg: f64::INFINITY,
                alt_m: 0.0,
            },
            ..valid
        },
        ViewshedDispatchRequest {
            observer: Wgs84Coord {
                lat_deg: 92.0,
                lon_deg: 20.5,
                alt_m: 0.0,
            },
            ..valid
        },
        // Observer outside DEM bounds [10..11, 20..21]
        ViewshedDispatchRequest {
            observer: Wgs84Coord::new(12.0, 20.5, 0.0).unwrap(),
            ..valid
        },
        // Excessive cell count (> 16,777,216)
        ViewshedDispatchRequest {
            azimuth_samples: 5_000,
            range_bins: 5_000,
            ..valid
        },
    ];

    for (idx, bad) in bad_requests.iter().enumerate() {
        assert!(
            matches!(
                engine.evaluate_viewshed(bad),
                Err(GpuComputeError::InvalidDispatchParameters(_))
            ),
            "adversarial dispatch case #{idx} was not rejected: {bad:?}"
        );
        assert!(ViewshedUniforms::from_dispatch(bad, &dem).is_err());
    }

    assert!(engine
        .evaluate_ray_los(valid.observer, 10.0, f64::NAN, 5_000.0, 50)
        .is_err());
}

#[test]
fn viewshed_evaluation_and_wgsl_shader_contract_are_bit_identical_across_repeated_runs() {
    let meta = validate_viewshed_shader_contract().expect("valid WGSL shader layout contract");
    assert_eq!(meta.entry_point, VIEWSHED_SHADER_ENTRY_POINT);
    assert_eq!(meta.workgroup_size, [VIEWSHED_WORKGROUP_SIZE_X, 1, 1]);
    assert_eq!(meta.uniform_size_bytes, VIEWSHED_UNIFORM_BUFFER_SIZE_BYTES);
    assert_eq!(meta.uniform_align_bytes, VIEWSHED_UNIFORM_ALIGNMENT_BYTES);
    assert_eq!(meta.bindings[0].kind, ShaderBindingKind::UniformBuffer);
    assert_eq!(
        meta.bindings[1].kind,
        ShaderBindingKind::StorageBufferReadOnly
    );
    assert_eq!(
        meta.bindings[2].kind,
        ShaderBindingKind::StorageBufferReadWrite
    );
    assert_eq!(
        meta.bindings[3].kind,
        ShaderBindingKind::StorageBufferReadWrite
    );
    assert!(VIEWSHED_LOS_WGSL.contains("effective_earth_radius_m"));

    let dem = ElevationDemGrid::from_fn(38.70, 39.10, -77.30, -76.80, 97, 97, |r, c, lat, lon| {
        let wave = ((lat * 120.0).sin() + (lon * 110.0).cos()) * 85.0;
        let spur = (((r * 7 + c * 13) % 29) as f64) * 3.5;
        (180.0 + wave + spur) as f32
    })
    .expect("deterministic terrain DEM");

    let request = ViewshedDispatchRequest {
        observer: Wgs84Coord::new(38.90, -77.05, 15.0).unwrap(),
        observer_height_agl_m: 18.5,
        max_radius_m: 15_000.0,
        // Prime dimensions (73 * 113 = 8,249 cells => 258 u32 bitmask words with partial tail bits)
        azimuth_samples: 73,
        range_bins: 113,
    };

    let baseline_engine = CpuReferenceViewshedEngine::new(dem.clone());
    let baseline_grid = baseline_engine
        .evaluate_viewshed_grid(&request)
        .expect("baseline viewshed grid");
    let baseline_ray = baseline_engine
        .evaluate_ray_los(
            request.observer,
            request.observer_height_agl_m,
            47.5,
            15_000.0,
            113,
        )
        .expect("baseline ray LOS");
    let baseline_uniforms = ViewshedUniforms::from_dispatch(&request, &dem).expect("uniforms");
    let baseline_bytes = baseline_uniforms.to_le_bytes();
    assert_eq!(baseline_bytes.len(), 64);
    assert_eq!(
        baseline_uniforms.workgroup_dispatch_counts().unwrap(),
        [2, 1, 1]
    );
    assert_eq!(baseline_grid.bitmask_words().len(), 258);

    // Tampered reserved padding or excessive workgroup count must fail validation
    let mut bad_pad = baseline_uniforms;
    bad_pad.reserved_pad0 = 1;
    assert!(bad_pad.validate().is_err());

    let mut huge_az = baseline_uniforms;
    huge_az.azimuth_samples = 64 * 70_000;
    huge_az.bitmask_word_count = (u64::from(huge_az.azimuth_samples) * 113).div_ceil(32) as u32;
    assert!(huge_az.validate().is_err());

    for run in 0..16 {
        let fresh_engine = CpuReferenceViewshedEngine::new(dem.clone());
        let grid = fresh_engine.evaluate_viewshed_grid(&request).unwrap();
        let ray = fresh_engine
            .evaluate_ray_los(
                request.observer,
                request.observer_height_agl_m,
                47.5,
                15_000.0,
                113,
            )
            .unwrap();
        let bytes = ViewshedUniforms::from_dispatch(&request, &dem)
            .unwrap()
            .to_le_bytes();

        assert_eq!(
            grid.summary, baseline_grid.summary,
            "summary drift on run {run}"
        );
        assert_eq!(
            grid.bitmask_words(),
            baseline_grid.bitmask_words(),
            "packed bitmask drift on run {run}"
        );
        assert_eq!(
            bytes, baseline_bytes,
            "WGSL uniform bytes drift on run {run}"
        );
        for (idx, (a, b)) in ray.iter().zip(baseline_ray.iter()).enumerate() {
            assert_eq!(a.visible, b.visible, "ray visibility drift at {idx}");
            assert_eq!(
                a.elevation_angle_rad.to_bits(),
                b.elevation_angle_rad.to_bits(),
                "IEEE-754 elevation angle bit drift at {idx}"
            );
            assert_eq!(
                a.horizon_angle_rad.to_bits(),
                b.horizon_angle_rad.to_bits(),
                "IEEE-754 horizon angle bit drift at {idx}"
            );
        }
    }
}
