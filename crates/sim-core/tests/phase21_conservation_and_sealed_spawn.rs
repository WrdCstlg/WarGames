#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 21 (`RM-T02`, `D-045`) Sealed Unit Spawn Gate, `ResupplyOrder` Upper Bound &
//! `dt`-Invariant Munition Sustainment Conservation Audit (`OBS-20-8`, `OBS-20-9`).

use polemos_schemas::AggregateEquipmentClass;
use sim_core::{
    DeterministicWorldEcs, SimCoreError, SimulationScaleTier, UnitEcsComponent, UnitInitSpec,
    Wgs84Coord,
};
use sim_invariants::{InvariantError, OrderValidator, UnitSpawnSpec, UnitSpawnValidator};

#[test]
fn obs20_8_resupply_upper_bound_and_sealed_unit_spawn_prevent_wmd_and_id_overwrite() {
    let huge_resupply = r#"{"order_id":"R-BIG","issuer_id":"LOG","faction_id":1,"target_unit_ids":[101],"issued_tick":1,"c2_channel":"Satcom","payload_type":"ResupplyOrder","payload":{"kind":"ResupplyOrder","source_node_id":1,"receiving_unit_id":101,"supply_class":"ClassIII_POL","quantity_kg":5000000.0,"speed_limit_mps":20.0}}"#;
    let err = OrderValidator::validate_json(huge_resupply).expect_err("must reject > 1,000,000 kg");
    assert!(matches!(err, InvariantError::InvalidSupplyQuantity(_)));

    let wmd_spawn = UnitSpawnSpec {
        entity_id: 10_001,
        faction_id: 1,
        sidc_2525e: "10031000161211000000".to_string(),
        label: "ICBM-THERMONUCLEAR-BRIGADE".to_string(),
        lat_deg: 54.2,
        lon_deg: 22.8,
        alt_m: 120.0,
        readiness_pct: 0.95,
        cohesion_pct: 0.95,
        fuel_kg: 12_000.0,
        hull_count: 12,
        munition_rounds: 240,
    };
    assert!(matches!(
        UnitSpawnValidator::validate(wmd_spawn),
        Err(InvariantError::ProhibitedWmdWeapon(_))
    ));

    let mut world = DeterministicWorldEcs::new("p21-spawn", 99);
    world.register_unit(UnitEcsComponent::new(UnitInitSpec {
        entity_id: 7001,
        faction_id: 2,
        sidc_2525e: "10061000151211000000".to_string(),
        position: Wgs84Coord::new(54.2, 22.9, 150.0).unwrap(),
        readiness_pct: 0.91,
        cohesion_pct: 0.89,
        fuel_kg: 18_500.0,
        hull_count: 14,
        munition_rounds: 560,
    }));

    // Attempting to spawn on existing Red entity_id 7001 must fail closed without overwriting 7001!
    let dup_token = UnitSpawnValidator::validate(UnitSpawnSpec {
        entity_id: 7001,
        faction_id: 1,
        sidc_2525e: "10031000161211000000".to_string(),
        label: "BLUE-RESERVE".to_string(),
        lat_deg: 54.1,
        lon_deg: 22.7,
        alt_m: 110.0,
        readiness_pct: 0.96,
        cohesion_pct: 0.95,
        fuel_kg: 20_000.0,
        hull_count: 10,
        munition_rounds: 400,
    })
    .expect("valid token");
    let dup_err = world
        .spawn_validated_unit(&dup_token, SimulationScaleTier::Operational, None)
        .expect_err("must reject duplicate entity_id 7001");
    assert_eq!(dup_err, SimCoreError::EntityIdCollision(7001));
    assert_eq!(world.get_unit(7001).unwrap().faction_id(), 2);

    let ok_token = UnitSpawnValidator::validate(UnitSpawnSpec {
        entity_id: 10_001,
        faction_id: 1,
        sidc_2525e: "10031000161211000000".to_string(),
        label: "BLUE-MECH-RESERVE".to_string(),
        lat_deg: 54.1,
        lon_deg: 22.7,
        alt_m: 110.0,
        readiness_pct: 0.96,
        cohesion_pct: 0.95,
        fuel_kg: 20_000.0,
        hull_count: 10,
        munition_rounds: 400,
    })
    .expect("valid token");
    world
        .spawn_validated_unit(
            &ok_token,
            SimulationScaleTier::Operational,
            Some(AggregateEquipmentClass::InfantryFightingVehicleApc),
        )
        .expect("spawn ok");
    assert_eq!(world.total_munitions_spawned(), 400);
}

