#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Ring 2 Capability-Derived Doctrine, Standoff Kinematics & Combined-Arms Synergy Suite (`D-035`).

use polemos_schemas::{AggregateEquipmentClass, TheaterEngagementPosture};
use sim_ai_c2::{
    compute_formation_power_index, CampaignPhaseKind, HtnDoctrinePlanner, ObservedEnemyContact,
    OperationalDoctrineContext, OperationalDoctrineKind, OwnFormationSnapshot,
};
use sim_core::{
    capability_profile, DeterministicWorldEcs, GeodesicSolver, SalvoWeaponProfile,
    SimulationScaleTier, UnitEcsComponent, UnitInitSpec, Wgs84Coord, Wgs84GeodesicSolver,
};
use sim_invariants::OrderValidator;

fn mk_snap(
    id: u64,
    fac: u16,
    eq: AggregateEquipmentClass,
    lat: f64,
    lon: f64,
    hulls: u32,
) -> OwnFormationSnapshot {
    let cp = capability_profile(eq);
    OwnFormationSnapshot {
        entity_id: id,
        faction_id: fac,
        equipment_class: Some(eq),
        sidc_2525e: "10031000161205000000".to_string(),
        position: Wgs84Coord::new(lat, lon, cp.default_alt_m).expect("coord"),
        hull_count: hulls,
        munition_rounds: 180,
        fuel_kg: 18_000.0,
        readiness_pct: 0.94,
        suppression_pct: 0.0,
        cooldown_remaining_s: 0.0,
        primary_sku: cp.primary_blue_sku.to_string(),
        secondary_sku: cp.secondary_blue_sku.to_string(),
        max_speed_mps: cp.march_speed_mps,
    }
}

fn mk_ecs_unit(
    id: u64,
    fac: u16,
    eq: AggregateEquipmentClass,
    lat: f64,
    lon: f64,
    hulls: u32,
) -> UnitEcsComponent {
    let cp = capability_profile(eq);
    UnitEcsComponent::new(UnitInitSpec {
        entity_id: id,
        faction_id: fac,
        sidc_2525e: "10031000161205000000".to_string(),
        position: Wgs84Coord::new(lat, lon, cp.default_alt_m).expect("coord"),
        readiness_pct: 0.94,
        cohesion_pct: 0.95,
        fuel_kg: 18_000.0,
        hull_count: hulls,
        munition_rounds: 180,
    })
    .with_scale_tier(SimulationScaleTier::Operational)
    .with_equipment_class(eq)
}

