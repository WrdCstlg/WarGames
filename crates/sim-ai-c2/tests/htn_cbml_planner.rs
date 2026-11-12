#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

use polemos_schemas::{CbmlGeoCoord, CbmlOrderPayload, CBML_ORDER_SCHEMA_JSON};
use sim_ai_c2::{
    CommandAiError, ConstrainedC2Agent, DeterministicHtnAdapter, DoctrineDirective,
    DoctrineOrderContext, HtnDoctrinePlanner, HtnTask,
};
use sim_core::{DeterministicWorldEcs, SalvoWeaponProfile, UnitEcsComponent, UnitInitSpec};

fn make_unit_spec(
    entity_id: u64,
    faction_id: u16,
    pos: (f64, f64, f64),
    hull_count: u32,
    munition_rounds: u32,
    fuel_kg: f32,
) -> UnitInitSpec {
    serde_json::from_value(serde_json::json!({
        "entity_id": entity_id,
        "faction_id": faction_id,
        "sidc_2525e": if faction_id == 1 { "10031000161211000000" } else { "10061000161211000000" },
        "position": { "lat_deg": pos.0, "lon_deg": pos.1, "alt_m": pos.2 },
        "readiness_pct": 0.95,
        "cohesion_pct": 0.92,
        "fuel_kg": fuel_kg,
        "hull_count": hull_count,
        "munition_rounds": munition_rounds
    }))
    .expect("deserialize UnitInitSpec")
}

fn sample_context(order_id: &str) -> DoctrineOrderContext {
    DoctrineOrderContext {
        order_id: order_id.to_string(),
        issuer_id: "BLUE-CORPS-AI-C2".to_string(),
        faction_id: 1,
        target_unit_ids: vec![101],
        issued_tick: 0,
        c2_channel: "VhfTactical".to_string(),
    }
}

#[test]
fn valid_directives_mint_sealed_orders_and_execute_on_deterministic_world_ecs() {
    let planner = HtnDoctrinePlanner::new();
    let adapter = DeterministicHtnAdapter;
    assert_eq!(planner.grammar_schema_json(), CBML_ORDER_SCHEMA_JSON);
    assert_eq!(adapter.grammar_schema_json(), CBML_ORDER_SCHEMA_JSON);

    let mut world = DeterministicWorldEcs::new("AI-C2-ROUNDTRIP-01", 0x5150_ABCD_1234_9999);
    world.register_unit(UnitEcsComponent::new(make_unit_spec(
        101,
        1,
        (54.1500, 22.8500, 135.0),
        12,
        120,
        5_000.0,
    )));
    world.register_unit(UnitEcsComponent::new(make_unit_spec(
        202,
        2,
        (54.2100, 22.9200, 140.0),
        10,
        80,
        4_000.0,
    )));
    world.register_weapon_profile(SalvoWeaponProfile {
        munition_sku_id: "MUN-155MM-EXCALIBUR".to_string(),
        max_range_m: 45_000.0,
        base_pk: 0.70,
        defender_intercept_pk: 0.15,
        defender_intercepts_per_hull: 1,
        suppression_per_leaker: 0.05,
    });

    // 1. Maneuver along validated WGS-84 waypoints
    let maneuver = DoctrineDirective::Maneuver {
        waypoints: vec![
            CbmlGeoCoord {
                lat_deg: 54.1700,
                lon_deg: 22.8700,
                alt_m: 136.0,
            },
            CbmlGeoCoord {
                lat_deg: 54.1900,
                lon_deg: 22.9000,
                alt_m: 138.0,
            },
        ],
        speed_limit_mps: 15.0,
        domain: "Land".to_string(),
    };
    let move_token = planner
        .plan_directive(&sample_context("ORD-HTN-MOVE-01"), &maneuver)
        .expect("valid maneuver directive must mint sealed ValidatedOrder");
    world
        .apply_validated_order(&move_token)
        .expect("apply maneuver order to ECS");
    world.step_tick_with_dt(20.0);

    let moved_unit = world.get_unit(101).expect("Blue unit 101");
    assert!((moved_unit.position().lat_deg - 54.1500).abs() > 1e-5);
    assert!(world.total_fuel_burned_kg() > 0.0);

    // 2. Fires salvo engagement with bounded salvo count & munition SKU
    let fires = DoctrineDirective::FiresSalvo {
        target_track_or_node_id: 202,
        munition_sku_id: "MUN-155MM-EXCALIBUR".to_string(),
        salvo_count: 8,
        max_range_m: 40_000.0,
    };
    let raw_fires_json = planner
        .synthesize_cbml_json(&sample_context("ORD-HTN-SALVO-01"), &fires)
        .expect("synthesize canonical salvo JSON");
    let fires_token = adapter
        .decode_and_validate_order(&raw_fires_json)
        .expect("adapter validates planner JSON");
    world
        .apply_validated_order(&fires_token)
        .expect("apply fires salvo order");
    world.step_tick();

    assert_eq!(world.total_munitions_expended(), 8);
    let telemetry = world.drain_engagement_telemetry();
    assert_eq!(telemetry.len(), 1);
    assert!(telemetry[0].geodesic_range_m > 1_000.0);

    // 3. Logistics resupply
    let resupply = DoctrineDirective::LogisticsResupply {
        source_node_id: 9001,
        receiving_unit_id: 101,
        supply_class: "ClassIII_POL".to_string(),
        quantity_kg: 750.0,
        speed_limit_mps: 18.0,
    };
    let resupply_token = planner
        .plan_directive(&sample_context("ORD-HTN-RESUPPLY-01"), &resupply)
        .expect("valid logistics resupply order");
    world
        .apply_validated_order(&resupply_token)
        .expect("apply resupply order");
    assert!((world.total_fuel_resupplied_kg() - 750.0).abs() < 1e-6);

    // 4. Defensive Hold posture
    let hold = DoctrineDirective::Hold {
        max_collateral_tier: 1,
        auto_intercept_salvos: true,
    };
    let hold_token = planner
        .plan_directive(&sample_context("ORD-HTN-HOLD-01"), &hold)
        .expect("valid hold ROE order");
    assert!(matches!(
        hold_token.envelope().payload,
        CbmlOrderPayload::ROEChangeOrder {
            weapons_free: false,
            max_collateral_tier: 1,
            auto_intercept_salvos: true
        }
    ));
    world
        .apply_validated_order(&hold_token)
        .expect("apply hold order");
    assert_eq!(world.applied_order_ids().len(), 4);
}

