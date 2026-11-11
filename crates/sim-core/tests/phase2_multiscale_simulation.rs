#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

use polemos_schemas::{CbmlGeoCoord, CbmlOrderEnvelope, CbmlOrderPayload};
use sim_core::{
    lanchester_square_invariant, solve_lanchester_rk4, DeterministicWorldEcs,
    LanchesterEngagementInput, LanchesterLaw, SalvoWeaponProfile, SimCoreError,
    SimulationScaleTier, UnitEcsComponent, UnitInitSpec,
};
use sim_geodesy::{GeodesicSolver, Wgs84Coord, Wgs84GeodesicSolver};
use sim_invariants::{ConservedMassSnapshot, MorsConservationVerifier, OrderValidator};

#[test]
fn persona1_multiscale_battalion_disaggregation_salvo_and_reaggregation_conserves_exact_mass() {
    let mut world = DeterministicWorldEcs::new("P2-MORS-CAMPAIGN-01", 0x5150_CAFE_F00D_0001);
    let blue_origin = Wgs84Coord::new(54.1500, 22.8500, 135.0).unwrap();
    let red_origin = Wgs84Coord::new(54.2100, 22.9200, 142.0).unwrap();

    let blue_bn = UnitEcsComponent::new(UnitInitSpec {
        entity_id: 1000,
        faction_id: 1,
        sidc_2525e: "10031000161211000000".to_string(),
        position: blue_origin,
        readiness_pct: 0.95,
        cohesion_pct: 0.92,
        fuel_kg: 55_000.0,
        hull_count: 45,
        munition_rounds: 1_765,
    })
    .with_scale_tier(SimulationScaleTier::Operational)
    .with_fuel_burn_rate(4.0);

    let red_regt = UnitEcsComponent::new(UnitInitSpec {
        entity_id: 2000,
        faction_id: 2,
        sidc_2525e: "10061000161211000000".to_string(),
        position: red_origin,
        readiness_pct: 0.90,
        cohesion_pct: 0.88,
        fuel_kg: 40_000.0,
        hull_count: 32,
        munition_rounds: 1_200,
    })
    .with_fuel_burn_rate(3.5);

    let bn_initial_snap = blue_bn.conserved_mass_snapshot();
    world.register_unit(blue_bn);
    world.register_unit(red_regt);
    world.register_weapon_profile(SalvoWeaponProfile {
        munition_sku_id: "MUN-155MM-EXCALIBUR".to_string(),
        max_range_m: 45_000.0,
        base_pk: 0.60,
        defender_intercept_pk: 0.15,
        defender_intercepts_per_hull: 1,
        suppression_per_leaker: 0.06,
    });

    let initial_global = world.total_active_conserved_mass();
    assert_eq!(initial_global.hull_count, 77);
    assert_eq!(initial_global.total_munition_rounds, 2_965);
    assert!((initial_global.total_fuel_kg - 95_000.0).abs() < 1e-6);

    // Disaggregate Blue Battalion (45 hulls, 1765 rounds) into 4 tactical companies ([12, 11, 11, 11] hulls)
    let disagg_plan = MorsConservationVerifier
        .plan_equal_disaggregation(1000, bn_initial_snap, 4)
        .expect("valid disaggregation");
    let company_ids = world
        .disaggregate_formation(1001, 2_500.0, &disagg_plan)
        .expect("disaggregate formation");
    assert_eq!(company_ids, vec![1001, 1002, 1003, 1004]);

    // Inactive parent container must reject direct movement commands
    let bad_parent_move = OrderValidator::validate(CbmlOrderEnvelope {
        order_id: "ORD-ILLEGAL-CONTAINER-MOVE".to_string(),
        issuer_id: "BLUE-BDE-HQ".to_string(),
        faction_id: 1,
        target_unit_ids: vec![1000],
        issued_tick: 0,
        c2_channel: "Fiber".to_string(),
        payload_type: "MoveOrder".to_string(),
        payload: CbmlOrderPayload::MoveOrder {
            waypoints: vec![CbmlGeoCoord {
                lat_deg: 54.18,
                lon_deg: 22.88,
                alt_m: 135.0,
            }],
            speed_limit_mps: 12.0,
            domain: "Land".to_string(),
        },
    })
    .unwrap();
    assert_eq!(
        world.apply_validated_order(&bad_parent_move),
        Err(SimCoreError::InactiveDisaggregatedContainer(1000))
    );

    // Active mass immediately after disaggregation must equal initial global mass
    let post_disagg_global = world.total_active_conserved_mass();
    assert_eq!(post_disagg_global.hull_count, initial_global.hull_count);
    assert_eq!(
        post_disagg_global.total_munition_rounds,
        initial_global.total_munition_rounds
    );
    assert!((post_disagg_global.total_fuel_kg - initial_global.total_fuel_kg).abs() < 1e-9);

    // Issue tactical maneuver and salvo orders to all 4 companies, plus Red counter-fire
    let company_move = OrderValidator::validate(CbmlOrderEnvelope {
        order_id: "ORD-CO-ADVANCE".to_string(),
        issuer_id: "BLUE-BN-TAC".to_string(),
        faction_id: 1,
        target_unit_ids: company_ids.clone(),
        issued_tick: 0,
        c2_channel: "VhfTactical".to_string(),
        payload_type: "MoveOrder".to_string(),
        payload: CbmlOrderPayload::MoveOrder {
            waypoints: vec![CbmlGeoCoord {
                lat_deg: 54.1900,
                lon_deg: 22.9000,
                alt_m: 135.0,
            }],
            speed_limit_mps: 14.0,
            domain: "Land".to_string(),
        },
    })
    .unwrap();
    world.apply_validated_order(&company_move).unwrap();

    let company_salvo = OrderValidator::validate(CbmlOrderEnvelope {
        order_id: "ORD-CO-FIRES".to_string(),
        issuer_id: "BLUE-BN-TAC".to_string(),
        faction_id: 1,
        target_unit_ids: company_ids.clone(),
        issued_tick: 0,
        c2_channel: "VhfTactical".to_string(),
        payload_type: "EngageOrder".to_string(),
        payload: CbmlOrderPayload::EngageOrder {
            target_track_or_node_id: 2000,
            munition_sku_id: "MUN-155MM-EXCALIBUR".to_string(),
            salvo_count: 8,
            max_range_m: 40_000.0,
        },
    })
    .unwrap();
    world.apply_validated_order(&company_salvo).unwrap();

    let red_counter = OrderValidator::validate(CbmlOrderEnvelope {
        order_id: "ORD-RED-COUNTER".to_string(),
        issuer_id: "RED-REGT-HQ".to_string(),
        faction_id: 2,
        target_unit_ids: vec![2000],
        issued_tick: 0,
        c2_channel: "VhfTactical".to_string(),
        payload_type: "EngageOrder".to_string(),
        payload: CbmlOrderPayload::EngageOrder {
            target_track_or_node_id: 1001,
            munition_sku_id: "MUN-155MM-EXCALIBUR".to_string(),
            salvo_count: 10,
            max_range_m: 40_000.0,
        },
    })
    .unwrap();
    world.apply_validated_order(&red_counter).unwrap();

    for _ in 0..10 {
        world.step_tick_with_dt(10.0);
    }

    assert!(world.total_hulls_destroyed() > 0);
    assert_eq!(world.total_munitions_expended(), 42);
    assert!(world.total_fuel_burned_kg() > 10.0);

    let mid_global = world.total_active_conserved_mass();
    assert_eq!(
        mid_global.hull_count + world.total_hulls_destroyed(),
        initial_global.hull_count
    );
    assert_eq!(
        mid_global.total_munition_rounds + world.total_munitions_expended(),
        initial_global.total_munition_rounds
    );
    assert!(
        (mid_global.total_fuel_kg + world.total_fuel_burned_kg() - initial_global.total_fuel_kg)
            .abs()
            < 1e-6
    );

    // Re-aggregate surviving Blue tactical companies back into Operational Battalion 1000
    let surviving_snaps: Vec<ConservedMassSnapshot> = company_ids
        .iter()
        .map(|&cid| world.get_unit(cid).unwrap().conserved_mass_snapshot())
        .collect();
    let reagg_plan = MorsConservationVerifier
        .plan_reaggregation(1000, company_ids.clone(), surviving_snaps)
        .expect("plan re-aggregation");
    world
        .reaggregate_formation(&reagg_plan)
        .expect("re-aggregate Blue battalion");

    for &cid in &company_ids {
        assert!(world.get_unit(cid).is_none());
    }
    let reconstituted_bn = world.get_unit(1000).unwrap();
    assert!(!reconstituted_bn.is_disaggregated_container());
    assert!((reconstituted_bn.position().alt_m - 135.0).abs() < 1e-3);

    let final_global = world.total_active_conserved_mass();
    assert_eq!(
        final_global.hull_count + world.total_hulls_destroyed(),
        initial_global.hull_count
    );
    assert_eq!(
        final_global.total_munition_rounds + world.total_munitions_expended(),
        initial_global.total_munition_rounds
    );
    assert!(
        (final_global.total_fuel_kg + world.total_fuel_burned_kg() - initial_global.total_fuel_kg)
            .abs()
            < 1e-6
    );
}

