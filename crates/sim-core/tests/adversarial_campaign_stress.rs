#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

use polemos_schemas::{CbmlGeoCoord, CbmlOrderEnvelope, CbmlOrderPayload};
use sim_core::{
    DeterministicWorldEcs, LanchesterLaw, SalvoWeaponProfile, SimCoreError, SimulationScaleTier,
    UnitEcsComponent, UnitInitSpec,
};
use sim_geodesy::{GeodesicSolver, Wgs84Coord, Wgs84GeodesicSolver};
use sim_invariants::{
    ConservedMassSnapshot, InvariantError, MorsConservationVerifier, OrderValidator,
};

fn build_move_order(
    order_id: &str,
    faction_id: u16,
    targets: Vec<u64>,
    issued_tick: u64,
    waypoints: Vec<(f64, f64, f64)>,
    speed_limit_mps: f32,
) -> sim_invariants::ValidatedOrder {
    OrderValidator::validate(CbmlOrderEnvelope {
        order_id: order_id.to_string(),
        issuer_id: "STRESS-C2".to_string(),
        faction_id,
        target_unit_ids: targets,
        issued_tick,
        c2_channel: "VhfTactical".to_string(),
        payload_type: "MoveOrder".to_string(),
        payload: CbmlOrderPayload::MoveOrder {
            waypoints: waypoints
                .into_iter()
                .map(|(lat_deg, lon_deg, alt_m)| CbmlGeoCoord {
                    lat_deg,
                    lon_deg,
                    alt_m,
                })
                .collect(),
            speed_limit_mps,
            domain: "Land".to_string(),
        },
    })
    .expect("valid MoveOrder")
}

struct EngageSpec<'a> {
    order_id: &'a str,
    faction_id: u16,
    shooters: Vec<u64>,
    issued_tick: u64,
    target_id: u64,
    sku: &'a str,
    salvo_count: u32,
    max_range_m: f32,
}

fn build_engage_order(spec: EngageSpec<'_>) -> sim_invariants::ValidatedOrder {
    OrderValidator::validate(CbmlOrderEnvelope {
        order_id: spec.order_id.to_string(),
        issuer_id: "STRESS-FIRES".to_string(),
        faction_id: spec.faction_id,
        target_unit_ids: spec.shooters,
        issued_tick: spec.issued_tick,
        c2_channel: "VhfTactical".to_string(),
        payload_type: "EngageOrder".to_string(),
        payload: CbmlOrderPayload::EngageOrder {
            target_track_or_node_id: spec.target_id,
            munition_sku_id: spec.sku.to_string(),
            salvo_count: spec.salvo_count,
            max_range_m: spec.max_range_m,
        },
    })
    .expect("valid EngageOrder")
}

fn assert_global_mors_conservation(
    world: &DeterministicWorldEcs,
    initial: ConservedMassSnapshot,
    tick_label: u64,
) {
    let active = world.total_active_conserved_mass();
    assert_eq!(
        active.hull_count + world.total_hulls_destroyed(),
        initial.hull_count,
        "MORS hull conservation violated at tick {tick_label}"
    );
    assert_eq!(
        active.total_munition_rounds + world.total_munitions_expended(),
        initial.total_munition_rounds,
        "MORS munition conservation violated at tick {tick_label}"
    );
    let fuel_drift =
        (active.total_fuel_kg + world.total_fuel_burned_kg() - initial.total_fuel_kg).abs();
    assert!(
        fuel_drift < 1e-5,
        "MORS fuel conservation drift {fuel_drift} kg exceeded 1e-5 kg at tick {tick_label}"
    );
}