#[test]
fn test_role_kinematics_standoff_orbit_and_shoot_and_scoot() {
    use AggregateEquipmentClass as E;
    let solver = Wgs84GeodesicSolver;
    let planner = HtnDoctrinePlanner::new();

    // FLOT at 54.00N, 22.00E; Enemy contact at 54.24N, 22.00E (~26.7 km north, inside 15-40 km SP-ARTY band)
    let flot_mbt = mk_snap(101, 1, E::MainBattleTank, 54.00, 22.00, 24);
    let sp_arty_far = mk_snap(102, 1, E::SelfPropelledArtillery, 53.65, 22.00, 18); // ~65 km from enemy
    let sp_arty_band = mk_snap(103, 1, E::SelfPropelledArtillery, 54.00, 22.01, 18); // ~26.7 km from enemy
    let aew = mk_snap(104, 1, E::AewAndIsrAircraft, 53.20, 22.00, 4);
    let tanker = mk_snap(105, 1, E::TankerTransportAircraft, 53.15, 22.05, 6);

    let enemy_front = Wgs84Coord::new(54.24, 22.00, 80.0).expect("enemy");
    let contacts = vec![ObservedEnemyContact {
        entity_id: 201,
        equipment_class: Some(E::MotorizedLightInfantry),
        sidc_2525e: "10061000161211000000".to_string(),
        position: enemy_front,
        estimated_hulls: 20,
    }];
    let own = vec![
        flot_mbt.clone(),
        sp_arty_far,
        sp_arty_band.clone(),
        aew,
        tanker,
    ];
    let ctx = OperationalDoctrineContext {
        faction_id: 1,
        posture: TheaterEngagementPosture::CoreSecurityCompetition,
        is_defending_side: false,
        own_combat_power_index: compute_formation_power_index(&own),
        estimated_enemy_power_index: 120.0,
        sim_elapsed_seconds: 600.0,
        enemy_axis_target: Wgs84Coord::new(54.60, 22.00, 80.0).expect("axis"),
    };

    let (_, _, actions) = planner.plan_faction_turn(&own, &contacts, &ctx, 1);

    // 1. AEW-ISR and TANKER-LIFT orbit 80-160 km behind FLOT outside enemy ground direct-fire range
    for (uid, expected_task) in [(104_u64, "AEW_ORBIT"), (105_u64, "TANKER_ORBIT")] {
        let act = actions
            .iter()
            .find(|a| a.entity_id == uid)
            .expect("air support action");
        assert_eq!(act.tactical_task, expected_task);
        let mut w = DeterministicWorldEcs::new("orbit-check", 99);
        w.register_unit(mk_ecs_unit(uid, 1, E::AewAndIsrAircraft, 53.20, 22.00, 4));
        for vo in &act.orders {
            w.apply_validated_order(vo).expect("apply orbit order");
        }
        w.step_tick_with_dt(600.0);
        let pos_after = w.get_unit(uid).expect("unit").position();
        let dist_to_flot_km =
            solver.inverse_geodesic_distance_m(pos_after, flot_mbt.position) / 1_000.0;
        let dist_to_enemy_km = solver.inverse_geodesic_distance_m(pos_after, enemy_front) / 1_000.0;
        assert!(
            (80.0..=165.0).contains(&dist_to_flot_km),
            "{expected_task} must stay 80-160 km behind FLOT, got {dist_to_flot_km:.1} km"
        );
        assert!(
            dist_to_enemy_km > 90.0,
            "{expected_task} must stay well outside enemy ground direct-fire range, got {dist_to_enemy_km:.1} km"
        );
    }

    // 2. SP-ARTY outside 40 km deploys forward (`ARTILLERY_DEPLOY`), while SP-ARTY in 15-40 km band fires & scoots 2-4 km
    let deploy_act = actions
        .iter()
        .find(|a| a.entity_id == 102)
        .expect("far arty");
    assert_eq!(deploy_act.tactical_task, "ARTILLERY_DEPLOY");

    let scoot_act = actions
        .iter()
        .find(|a| a.entity_id == 103)
        .expect("band arty");
    assert_eq!(scoot_act.tactical_task, "SHOOT_AND_SCOOT");
    assert_eq!(
        scoot_act.orders.len(),
        2,
        "SP-ARTY in 15-40 km standoff band must emit both EngageOrder and MoveOrder displacement"
    );

    let mut world = DeterministicWorldEcs::new("arty-scoot", 42);
    world.register_weapon_profile(SalvoWeaponProfile {
        munition_sku_id: "SKU-155MM-EXCALIBUR".to_string(),
        max_range_m: 40_000.0,
        base_pk: 0.56,
        defender_intercept_pk: 0.05,
        defender_intercepts_per_hull: 1,
        suppression_per_leaker: 0.08,
    });
    let start_pos = sp_arty_band.position;
    world.register_unit(mk_ecs_unit(
        103,
        1,
        E::SelfPropelledArtillery,
        start_pos.lat_deg,
        start_pos.lon_deg,
        18,
    ));
    world.register_unit(mk_ecs_unit(
        201,
        2,
        E::MotorizedLightInfantry,
        enemy_front.lat_deg,
        enemy_front.lon_deg,
        20,
    ));
    world.set_unit_tactical_task(103, scoot_act.tactical_task);
    for vo in &scoot_act.orders {
        world
            .apply_validated_order(vo)
            .expect("apply shoot-and-scoot orders");
    }
    world.step_tick_with_dt(360.0);
    let engs = world.drain_engagement_telemetry();
    assert_eq!(engs.len(), 1, "SP-ARTY indirect salvo must resolve");
    let end_pos = world.get_unit(103).expect("arty").position();
    let displaced_km = solver.inverse_geodesic_distance_m(start_pos, end_pos) / 1_000.0;
    assert!(
        (2.0..=4.0).contains(&displaced_km),
        "SP-ARTY shoot-and-scoot must displace 2-4 km laterally/rearward, got {displaced_km:.2} km"
    );
}