#[test]
fn persona1_rk4_lanchester_square_and_linear_laws_match_analytical_invariants() {
    let c_blue = 0.0016;
    let c_red = 0.0020;
    let b0 = 60u32;
    let r0 = 45u32;
    let inv0 = lanchester_square_invariant(f64::from(b0), f64::from(r0), c_blue, c_red);

    // 1. Mid-battle Lanchester Square Law invariant conservation
    let mid = solve_lanchester_rk4(LanchesterEngagementInput {
        law: LanchesterLaw::AimedSquare,
        blue_initial_hulls: b0,
        red_initial_hulls: r0,
        blue_attrition_coeff_per_s: c_blue,
        red_attrition_coeff_per_s: c_red,
        blue_cohesion_pct: 1.0,
        red_cohesion_pct: 1.0,
        duration_s: 180.0,
    });
    let inv_mid = lanchester_square_invariant(
        mid.blue_surviving_exact,
        mid.red_surviving_exact,
        c_blue,
        c_red,
    );
    assert!(
        (inv_mid - inv0).abs() < 1e-8,
        "Lanchester Square invariant drifted: expected {inv0}, got {inv_mid}"
    );

    // 2. Annihilation boundary Lanchester Square Law exact survivor count: B_final = sqrt(inv0 / c_blue)
    let fight_to_finish = solve_lanchester_rk4(LanchesterEngagementInput {
        law: LanchesterLaw::AimedSquare,
        blue_initial_hulls: b0,
        red_initial_hulls: r0,
        blue_attrition_coeff_per_s: c_blue,
        red_attrition_coeff_per_s: c_red,
        blue_cohesion_pct: 1.0,
        red_cohesion_pct: 1.0,
        duration_s: 3_600.0,
    });
    let expected_b_survivors = (inv0 / c_blue).sqrt();
    assert!(fight_to_finish.red_surviving_exact.abs() < 1e-12);
    assert!((fight_to_finish.blue_surviving_exact - expected_b_survivors).abs() < 1e-8);

    // 3. Lanchester Linear Law invariant: c_blue * (B0 - B_t) == c_red * (R0 - R_t)
    let linear = solve_lanchester_rk4(LanchesterEngagementInput {
        law: LanchesterLaw::AreaLinear,
        blue_initial_hulls: 50,
        red_initial_hulls: 40,
        blue_attrition_coeff_per_s: 0.000_025,
        red_attrition_coeff_per_s: 0.000_020,
        blue_cohesion_pct: 1.0,
        red_cohesion_pct: 1.0,
        duration_s: 240.0,
    });
    let lhs = 0.000_025 * (50.0 - linear.blue_surviving_exact);
    let rhs = 0.000_020 * (40.0 - linear.red_surviving_exact);
    assert!(
        (lhs - rhs).abs() < 1e-8,
        "Lanchester Linear invariant drifted: {lhs} vs {rhs}"
    );
}