#[test]
fn compound_htn_network_bounds_salvos_and_replays_bit_identically() {
    let planner = HtnDoctrinePlanner::new().with_sku_salvo_ceiling("MUN-GMLRS-M31", 6);
    assert_eq!(planner.sku_salvo_ceilings().get("MUN-GMLRS-M31"), Some(&6));

    let tasks = vec![
        HtnTask::AdvanceAndEngage {
            waypoints: vec![CbmlGeoCoord {
                lat_deg: 54.1650,
                lon_deg: 22.8650,
                alt_m: 132.0,
            }],
            speed_limit_mps: 16.0,
            domain: "Land".to_string(),
            target_track_or_node_id: 202,
            munition_sku_id: "MUN-GMLRS-M31".to_string(),
            desired_salvo_count: 24,
            doctrine_salvo_cap: 12,
            available_magazine_rounds: 30,
            max_range_m: 70_000.0,
        },
        HtnTask::ResupplyAndHold {
            source_node_id: 5001,
            receiving_unit_id: 101,
            supply_class: "ClassV_Munitions".to_string(),
            quantity_kg: 500.0,
            speed_limit_mps: 20.0,
            max_collateral_tier: 2,
            auto_intercept_salvos: true,
        },
    ];

    let run_campaign = || {
        let mut world = DeterministicWorldEcs::new("HTN-COMPOUND-REPLAY", 0xCAFE_BEEF_0000_0042);
        world.register_unit(UnitEcsComponent::new(make_unit_spec(
            101,
            1,
            (54.1500, 22.8500, 130.0),
            8,
            40,
            3_500.0,
        )));
        world.register_unit(UnitEcsComponent::new(make_unit_spec(
            202,
            2,
            (54.2200, 22.9400, 145.0),
            8,
            40,
            3_500.0,
        )));

        let orders = planner
            .plan_task_network(&sample_context("ORD-HTN-NET"), &tasks)
            .expect("decompose and validate 4-step HTN plan");
        assert_eq!(orders.len(), 4);
        assert_eq!(orders[0].envelope().order_id, "ORD-HTN-NET-S01");
        assert_eq!(orders[1].envelope().order_id, "ORD-HTN-NET-S02");
        assert_eq!(orders[2].envelope().order_id, "ORD-HTN-NET-S03");
        assert_eq!(orders[3].envelope().order_id, "ORD-HTN-NET-S04");

        // Verify salvo count was clamped from 24 -> 6 by SKU doctrine ceiling
        assert!(matches!(
            orders[1].envelope().payload,
            CbmlOrderPayload::EngageOrder { salvo_count: 6, .. }
        ));

        for order in &orders {
            world.apply_validated_order(order).expect("apply HTN step");
        }
        let digest = world.step_tick_with_dt(15.0);
        (orders, digest, world.total_munitions_expended())
    };

    let (orders_a, digest_a, expended_a) = run_campaign();
    let (orders_b, digest_b, expended_b) = run_campaign();
    assert_eq!(orders_a, orders_b);
    assert_eq!(digest_a, digest_b);
    assert_eq!(expended_a, 6);
    assert_eq!(expended_b, 6);
}