#[test]
fn high_latitude_antimeridian_and_near_antipodal_maneuvers_clamp_fuel_cleanly() {
    let solver = Wgs84GeodesicSolver;
    let mut world = DeterministicWorldEcs::new("ADV-GEO-STRESS", 0xA171_4E51_D1A4_0001);

    let idl_origin = Wgs84Coord::new(0.50, 179.95, 45.0).unwrap();
    let polar_origin = Wgs84Coord::new(85.0, 20.0, 180.0).unwrap();
    let antipodal_origin = Wgs84Coord::new(0.0, 0.0, 100.0).unwrap();

    // Unit 501: Antimeridian crossing (+179.95 deg E -> -179.95 deg W -> -179.75 deg W), 20 km fuel cap
    world.register_unit(
        UnitEcsComponent::new(UnitInitSpec {
            entity_id: 501,
            faction_id: 1,
            sidc_2525e: "10031000161211000000".to_string(),
            position: idl_origin,
            readiness_pct: 1.0,
            cohesion_pct: 1.0,
            fuel_kg: 400.0,
            hull_count: 5,
            munition_rounds: 80,
        })
        .with_fuel_burn_rate(4.0),
    );

    // Unit 502: Polar 85 deg N high-latitude arc across polar meridians, 700 km fuel cap
    world.register_unit(
        UnitEcsComponent::new(UnitInitSpec {
            entity_id: 502,
            faction_id: 1,
            sidc_2525e: "10031000161211000000".to_string(),
            position: polar_origin,
            readiness_pct: 1.0,
            cohesion_pct: 1.0,
            fuel_kg: 14_000.0,
            hull_count: 4,
            munition_rounds: 60,
        })
        .with_fuel_burn_rate(5.0),
    );

    // Unit 503: Near-antipodal target (~20,003 km away), 50 km fuel cap
    world.register_unit(
        UnitEcsComponent::new(UnitInitSpec {
            entity_id: 503,
            faction_id: 1,
            sidc_2525e: "10031000161211000000".to_string(),
            position: antipodal_origin,
            readiness_pct: 1.0,
            cohesion_pct: 1.0,
            fuel_kg: 1_600.0,
            hull_count: 8,
            munition_rounds: 120,
        })
        .with_fuel_burn_rate(4.0),
    );

    let initial_mass = world.total_active_conserved_mass();

    world
        .apply_validated_order(&build_move_order(
            "ORD-IDL-CROSS",
            1,
            vec![501],
            0,
            vec![(0.50, -179.95, 45.0), (0.50, -179.75, 50.0)],
            25.0,
        ))
        .unwrap();
    world
        .apply_validated_order(&build_move_order(
            "ORD-POLAR-85N",
            1,
            vec![502],
            0,
            vec![(88.5, 110.0, 200.0), (85.0, -160.0, 180.0)],
            120.0,
        ))
        .unwrap();
    world
        .apply_validated_order(&build_move_order(
            "ORD-NEAR-ANTIPODAL",
            1,
            vec![503],
            0,
            vec![(0.001, 179.999, 100.0)],
            30.0,
        ))
        .unwrap();

    let mut max_polar_lat = 85.0f64;
    for tick in 1..=25 {
        world.step_tick_with_dt(300.0);
        assert_global_mors_conservation(&world, initial_mass, tick);

        for (_, unit) in world.iter_units() {
            let p = unit.position();
            let v = unit.velocity_ecef();
            assert!(p.lat_deg.is_finite() && (-90.0..=90.0).contains(&p.lat_deg));
            assert!(p.lon_deg.is_finite() && (-180.0..=180.0).contains(&p.lon_deg));
            assert!(p.alt_m.is_finite());
            assert!(v.x_m.is_finite() && v.y_m.is_finite() && v.z_m.is_finite());
            assert!(unit.fuel_kg_exact().is_finite() && unit.fuel_kg_exact() >= 0.0);
        }
        max_polar_lat = max_polar_lat.max(world.get_unit(502).unwrap().position().lat_deg);
    }

    let idl_unit = world.get_unit(501).unwrap();
    assert!(
        idl_unit.position().lon_deg < -179.80 && idl_unit.position().lon_deg > -179.96,
        "expected Western Hemisphere position past -179.95, got {}",
        idl_unit.position().lon_deg
    );
    let idl_traveled_m = solver.inverse_geodesic_distance_m(idl_origin, idl_unit.position());
    assert!((idl_traveled_m - 20_000.0).abs() < 2.0);
    assert!(idl_unit.fuel_kg_exact() >= 0.0 && idl_unit.fuel_kg_exact() < 1e-5);

    let polar_unit = world.get_unit(502).unwrap();
    assert!(
        max_polar_lat > 86.0,
        "expected polar maneuver above 86 deg N, got {max_polar_lat}"
    );
    assert!(polar_unit.fuel_kg_exact() >= 0.0 && polar_unit.fuel_kg_exact() < 1e-5);

    let antipodal_unit = world.get_unit(503).unwrap();
    let anti_traveled_m =
        solver.inverse_geodesic_distance_m(antipodal_origin, antipodal_unit.position());
    assert!((anti_traveled_m - 50_000.0).abs() < 2.0);
    assert!(antipodal_unit.fuel_kg_exact() >= 0.0 && antipodal_unit.fuel_kg_exact() < 1e-5);

    // Additional ticks with 0.0 kg fuel must keep positions frozen and fuel strictly at 0.0 kg
    let frozen_positions: Vec<Wgs84Coord> = [501u64, 502, 503]
        .iter()
        .map(|&id| world.get_unit(id).unwrap().position())
        .collect();
    for _ in 0..5 {
        world.step_tick_with_dt(300.0);
    }
    for (&id, &frozen_pos) in [501u64, 502, 503].iter().zip(frozen_positions.iter()) {
        let u = world.get_unit(id).unwrap();
        assert!(solver.inverse_geodesic_distance_m(frozen_pos, u.position()) < 1e-9);
        assert!(u.fuel_kg_exact() >= 0.0 && u.fuel_kg_exact() < 1e-5);
    }
}