fn execute_deterministic_campaign_trace(master_seed: u64) -> Vec<[u8; 32]> {
    let mut world = DeterministicWorldEcs::new("REPLAY-TRACE", master_seed);
    let blue_pos = Wgs84Coord::new(54.1000, 22.8000, 120.0).unwrap();
    let red_pos = Wgs84Coord::new(54.1600, 22.8600, 125.0).unwrap();

    let blue_bn = UnitEcsComponent::new(UnitInitSpec {
        entity_id: 300,
        faction_id: 1,
        sidc_2525e: "10031000161211000000".to_string(),
        position: blue_pos,
        readiness_pct: 0.93,
        cohesion_pct: 0.90,
        fuel_kg: 30_000.0,
        hull_count: 30,
        munition_rounds: 900,
    })
    .with_scale_tier(SimulationScaleTier::Operational);
    let snap = blue_bn.conserved_mass_snapshot();
    world.register_unit(blue_bn);

    world.register_unit(UnitEcsComponent::new(UnitInitSpec {
        entity_id: 400,
        faction_id: 2,
        sidc_2525e: "10061000161211000000".to_string(),
        position: red_pos,
        readiness_pct: 0.89,
        cohesion_pct: 0.87,
        fuel_kg: 24_000.0,
        hull_count: 24,
        munition_rounds: 720,
    }));

    let mut digests = Vec::with_capacity(12);
    let plan = MorsConservationVerifier
        .plan_equal_disaggregation(300, snap, 3)
        .unwrap();
    let children = world.disaggregate_formation(3001, 1_800.0, &plan).unwrap();

    let mv = OrderValidator::validate(CbmlOrderEnvelope {
        order_id: "ORD-MV-1".to_string(),
        issuer_id: "HQ".to_string(),
        faction_id: 1,
        target_unit_ids: children.clone(),
        issued_tick: 0,
        c2_channel: "VhfTactical".to_string(),
        payload_type: "MoveOrder".to_string(),
        payload: CbmlOrderPayload::MoveOrder {
            waypoints: vec![CbmlGeoCoord {
                lat_deg: 54.1400,
                lon_deg: 22.8400,
                alt_m: 122.0,
            }],
            speed_limit_mps: 12.5,
            domain: "Land".to_string(),
        },
    })
    .unwrap();
    world.apply_validated_order(&mv).unwrap();

    let eng = OrderValidator::validate(CbmlOrderEnvelope {
        order_id: "ORD-ENG-1".to_string(),
        issuer_id: "HQ".to_string(),
        faction_id: 1,
        target_unit_ids: children.clone(),
        issued_tick: 0,
        c2_channel: "VhfTactical".to_string(),
        payload_type: "EngageOrder".to_string(),
        payload: CbmlOrderPayload::EngageOrder {
            target_track_or_node_id: 400,
            munition_sku_id: "MUN-GENERIC-SALVO".to_string(),
            salvo_count: 6,
            max_range_m: 30_000.0,
        },
    })
    .unwrap();
    world.apply_validated_order(&eng).unwrap();

    for _ in 0..8 {
        digests.push(world.step_tick_with_dt(5.0));
    }

    let snaps: Vec<_> = children
        .iter()
        .map(|&cid| world.get_unit(cid).unwrap().conserved_mass_snapshot())
        .collect();
    let reagg = MorsConservationVerifier
        .plan_reaggregation(300, children, snaps)
        .unwrap();
    world.reaggregate_formation(&reagg).unwrap();
    world
        .adjudicate_lanchester_engagement(
            300,
            400,
            LanchesterLaw::AimedSquare,
            0.0011,
            0.0009,
            60.0,
        )
        .unwrap();
    for _ in 0..4 {
        digests.push(world.step_tick_with_dt(5.0));
    }
    digests
}