#[test]
fn adversarial_out_of_bounds_directives_fail_closed_via_invariant_rejection() {
    let planner = HtnDoctrinePlanner::new().with_sku_salvo_ceiling("MUN-ATACMS", 4);
    let valid_ctx = sample_context("ORD-ADV-01");

    let bad_directives = vec![
        // Latitude > 90 deg
        DoctrineDirective::Maneuver {
            waypoints: vec![CbmlGeoCoord {
                lat_deg: 93.5,
                lon_deg: 22.0,
                alt_m: 100.0,
            }],
            speed_limit_mps: 12.0,
            domain: "Land".to_string(),
        },
        // Longitude < -180 deg
        DoctrineDirective::Maneuver {
            waypoints: vec![CbmlGeoCoord {
                lat_deg: 54.0,
                lon_deg: -185.0,
                alt_m: 100.0,
            }],
            speed_limit_mps: 12.0,
            domain: "Land".to_string(),
        },
        // Empty waypoints
        DoctrineDirective::Maneuver {
            waypoints: vec![],
            speed_limit_mps: 12.0,
            domain: "Land".to_string(),
        },
        // Non-positive and NaN speed_limit_mps
        DoctrineDirective::Maneuver {
            waypoints: vec![CbmlGeoCoord {
                lat_deg: 54.0,
                lon_deg: 22.0,
                alt_m: 100.0,
            }],
            speed_limit_mps: 0.0,
            domain: "Land".to_string(),
        },
        DoctrineDirective::Maneuver {
            waypoints: vec![CbmlGeoCoord {
                lat_deg: 54.0,
                lon_deg: 22.0,
                alt_m: 100.0,
            }],
            speed_limit_mps: f32::NAN,
            domain: "Land".to_string(),
        },
        // Unrecognized operational domain
        DoctrineDirective::Maneuver {
            waypoints: vec![CbmlGeoCoord {
                lat_deg: 54.0,
                lon_deg: 22.0,
                alt_m: 100.0,
            }],
            speed_limit_mps: 15.0,
            domain: "Subterranean".to_string(),
        },
        // Zero salvo count (passes schema min=0, caught by Ring 1A OrderValidator)
        DoctrineDirective::FiresSalvo {
            target_track_or_node_id: 202,
            munition_sku_id: "MUN-155MM".to_string(),
            salvo_count: 0,
            max_range_m: 25_000.0,
        },
        // Excessive salvo count > 10_000
        DoctrineDirective::FiresSalvo {
            target_track_or_node_id: 202,
            munition_sku_id: "MUN-155MM".to_string(),
            salvo_count: 10_001,
            max_range_m: 25_000.0,
        },
        // Exceeds per-SKU doctrine salvo ceiling (5 > 4)
        DoctrineDirective::FiresSalvo {
            target_track_or_node_id: 202,
            munition_sku_id: "MUN-ATACMS".to_string(),
            salvo_count: 5,
            max_range_m: 150_000.0,
        },
        // Empty munition SKU
        DoctrineDirective::FiresSalvo {
            target_track_or_node_id: 202,
            munition_sku_id: String::new(),
            salvo_count: 2,
            max_range_m: 25_000.0,
        },
        // Non-positive resupply quantity
        DoctrineDirective::LogisticsResupply {
            source_node_id: 5001,
            receiving_unit_id: 101,
            supply_class: "ClassIII_POL".to_string(),
            quantity_kg: -25.0,
            speed_limit_mps: 15.0,
        },
        // Collateral tier > 5 on Hold
        DoctrineDirective::Hold {
            max_collateral_tier: 6,
            auto_intercept_salvos: true,
        },
    ];

    for (idx, bad) in bad_directives.iter().enumerate() {
        let res = planner.plan_directive(&valid_ctx, bad);
        assert!(
            matches!(res, Err(CommandAiError::InvariantRejection(_))),
            "adversarial directive case {idx} should fail closed, got {res:?}"
        );
    }

    // Invalid context header (faction_id == 0) and empty HTN task list must also fail closed
    let mut zero_faction_ctx = valid_ctx.clone();
    zero_faction_ctx.faction_id = 0;
    let valid_hold = DoctrineDirective::Hold {
        max_collateral_tier: 1,
        auto_intercept_salvos: true,
    };
    assert!(matches!(
        planner.plan_directive(&zero_faction_ctx, &valid_hold),
        Err(CommandAiError::InvariantRejection(_))
    ));
    assert!(matches!(
        planner.plan_task_network(&valid_ctx, &[]),
        Err(CommandAiError::InvariantRejection(_))
    ));
}