fn run_sixty_tick_campaign(
    master_seed: u64,
) -> (
    DeterministicWorldEcs,
    ConservedMassSnapshot,
    Vec<[u8; 32]>,
    usize,
) {
    let mut world = DeterministicWorldEcs::new("CAMPAIGN-60T-STRESS", master_seed);
    world.register_weapon_profile(SalvoWeaponProfile {
        munition_sku_id: "MUN-ATGM-HEAVY".to_string(),
        max_range_m: 55_000.0,
        base_pk: 0.90,
        defender_intercept_pk: 0.05,
        defender_intercepts_per_hull: 1,
        suppression_per_leaker: 0.09,
    });

    let formations = [
        (
            1100u64,
            1u16,
            54.1200,
            22.8200,
            130.0,
            48_000.0f32,
            43u32,
            1_505u32,
            4.0f32,
        ),
        (
            1200u64,
            1u16,
            54.1500,
            22.8100,
            134.0,
            38_500.0f32,
            35u32,
            1_225u32,
            3.8f32,
        ),
        (
            2100u64,
            2u16,
            54.2200,
            22.9100,
            140.0,
            29_000.0f32,
            26u32,
            910u32,
            3.6f32,
        ),
        (
            2200u64,
            2u16,
            54.2500,
            22.9300,
            145.0,
            42_000.0f32,
            38u32,
            1_330u32,
            3.5f32,
        ),
    ];
    for (id, fac, lat, lon, alt, fuel, hulls, rounds, burn) in formations {
        world.register_unit(
            UnitEcsComponent::new(UnitInitSpec {
                entity_id: id,
                faction_id: fac,
                sidc_2525e: "10031000161211000000".to_string(),
                position: Wgs84Coord::new(lat, lon, alt).unwrap(),
                readiness_pct: 0.94,
                cohesion_pct: 0.91,
                fuel_kg: fuel,
                hull_count: hulls,
                munition_rounds: rounds,
            })
            .with_scale_tier(SimulationScaleTier::Operational)
            .with_fuel_burn_rate(burn),
        );
    }

    let initial_mass = world.total_active_conserved_mass();
    let mut digests = Vec::with_capacity(60);

    // Ticks 1..=10: Operational movement toward contact zone
    world
        .apply_validated_order(&build_move_order(
            "OP-BLUE-ADV",
            1,
            vec![1100, 1200],
            0,
            vec![(54.1750, 22.8650, 135.0)],
            13.0,
        ))
        .unwrap();
    world
        .apply_validated_order(&build_move_order(
            "OP-RED-ADV",
            2,
            vec![2100, 2200],
            0,
            vec![(54.1950, 22.8850, 138.0)],
            12.0,
        ))
        .unwrap();

    for t in 1..=10 {
        digests.push(world.step_tick_with_dt(15.0));
        assert_global_mors_conservation(&world, initial_mass, t);
    }

    // Disaggregate all 4 operational battalions into tactical companies
    let verifier = MorsConservationVerifier;
    let c_1100 = world
        .disaggregate_formation(
            1101,
            1_900.0,
            &verifier
                .plan_equal_disaggregation(
                    1100,
                    world.get_unit(1100).unwrap().conserved_mass_snapshot(),
                    4,
                )
                .unwrap(),
        )
        .unwrap();
    let c_1200 = world
        .disaggregate_formation(
            1201,
            1_600.0,
            &verifier
                .plan_equal_disaggregation(
                    1200,
                    world.get_unit(1200).unwrap().conserved_mass_snapshot(),
                    3,
                )
                .unwrap(),
        )
        .unwrap();
    let c_2100 = world
        .disaggregate_formation(
            2101,
            1_900.0,
            &verifier
                .plan_equal_disaggregation(
                    2100,
                    world.get_unit(2100).unwrap().conserved_mass_snapshot(),
                    4,
                )
                .unwrap(),
        )
        .unwrap();
    let c_2200 = world
        .disaggregate_formation(
            2201,
            1_600.0,
            &verifier
                .plan_equal_disaggregation(
                    2200,
                    world.get_unit(2200).unwrap().conserved_mass_snapshot(),
                    3,
                )
                .unwrap(),
        )
        .unwrap();

    let all_blue_co: Vec<u64> = c_1100.iter().chain(c_1200.iter()).copied().collect();
    let all_red_co: Vec<u64> = c_2100.iter().chain(c_2200.iter()).copied().collect();

    world
        .apply_validated_order(&build_move_order(
            "TAC-BLUE-MANEUVER",
            1,
            all_blue_co.clone(),
            10,
            vec![(54.1850, 22.8750, 136.0)],
            11.5,
        ))
        .unwrap();
    world
        .apply_validated_order(&build_move_order(
            "TAC-RED-MANEUVER",
            2,
            all_red_co.clone(),
            10,
            vec![(54.1900, 22.8800, 137.0)],
            10.5,
        ))
        .unwrap();

    // Wave 1: Concentrate Blue salvos onto Red company 2104 (6 hulls -> guaranteed 0-hull wipeout)
    world
        .apply_validated_order(&build_engage_order(EngageSpec {
            order_id: "TAC-SALVO-WIPE-2104",
            faction_id: 1,
            shooters: all_blue_co,
            issued_tick: 10,
            target_id: 2104,
            sku: "MUN-ATGM-HEAVY",
            salvo_count: 12,
            max_range_m: 50_000.0,
        }))
        .unwrap();
    world
        .apply_validated_order(&build_engage_order(EngageSpec {
            order_id: "TAC-RED-COUNTER-1",
            faction_id: 2,
            shooters: c_2200.clone(),
            issued_tick: 10,
            target_id: 1104,
            sku: "MUN-ATGM-HEAVY",
            salvo_count: 14,
            max_range_m: 50_000.0,
        }))
        .unwrap();

    for t in 11..=22 {
        digests.push(world.step_tick_with_dt(10.0));
        assert_global_mors_conservation(&world, initial_mass, t);
    }

    // Wave 2: Asymmetric attrition across remaining tactical companies
    world
        .apply_validated_order(&build_engage_order(EngageSpec {
            order_id: "TAC-SALVO-WAVE2-BLUE",
            faction_id: 1,
            shooters: c_1100.clone(),
            issued_tick: 22,
            target_id: 2103,
            sku: "MUN-ATGM-HEAVY",
            salvo_count: 10,
            max_range_m: 50_000.0,
        }))
        .unwrap();
    world
        .apply_validated_order(&build_engage_order(EngageSpec {
            order_id: "TAC-SALVO-WAVE2-RED",
            faction_id: 2,
            shooters: vec![2101, 2102],
            issued_tick: 22,
            target_id: 1202,
            sku: "MUN-ATGM-HEAVY",
            salvo_count: 9,
            max_range_m: 50_000.0,
        }))
        .unwrap();

    for t in 23..=35 {
        digests.push(world.step_tick_with_dt(10.0));
        assert_global_mors_conservation(&world, initial_mass, t);
    }

    let wiped_subunits = [
        c_1100.as_slice(),
        c_1200.as_slice(),
        c_2100.as_slice(),
        c_2200.as_slice(),
    ]
    .into_iter()
    .flatten()
    .filter(|&&cid| world.get_unit(cid).unwrap().hull_count() == 0)
    .count();

    // Re-aggregate all 4 battalions including 0-hull wiped sub-elements so residual fuel/munitions conserve
    for (parent_id, children) in [
        (1100u64, c_1100),
        (1200u64, c_1200),
        (2100u64, c_2100),
        (2200u64, c_2200),
    ] {
        let snaps: Vec<ConservedMassSnapshot> = children
            .iter()
            .map(|&cid| world.get_unit(cid).unwrap().conserved_mass_snapshot())
            .collect();
        let reagg = verifier
            .plan_reaggregation(parent_id, children, snaps)
            .unwrap();
        world.reaggregate_formation(&reagg).unwrap();
    }

    // Ticks 36..=42: Post-reconstitution operational maneuver
    world
        .apply_validated_order(&build_move_order(
            "OP-CONSOLIDATE-BLUE",
            1,
            vec![1100, 1200],
            35,
            vec![(54.1880, 22.8780, 136.0)],
            10.0,
        ))
        .unwrap();
    for t in 36..=42 {
        digests.push(world.step_tick_with_dt(20.0));
        assert_global_mors_conservation(&world, initial_mass, t);
    }

    // Operational RK4 Lanchester Square & Linear engagements
    world
        .adjudicate_lanchester_engagement(
            1100,
            2100,
            LanchesterLaw::AimedSquare,
            0.0014,
            0.0011,
            120.0,
        )
        .unwrap();
    world
        .adjudicate_lanchester_engagement(
            1200,
            2200,
            LanchesterLaw::AreaLinear,
            0.000_035,
            0.000_030,
            180.0,
        )
        .unwrap();

    // Ticks 43..=60: Final operational maneuver and state hash lock
    for t in 43..=60 {
        digests.push(world.step_tick_with_dt(20.0));
        assert_global_mors_conservation(&world, initial_mass, t);
    }

    (world, initial_mass, digests, wiped_subunits)
}

