#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 19 (`D-042`) Verification Suite for `OBS-16-2`, `OBS-16-3`, `OBS-16-5` & `OBS-16-7`.

use polemos_schemas::{AggregateEquipmentClass, TheaterEngagementPosture};
use sim_ai_c2::{
    classify_operational_doctrine, compute_formation_power_index,
    compute_observed_contact_power_index, HtnDoctrinePlanner, ObservedEnemyContact,
    OperationalDoctrineContext, OperationalDoctrineKind, OwnFormationSnapshot,
};
use sim_core::{capability_profile, GeodesicSolver, Wgs84Coord, Wgs84GeodesicSolver};

fn mk_snap(
    id: u64,
    fac: u16,
    eq: AggregateEquipmentClass,
    pos: Wgs84Coord,
    hulls: u32,
) -> OwnFormationSnapshot {
    let cp = capability_profile(eq);
    OwnFormationSnapshot {
        entity_id: id,
        faction_id: fac,
        equipment_class: Some(eq),
        sidc_2525e: "10031000161301000000".to_string(),
        position: pos,
        hull_count: hulls,
        munition_rounds: 160,
        fuel_kg: 12_000.0,
        readiness_pct: 0.94,
        suppression_pct: 0.0,
        cooldown_remaining_s: 0.0,
        primary_sku: cp.primary_blue_sku.to_string(),
        secondary_sku: cp.secondary_blue_sku.to_string(),
        max_speed_mps: cp.march_speed_mps,
    }
}

#[test]
fn test_obs16_2_and_obs16_3_artillery_15_40_km_and_mlrs_35_85_km_bands_and_reposition_label() {
    use AggregateEquipmentClass as E;
    let solver = Wgs84GeodesicSolver;
    let planner = HtnDoctrinePlanner::new();
    let enemy_pos = Wgs84Coord::new(54.50, 22.00, 65.0).expect("enemy");
    let pt_south = |km: f64| {
        solver
            .direct_geodesic_point(enemy_pos, 180.0, km * 1_000.0)
            .expect("south point")
    };

    let contacts = vec![ObservedEnemyContact {
        entity_id: 201,
        equipment_class: Some(E::MotorizedLightInfantry),
        sidc_2525e: "10061000161211000000".to_string(),
        position: enemy_pos,
        estimated_hulls: 20,
    }];
    let own = vec![
        mk_snap(101, 1, E::SelfPropelledArtillery, pt_south(15.5), 18), // inside 15-40 km
        mk_snap(102, 1, E::SelfPropelledArtillery, pt_south(39.5), 18), // inside 15-40 km
        mk_snap(103, 1, E::SelfPropelledArtillery, pt_south(41.5), 18), // beyond 40 km -> deploy
        mk_snap(104, 1, E::SelfPropelledArtillery, pt_south(12.0), 18), // inside 15 km -> reposition
        mk_snap(105, 1, E::MultipleLaunchRocketSystem, pt_south(36.0), 12), // inside 35-85 km
        mk_snap(106, 1, E::MultipleLaunchRocketSystem, pt_south(83.0), 12), // inside 35-85 km
        mk_snap(107, 1, E::MultipleLaunchRocketSystem, pt_south(88.0), 12), // beyond 85 km -> deploy
        mk_snap(108, 1, E::MultipleLaunchRocketSystem, pt_south(28.0), 12), // inside 35 km -> reposition
    ];
    let ctx = OperationalDoctrineContext {
        faction_id: 1,
        posture: TheaterEngagementPosture::CoreSecurityCompetition,
        is_defending_side: false,
        own_combat_power_index: compute_formation_power_index(&own),
        estimated_enemy_power_index: compute_observed_contact_power_index(&contacts),
        sim_elapsed_seconds: 600.0,
        enemy_axis_target: enemy_pos,
    };
    let (_, _, actions) = planner.plan_faction_turn(&own, &contacts, &ctx, 1);
    let task_of = |id: u64| {
        actions
            .iter()
            .find(|a| a.entity_id == id)
            .expect("action")
            .tactical_task
    };

    assert_eq!(task_of(101), "SHOOT_AND_SCOOT");
    assert_eq!(task_of(102), "SHOOT_AND_SCOOT");
    assert_eq!(task_of(103), "ARTILLERY_DEPLOY");
    assert_eq!(
        task_of(104),
        "ARTILLERY_REPOSITION",
        "SP-ARTY closer than 15 km must withdraw under ARTILLERY_REPOSITION, not SHOOT_AND_SCOOT"
    );
    assert_eq!(task_of(105), "SHOOT_AND_SCOOT");
    assert_eq!(task_of(106), "SHOOT_AND_SCOOT");
    assert_eq!(task_of(107), "ARTILLERY_DEPLOY");
    assert_eq!(
        task_of(108),
        "ARTILLERY_REPOSITION",
        "MLRS closer than 35 km must withdraw under ARTILLERY_REPOSITION"
    );
}

#[test]
fn test_obs16_5_and_obs16_7_defending_boundary_at_18_and_perceptual_contact_power() {
    use AggregateEquipmentClass as E;
    let pos = Wgs84Coord::new(54.00, 22.00, 65.0).expect("pos");
    let own = vec![
        mk_snap(1, 1, E::MultiroleFighter, pos, 24),
        mk_snap(2, 1, E::AewAndIsrAircraft, pos, 4),
        mk_snap(3, 1, E::MainBattleTank, pos, 20),
    ];
    let own_p = compute_formation_power_index(&own);

    let ctx_17 = OperationalDoctrineContext {
        faction_id: 1,
        posture: TheaterEngagementPosture::CoreSecurityCompetition,
        is_defending_side: false,
        own_combat_power_index: own_p,
        estimated_enemy_power_index: own_p * 1.75,
        sim_elapsed_seconds: 300.0,
        enemy_axis_target: pos,
    };
    let (doc_17, _) = classify_operational_doctrine(&own, &[], &ctx_17);
    assert_eq!(
        doc_17,
        OperationalDoctrineKind::JointMultiDomainShaping,
        "1.75:1 disadvantage must remain offensive shaping below the 1.8:1 boundary"
    );

    let ctx_18 = OperationalDoctrineContext {
        estimated_enemy_power_index: own_p * 1.80,
        ..ctx_17
    };
    let (doc_18, _) = classify_operational_doctrine(&own, &[], &ctx_18);
    assert_eq!(
        doc_18,
        OperationalDoctrineKind::DefenseInDepthDenial,
        "1.80:1 disadvantage must activate DefenseInDepthDenial"
    );

    assert!(compute_observed_contact_power_index(&[]).abs() < 1e-9);
    let contacts = vec![
        ObservedEnemyContact {
            entity_id: 201,
            equipment_class: Some(E::MultiroleFighter),
            sidc_2525e: "10060100151101000000".to_string(),
            position: pos,
            estimated_hulls: 12,
        },
        ObservedEnemyContact {
            entity_id: 202,
            equipment_class: Some(E::MainBattleTank),
            sidc_2525e: "10061000161211000000".to_string(),
            position: pos,
            estimated_hulls: 24,
        },
    ];
    let p_obs = compute_observed_contact_power_index(&contacts);
    assert!(
        p_obs > 100.0,
        "observed contact power index must scale from SL-13 tracks, got {p_obs}"
    );
}