#[test]
fn test_doctrinal_differentiation_and_combined_arms_synergy() {
    use AggregateEquipmentClass as E;
    let planner = HtnDoctrinePlanner::new();
    let axis = Wgs84Coord::new(54.80, 22.00, 80.0).expect("axis");

    // 1. JointMultiDomainShaping: opening SEAD/ISR shaping holds MBT (`SHAPING_HOLD`) before advancing
    let jmd_own = vec![
        mk_snap(1, 1, E::MultiroleFighter, 53.50, 22.00, 36),
        mk_snap(2, 1, E::AewAndIsrAircraft, 53.20, 22.00, 4),
        mk_snap(3, 1, E::ArmedUcavDroneWing, 54.15, 22.00, 12),
        mk_snap(4, 1, E::ConventionalTheaterMissileEw, 53.60, 22.00, 8),
        mk_snap(5, 1, E::MainBattleTank, 54.00, 22.00, 24),
        mk_snap(6, 1, E::InfantryFightingVehicleApc, 54.00, 22.05, 30),
    ];
    let sam_contacts = vec![ObservedEnemyContact {
        entity_id: 201,
        equipment_class: Some(E::ShortMediumRangeSam),
        sidc_2525e: "10061000161401000000".to_string(),
        position: Wgs84Coord::new(54.35, 22.00, 90.0).expect("sam"),
        estimated_hulls: 12,
    }];
    let own_pwr = compute_formation_power_index(&jmd_own);
    let ctx_early = OperationalDoctrineContext {
        faction_id: 1,
        posture: TheaterEngagementPosture::CoreSecurityCompetition,
        is_defending_side: false,
        own_combat_power_index: own_pwr,
        estimated_enemy_power_index: own_pwr * 0.85,
        sim_elapsed_seconds: 300.0,
        enemy_axis_target: axis,
    };
    let (doc_early, phase_early, act_early) =
        planner.plan_faction_turn(&jmd_own, &sam_contacts, &ctx_early, 1);
    assert_eq!(doc_early, OperationalDoctrineKind::JointMultiDomainShaping);
    assert_eq!(phase_early, CampaignPhaseKind::IsrAndSeadShaping);
    assert_eq!(
        act_early
            .iter()
            .find(|a| a.entity_id == 5)
            .expect("mbt")
            .tactical_task,
        "SHAPING_HOLD",
        "MBT must hold during opening SEAD/ISR shaping phase"
    );
    assert_eq!(
        act_early
            .iter()
            .find(|a| a.entity_id == 1)
            .expect("ftr")
            .tactical_task,
        "SEAD_STRIKE",
        "Fighter must prioritize SEAD strike against detected enemy SAM"
    );

    let ctx_after_shaping = OperationalDoctrineContext {
        sim_elapsed_seconds: 4_200.0,
        ..ctx_early
    };
    let (_, phase_late, act_late) = planner.plan_faction_turn(&jmd_own, &[], &ctx_after_shaping, 8);
    assert_eq!(phase_late, CampaignPhaseKind::CombinedArmsManeuver);
    assert_eq!(
        act_late
            .iter()
            .find(|a| a.entity_id == 5)
            .expect("mbt")
            .tactical_task,
        "COMBINED_ARMS_ADVANCE"
    );

    // 2. DefenseInDepthDenial when outnumbered >= 1.8:1: holds chokepoints/ambushes & MBT reserve
    let def_own = vec![
        mk_snap(11, 1, E::MotorizedLightInfantry, 54.00, 22.00, 20),
        mk_snap(12, 1, E::ShortMediumRangeSam, 53.95, 22.02, 8),
        mk_snap(13, 1, E::AttackSubmarineDiesel, 55.20, 19.20, 3),
        mk_snap(14, 1, E::MainBattleTank, 53.92, 22.00, 12),
    ];
    let def_pwr = compute_formation_power_index(&def_own);
    let ctx_def = OperationalDoctrineContext {
        faction_id: 1,
        posture: TheaterEngagementPosture::CoreSecurityCompetition,
        is_defending_side: false,
        own_combat_power_index: def_pwr,
        estimated_enemy_power_index: def_pwr * 2.4, // > 1.8:1 outnumbered
        sim_elapsed_seconds: 900.0,
        enemy_axis_target: axis,
    };
    let (doc_def, phase_def, act_def) = planner.plan_faction_turn(&def_own, &[], &ctx_def, 2);
    assert_eq!(doc_def, OperationalDoctrineKind::DefenseInDepthDenial);
    assert_eq!(phase_def, CampaignPhaseKind::DefenseInDepthHold);
    assert_eq!(
        act_def
            .iter()
            .find(|a| a.entity_id == 11)
            .unwrap()
            .tactical_task,
        "CHOKEPOINT_DEFENSE"
    );
    assert_eq!(
        act_def
            .iter()
            .find(|a| a.entity_id == 12)
            .unwrap()
            .tactical_task,
        "AIR_DEFENSE_AMBUSH"
    );
    assert_eq!(
        act_def
            .iter()
            .find(|a| a.entity_id == 13)
            .unwrap()
            .tactical_task,
        "SUB_BARRIER_AMBUSH"
    );
    assert_eq!(
        act_def
            .iter()
            .find(|a| a.entity_id == 14)
            .unwrap()
            .tactical_task,
        "RESERVE_HOLD"
    );

    // 3. Stephen Biddle "Modern System" combined-arms synergy: screened MBT < isolated MBT losses
    let run_exchange = |screened: bool| -> u32 {
        let mut w = DeterministicWorldEcs::new("biddle-exchange", 77_8899);
        w.register_weapon_profile(SalvoWeaponProfile {
            munition_sku_id: "SKU-FGM148-JAVELIN".to_string(),
            max_range_m: 12_000.0,
            base_pk: 0.52,
            defender_intercept_pk: 0.08,
            defender_intercepts_per_hull: 1,
            suppression_per_leaker: 0.06,
        });
        w.register_unit(mk_ecs_unit(101, 1, E::MainBattleTank, 54.00, 22.00, 40));
        w.set_unit_tactical_task(101, "COMBINED_ARMS_ADVANCE");
        if screened {
            w.register_unit(mk_ecs_unit(
                102,
                1,
                E::InfantryFightingVehicleApc,
                54.005,
                22.005,
                32,
            ));
            w.register_unit(mk_ecs_unit(
                103,
                1,
                E::ShortMediumRangeSam,
                53.95,
                22.00,
                10,
            ));
            w.register_unit(mk_ecs_unit(104, 1, E::ArmedUcavDroneWing, 54.04, 22.00, 8));
        }
        w.register_unit(mk_ecs_unit(
            201,
            2,
            E::MotorizedLightInfantry,
            54.04,
            22.00,
            30,
        ));
        w.set_unit_tactical_task(201, "CHOKEPOINT_DEFENSE");

        for tick in 0..4_u64 {
            let raw = format!(
                r#"{{"order_id":"ATGM-{tick}","issuer_id":"OPFOR","faction_id":2,"target_unit_ids":[201],"issued_tick":{tick},"c2_channel":"VhfTactical","payload_type":"EngageOrder","payload":{{"kind":"EngageOrder","target_track_or_node_id":101,"munition_sku_id":"SKU-FGM148-JAVELIN","salvo_count":10,"max_range_m":12000.0}}}}"#
            );
            let vo = OrderValidator::validate_json(&raw).expect("valid salvo");
            w.apply_validated_order(&vo).expect("apply salvo");
            w.step_tick_with_dt(120.0);
        }
        40_u32.saturating_sub(w.get_unit(101).expect("mbt").hull_count())
    };

    let losses_isolated = run_exchange(false);
    let losses_screened = run_exchange(true);
    assert!(
        losses_isolated > 0 && losses_screened < losses_isolated,
        "Screened combined-arms MBT losses ({losses_screened}) must be strictly lower than unscreened isolated MBT losses ({losses_isolated})"
    );
}