#[test]
fn obs20_9_sustainment_munitions_are_recorded_capped_by_allocation_and_dt_invariant() {
    let build_world = || {
        let mut w = DeterministicWorldEcs::new("p21-sust", 4242);
        let u = UnitEcsComponent::new(UnitInitSpec {
            entity_id: 101,
            faction_id: 1,
            sidc_2525e: "10031000161211000000".to_string(),
            position: Wgs84Coord::new(54.18, 22.89, 120.0).unwrap(),
            readiness_pct: 0.95,
            cohesion_pct: 0.95,
            fuel_kg: 24_000.0,
            hull_count: 20,
            munition_rounds: 600,
        })
        .with_equipment_class(AggregateEquipmentClass::MainBattleTank);
        w.register_unit(u);
        // Enemy target outside min_range so we can expend 300 rounds cleanly via EngageOrder
        w.register_unit(UnitEcsComponent::new(UnitInitSpec {
            entity_id: 202,
            faction_id: 2,
            sidc_2525e: "10061000161211000000".to_string(),
            position: Wgs84Coord::new(54.22, 22.89, 120.0).unwrap(),
            readiness_pct: 0.90,
            cohesion_pct: 0.90,
            fuel_kg: 20_000.0,
            hull_count: 20,
            munition_rounds: 600,
        }));
        let ord = OrderValidator::validate_json(
            r#"{"order_id":"EXP-300","issuer_id":"HQ","faction_id":1,"target_unit_ids":[101],"issued_tick":0,"c2_channel":"Satcom","payload_type":"EngageOrder","payload":{"kind":"EngageOrder","target_track_or_node_id":202,"munition_sku_id":"SKU-120MM-APFSDS","salvo_count":300,"max_range_m":6000.0}}"#,
        )
        .unwrap();
        w.apply_validated_order(&ord).unwrap();
        // Advance to H+1:00 (3600 s) where sustainment begins
        w.step_tick_with_dt(3_600.0);
        let _ = w.drain_engagement_telemetry();
        w
    };

    let mut w30 = build_world();
    let mut w300 = build_world();
    let mut w1800 = build_world();

    for _ in 0..120 {
        w30.step_tick_with_dt(30.0);
    }
    for _ in 0..12 {
        w300.step_tick_with_dt(300.0);
    }
    for _ in 0..2 {
        w1800.step_tick_with_dt(1_800.0);
    }

    assert!(
        w30.total_munitions_resupplied() > 0,
        "sustainment must record resupplied munitions"
    );
    assert_eq!(
        w30.total_munitions_resupplied(),
        w300.total_munitions_resupplied(),
        "30s vs 300s step sizes must resupply identical munitions over 1 hour"
    );
    assert_eq!(
        w300.total_munitions_resupplied(),
        w1800.total_munitions_resupplied(),
        "300s vs 1800s step sizes must resupply identical munitions over 1 hour"
    );
    let u30 = w30.get_unit(101).unwrap();
    let u1800 = w1800.get_unit(101).unwrap();
    assert_eq!(u30.munition_rounds(), u1800.munition_rounds());

    // Conservation equation: initial_total + resupplied - expended == active_total
    let init_total: u64 = 1_200;
    let active_total = w30.total_active_conserved_mass().total_munition_rounds;
    assert_eq!(
        init_total + w30.total_munitions_resupplied() - w30.total_munitions_expended(),
        active_total,
        "MORS world munition conservation ledger must balance exactly"
    );

    // Step 40 more hours: munition_rounds must NEVER exceed initial allocation (600 < max_ammo 840)
    for _ in 0..80 {
        w1800.step_tick_with_dt(1_800.0);
    }
    assert!(
        w1800.get_unit(101).unwrap().munition_rounds() <= 600,
        "sustainment must cap at unit's initial_munitions allocation (600)"
    );
}