#[test]
fn sixty_tick_multiscale_campaign_conserves_mors_mass_and_locks_sha256_replay() {
    let (mut world_a, init_a, digests_a, wiped_a) = run_sixty_tick_campaign(0xCAFE_5150_2026_0060);
    let (world_b, init_b, digests_b, wiped_b) = run_sixty_tick_campaign(0xCAFE_5150_2026_0060);
    let (_, _, digests_diff_seed, _) = run_sixty_tick_campaign(0xCAFE_5150_2026_9999);

    assert_eq!(world_a.tick_index(), 60);
    assert_eq!(world_b.tick_index(), 60);
    assert_eq!(digests_a.len(), 60);
    assert_eq!(digests_b.len(), 60);
    assert_eq!(init_a.hull_count, init_b.hull_count);
    assert!(
        wiped_a >= 1 && wiped_a == wiped_b,
        "expected at least one 0-hull wiped tactical company before re-aggregation"
    );

    for tick_idx in 0..60 {
        assert_eq!(
            digests_a[tick_idx],
            digests_b[tick_idx],
            "SHA-256 state digest diverged at tick {}",
            tick_idx + 1
        );
    }
    assert_ne!(
        digests_a, digests_diff_seed,
        "distinct master seeds must diverge across stochastic disaggregation and salvo streams"
    );

    assert!(world_a.total_hulls_destroyed() > 15);
    assert!(world_a.total_munitions_expended() > 100);
    assert!(world_a.total_fuel_burned_kg() > 100.0);

    let telemetry = world_a.drain_engagement_telemetry();
    assert!(telemetry
        .iter()
        .any(|r| r.munition_sku_id == "LANCHESTER-AIMED-SQUARE" && r.geodesic_range_m > 0.0));
    assert!(telemetry
        .iter()
        .any(|r| r.munition_sku_id == "LANCHESTER-AREA-LINEAR" && r.geodesic_range_m > 0.0));
}