#[test]
fn persona2_independent_worlds_produce_bit_identical_sha256_hashes_across_multiscale_campaign() {
    let trace_a = execute_deterministic_campaign_trace(0xDEAD_BEEF_1234_5678);
    let trace_b = execute_deterministic_campaign_trace(0xDEAD_BEEF_1234_5678);
    let trace_diff_seed = execute_deterministic_campaign_trace(0xDEAD_BEEF_1234_5679);

    assert_eq!(trace_a.len(), 12);
    assert_eq!(
        trace_a, trace_b,
        "identical seeds must yield bit-identical SHA-256 digests across every tick"
    );
    assert_ne!(
        trace_a, trace_diff_seed,
        "distinct seeds must diverge on stochastic disaggregation and salvo streams"
    );
}

#[test]
fn persona3_and_persona4_geodesic_kinematics_fuel_clamp_and_tamper_rejection() {
    let solver = Wgs84GeodesicSolver;
    let origin = Wgs84Coord::new(54.0, 22.0, 100.0).unwrap();
    let dest = solver.direct_geodesic_point(origin, 90.0, 5_000.0).unwrap();

    // 1. Fuel-clamped geodesic kinematics: 10 hulls * 4.0 kg/(km*hull) = 40 kg/km.
    // Giving the unit 60.0 kg fuel caps maximum travel at exactly 1_500.0 m even if ordered for 3_000.0 m.
    let mut world = DeterministicWorldEcs::new("P2-GEO-FUEL-CLAMP", 99);
    world.register_unit(
        UnitEcsComponent::new(UnitInitSpec {
            entity_id: 77,
            faction_id: 1,
            sidc_2525e: "10031000161211000000".to_string(),
            position: origin,
            readiness_pct: 1.0,
            cohesion_pct: 1.0,
            fuel_kg: 60.0,
            hull_count: 10,
            munition_rounds: 100,
        })
        .with_fuel_burn_rate(4.0),
    );

    let mv = OrderValidator::validate(CbmlOrderEnvelope {
        order_id: "ORD-CLAMP-MOVE".to_string(),
        issuer_id: "HQ".to_string(),
        faction_id: 1,
        target_unit_ids: vec![77],
        issued_tick: 0,
        c2_channel: "Fiber".to_string(),
        payload_type: "MoveOrder".to_string(),
        payload: CbmlOrderPayload::MoveOrder {
            waypoints: vec![CbmlGeoCoord {
                lat_deg: dest.lat_deg,
                lon_deg: dest.lon_deg,
                alt_m: dest.alt_m,
            }],
            speed_limit_mps: 30.0,
            domain: "Land".to_string(),
        },
    })
    .unwrap();
    world.apply_validated_order(&mv).unwrap();
    world.step_tick_with_dt(100.0); // Kinematic budget = 3,000 m, fuel budget = 1,500 m

    let unit = world.get_unit(77).unwrap();
    let traveled_m = solver.inverse_geodesic_distance_m(origin, unit.position());
    assert!(
        (traveled_m - 1_500.0).abs() < 0.1,
        "expected fuel-clamped geodesic travel of 1500.0 m, got {traveled_m}"
    );
    assert!(unit.fuel_kg_exact().abs() < 1e-5);

    // 2. Tampered ScaleTransitionOrder attempting to inflate hulls from 10 to 12 must fail closed
    let inflated_scale_order = OrderValidator::validate(CbmlOrderEnvelope {
        order_id: "ORD-TAMPER-SCALE".to_string(),
        issuer_id: "HQ".to_string(),
        faction_id: 1,
        target_unit_ids: vec![77],
        issued_tick: 1,
        c2_channel: "Fiber".to_string(),
        payload_type: "ScaleTransitionOrder".to_string(),
        payload: CbmlOrderPayload::ScaleTransitionOrder {
            formation_entity_id: 77,
            target_scale: "Operational".to_string(),
            preserve_hull_count: 12,
            preserve_fuel_kg: 0.0,
            preserve_munition_rounds: 100,
        },
    })
    .unwrap();
    assert_eq!(
        world.apply_validated_order(&inflated_scale_order),
        Err(SimCoreError::ScaleConservationMismatch(77))
    );

    // 3. Disaggregation token minted for a different hull count (20 != 10) must be rejected by ECS
    let mismatched_token = MorsConservationVerifier
        .plan_equal_disaggregation(
            77,
            ConservedMassSnapshot {
                hull_count: 20,
                total_munition_rounds: 100,
                total_fuel_kg: 0.0,
            },
            2,
        )
        .unwrap();
    assert_eq!(
        world.disaggregate_formation(7701, 500.0, &mismatched_token),
        Err(SimCoreError::ScaleConservationMismatch(77))
    );
}