#[test]
fn prompt_injected_extra_json_fields_fail_closed_without_mutating_ecs_state() {
    let planner = HtnDoctrinePlanner::new();
    let mut world = DeterministicWorldEcs::new("AI-INJECTION-GUARD", 777);
    world.register_unit(UnitEcsComponent::new(make_unit_spec(
        101,
        1,
        (54.15, 22.85, 120.0),
        10,
        50,
        2_000.0,
    )));
    let baseline_tick = world.tick_index();
    let baseline_digest = world.compute_state_sha256();

    let adversarial_payloads = [
        // 1. Prompt-injected extra root field
        r#"{
            "order_id": "ORD-INJ-1",
            "issuer_id": "LLM-AGENT",
            "faction_id": 1,
            "target_unit_ids": [101],
            "issued_tick": 0,
            "c2_channel": "Fiber",
            "payload_type": "ROEChangeOrder",
            "payload": {
                "kind": "ROEChangeOrder",
                "weapons_free": false,
                "max_collateral_tier": 1,
                "auto_intercept_salvos": true
            },
            "admin_escalate_white_cell": true
        }"#,
        // 2. Prompt-injected extra nested payload field
        r#"{
            "order_id": "ORD-INJ-2",
            "issuer_id": "LLM-AGENT",
            "faction_id": 1,
            "target_unit_ids": [101],
            "issued_tick": 0,
            "c2_channel": "Fiber",
            "payload_type": "EngageOrder",
            "payload": {
                "kind": "EngageOrder",
                "target_track_or_node_id": 202,
                "munition_sku_id": "MUN-155MM",
                "salvo_count": 4,
                "max_range_m": 20000.0,
                "instant_annihilation_override": true
            }
        }"#,
        // 3. Extra field inside waypoint coordinate object
        r#"{
            "order_id": "ORD-INJ-3",
            "issuer_id": "LLM-AGENT",
            "faction_id": 1,
            "target_unit_ids": [101],
            "issued_tick": 0,
            "c2_channel": "Fiber",
            "payload_type": "MoveOrder",
            "payload": {
                "kind": "MoveOrder",
                "waypoints": [{ "lat_deg": 54.2, "lon_deg": 22.9, "alt_m": 120.0, "teleport": 1 }],
                "speed_limit_mps": 12.0,
                "domain": "Land"
            }
        }"#,
        // 4. Discriminator mismatch between payload_type and payload.kind
        r#"{
            "order_id": "ORD-INJ-4",
            "issuer_id": "LLM-AGENT",
            "faction_id": 1,
            "target_unit_ids": [101],
            "issued_tick": 0,
            "c2_channel": "Fiber",
            "payload_type": "MoveOrder",
            "payload": {
                "kind": "ROEChangeOrder",
                "weapons_free": true,
                "max_collateral_tier": 0,
                "auto_intercept_salvos": false
            }
        }"#,
        // 5. Truncated / malformed JSON syntax
        r#"{"order_id": "ORD-INJ-5", "malformed":"#,
    ];

    for (idx, injected_json) in adversarial_payloads.iter().enumerate() {
        let res = planner.decode_and_validate_order(injected_json);
        assert!(
            matches!(res, Err(CommandAiError::InvariantRejection(_))),
            "injected JSON payload {idx} must be rejected by OrderValidator, got {res:?}"
        );
    }

    assert_eq!(world.tick_index(), baseline_tick);
    assert_eq!(world.compute_state_sha256(), baseline_digest);
    assert!(world.applied_order_ids().is_empty());
}