#[test]
fn adversarial_tamper_matrix_fails_closed_without_corrupting_ecs_state_digest() {
    let mut world = DeterministicWorldEcs::new("ADV-TAMPER-MATRIX", 0x7A49_E200_DEAD_F00D);
    let origin_a = Wgs84Coord::new(54.10, 22.80, 120.0).unwrap();
    let origin_b = Wgs84Coord::new(54.14, 22.84, 125.0).unwrap();
    let origin_c = Wgs84Coord::new(54.20, 22.90, 130.0).unwrap();

    for (id, fac, pos, hulls, rounds, fuel) in [
        (100u64, 1u16, origin_a, 20u32, 400u32, 10_000.0f32),
        (200u64, 1u16, origin_b, 16u32, 320u32, 8_000.0f32),
        (300u64, 2u16, origin_c, 18u32, 360u32, 9_000.0f32),
        (400u64, 1u16, origin_a, 0u32, 0u32, 0.0f32),
    ] {
        world.register_unit(
            UnitEcsComponent::new(UnitInitSpec {
                entity_id: id,
                faction_id: fac,
                sidc_2525e: "10031000161211000000".to_string(),
                position: pos,
                readiness_pct: 0.9,
                cohesion_pct: 0.9,
                fuel_kg: fuel,
                hull_count: hulls,
                munition_rounds: rounds,
            })
            .with_scale_tier(SimulationScaleTier::Operational),
        );
    }

    let verifier = MorsConservationVerifier;
    let plan_100 = verifier
        .plan_equal_disaggregation(
            100,
            world.get_unit(100).unwrap().conserved_mass_snapshot(),
            2,
        )
        .unwrap();
    let plan_200 = verifier
        .plan_equal_disaggregation(
            200,
            world.get_unit(200).unwrap().conserved_mass_snapshot(),
            2,
        )
        .unwrap();
    assert_eq!(
        world.disaggregate_formation(101, 800.0, &plan_100).unwrap(),
        vec![101, 102]
    );
    assert_eq!(
        world.disaggregate_formation(201, 800.0, &plan_200).unwrap(),
        vec![201, 202]
    );

    let baseline_digest = world.compute_state_sha256();
    let baseline_tick = world.tick_index();

    // 1. Forged zero & colliding child IDs during disaggregation, plus duplicate/forged reaggregation IDs
    let plan_300 = verifier
        .plan_equal_disaggregation(
            300,
            world.get_unit(300).unwrap().conserved_mass_snapshot(),
            2,
        )
        .unwrap();
    assert_eq!(
        world.disaggregate_formation(0, 800.0, &plan_300),
        Err(SimCoreError::EntityIdCollision(0))
    );
    assert_eq!(
        world.disaggregate_formation(101, 800.0, &plan_300),
        Err(SimCoreError::EntityIdCollision(101))
    );

    let snap_101 = world.get_unit(101).unwrap().conserved_mass_snapshot();
    assert!(matches!(
        verifier.plan_reaggregation(100, vec![101, 101], vec![snap_101, snap_101]),
        Err(InvariantError::InvalidReaggregationMembership)
    ));
    let forged_child_reagg = verifier
        .plan_reaggregation(100, vec![101, 9999], vec![snap_101, snap_101])
        .unwrap();
    assert_eq!(
        world.reaggregate_formation(&forged_child_reagg),
        Err(SimCoreError::InvalidReaggregationState(100))
    );
    let partial_child_reagg = verifier
        .plan_reaggregation(100, vec![101], vec![snap_101])
        .unwrap();
    assert_eq!(
        world.reaggregate_formation(&partial_child_reagg),
        Err(SimCoreError::InvalidReaggregationState(100))
    );

    // 2. Cross-parent child mixing (combining parent 100's child 101 with parent 200's child 201)
    let snap_201 = world.get_unit(201).unwrap().conserved_mass_snapshot();
    let cross_parent_reagg = verifier
        .plan_reaggregation(100, vec![101, 201], vec![snap_101, snap_201])
        .unwrap();
    assert_eq!(
        world.reaggregate_formation(&cross_parent_reagg),
        Err(SimCoreError::InvalidReaggregationState(100))
    );

    // 3. Orders & Lanchester targeting inactive disaggregated parent shells (including multi-target rollback)
    let parent_move = build_move_order(
        "TAMPER-PARENT-MOVE",
        1,
        vec![101, 100],
        0,
        vec![(54.15, 22.85, 120.0)],
        15.0,
    );
    assert_eq!(
        world.apply_validated_order(&parent_move),
        Err(SimCoreError::InactiveDisaggregatedContainer(100))
    );
    let parent_engage = build_engage_order(EngageSpec {
        order_id: "TAMPER-PARENT-ENGAGE",
        faction_id: 1,
        shooters: vec![100],
        issued_tick: 0,
        target_id: 300,
        sku: "MUN-GENERIC-SALVO",
        salvo_count: 4,
        max_range_m: 25_000.0,
    });
    assert_eq!(
        world.apply_validated_order(&parent_engage),
        Err(SimCoreError::InactiveDisaggregatedContainer(100))
    );
    assert_eq!(
        world.disaggregate_formation(501, 800.0, &plan_100),
        Err(SimCoreError::AlreadyDisaggregated(100))
    );
    assert_eq!(
        world.adjudicate_lanchester_engagement(
            100,
            300,
            LanchesterLaw::AimedSquare,
            0.001,
            0.001,
            30.0,
        ),
        Err(SimCoreError::InactiveDisaggregatedContainer(100))
    );

    // 4. Zero-hull firing & zero-salvo invariant gate rejection
    assert!(matches!(
        OrderValidator::validate(CbmlOrderEnvelope {
            order_id: "TAMPER-ZERO-SALVO".to_string(),
            issuer_id: "TAMPER".to_string(),
            faction_id: 1,
            target_unit_ids: vec![101],
            issued_tick: 0,
            c2_channel: "VhfTactical".to_string(),
            payload_type: "EngageOrder".to_string(),
            payload: CbmlOrderPayload::EngageOrder {
                target_track_or_node_id: 300,
                munition_sku_id: "MUN-GENERIC-SALVO".to_string(),
                salvo_count: 0,
                max_range_m: 20_000.0,
            },
        }),
        Err(InvariantError::ZeroSalvoCount)
    ));
    let zero_hull_fire = build_engage_order(EngageSpec {
        order_id: "TAMPER-ZERO-HULL-UNIT-FIRE",
        faction_id: 1,
        shooters: vec![400],
        issued_tick: 0,
        target_id: 300,
        sku: "MUN-GENERIC-SALVO",
        salvo_count: 1,
        max_range_m: 20_000.0,
    });
    assert_eq!(
        world.apply_validated_order(&zero_hull_fire),
        Err(SimCoreError::InsufficientMunitions {
            entity_id: 400,
            requested: 1,
            available: 0,
        })
    );
    assert!(matches!(
        verifier.plan_equal_disaggregation(
            400,
            world.get_unit(400).unwrap().conserved_mass_snapshot(),
            2,
        ),
        Err(InvariantError::InvalidSubElementCount {
            sub_count: 2,
            parent_hulls: 0,
        })
    ));

    assert_eq!(world.tick_index(), baseline_tick);
    assert_eq!(
        world.compute_state_sha256(),
        baseline_digest,
        "failed-closed tamper attempts must leave ECS state SHA-256 untouched"
    );
}
