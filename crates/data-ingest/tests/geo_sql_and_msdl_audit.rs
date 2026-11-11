use data_ingest::{verify_postgres_ddl_ast, DUCKDB_INIT_SQL};
use polemos_schemas::{validate_msdl_scenario_json, CbmlOrderEnvelope, CbmlOrderPayload};
use sim_core::{
    DeterministicWorldEcs, EngagementTelemetryRecord, LanchesterLaw, SalvoWeaponProfile,
    TelemetryStore, UnitEcsComponent, UnitInitSpec,
};
use sim_geodesy::{GeodesicSolver, Wgs84Coord, Wgs84GeodesicSolver};
use sim_invariants::OrderValidator;

#[test]
fn verifies_postgres_postgis_geography_and_timescaledb_ddl_ast() {
    let report = verify_postgres_ddl_ast().expect("parse and verify postgres 0001_init.sql");
    assert!(report.statement_count >= 14);
    assert!(
        report.pointz_geography_columns >= 3,
        "expected GEOGRAPHY(PointZ, 4326) on scenario_units, infrastructure_nodes, and sim_tick_states"
    );
    assert_eq!(report.linestringz_geography_columns, 1);
    assert!(report.has_commercial_license_gate);
    assert_eq!(
        report.hypertable_registrations,
        vec![
            "sim_tick_states".to_string(),
            "sim_combat_events".to_string(),
            "sim_supply_ledger".to_string()
        ]
    );
}

#[test]
fn executes_duckdb_olap_telemetry_ddl_and_inserts_ellipsoid_ranges() {
    let mut store =
        sim_analytics::DuckDbTelemetryStore::open_in_memory().expect("init in-memory DuckDB");

    // Ensure DuckDB DDL explicitly prohibits planar ST_Distance on geographic lat/lon
    assert!(!DUCKDB_INIT_SQL.to_uppercase().contains("ST_DISTANCE("));

    let p1 = Wgs84Coord::new(54.15, 22.85, 135.0).expect("valid origin");
    let p2 = Wgs84Coord::new(54.22, 22.95, 140.0).expect("valid target");
    let chord_range_m = p1.to_ecef().chord_distance_m(&p2.to_ecef());

    let records = vec![EngagementTelemetryRecord {
        run_id: "MC-RUN-0001".to_string(),
        tick_index: 15,
        shooter_entity_id: 1001,
        target_entity_id: 2001,
        munition_sku_id: "MUN-120MM-APFSDS".to_string(),
        geodesic_range_m: chord_range_m,
        hit_probability: 0.78,
        kills_inflicted: 2,
    }];

    let count = store
        .append_engagement_telemetry(&records)
        .expect("insert engagement telemetry into DuckDB");
    assert_eq!(count, 1);

    let queried_kills: i64 = store
        .connection()
        .query_row(
            "SELECT SUM(kills_inflicted) FROM mc_engagement_telemetry WHERE run_id = 'MC-RUN-0001'",
            [],
            |row| row.get(0),
        )
        .expect("aggregate kills in DuckDB");
    assert_eq!(queried_kills, 2);
}

#[test]
fn validates_canonical_siso_msdl_scenario_fixture_and_rejects_invalid_sidc() {
    let valid_msdl_fixture = r#"{
      "ScenarioId": {
        "name": "Baltic Corridor Defense",
        "version": "1.0.0",
        "modification_date": "2026-11-10",
        "security_classification": "EXERCISE_ONLY"
      },
      "Options": {
        "coordinate_system": "WGS84_GDC",
        "symbology_standard": "MIL_STD_2525E",
        "sim_epoch_iso": "2026-11-10T06:00:00Z"
      },
      "ForceSides": [
        {
          "object_handle": "FS-BLUE",
          "faction_id": 1,
          "name": "Blue Coalition",
          "allegiance": "BLUE"
        },
        {
          "object_handle": "FS-RED",
          "faction_id": 2,
          "name": "Red Opposing Force",
          "allegiance": "RED"
        }
      ],
      "Organizations": {
        "Units": [
          {
            "object_handle": "UNIT-1-ARM-BDE",
            "unit_id": 1001,
            "force_side_handle": "FS-BLUE",
            "name": "1st Armored Brigade",
            "sidc_2525e": "10031000161211000000",
            "echelon": "BRIGADE",
            "location_wgs84": {
              "lat_deg": 54.15,
              "lon_deg": 22.85,
              "alt_m": 135.0
            },
            "readiness_pct": 0.95,
            "cohesion_pct": 0.92
          }
        ]
      },
      "EquipmentItems": [
        {
          "object_handle": "EQ-M1A2-01",
          "owner_unit_handle": "UNIT-1-ARM-BDE",
          "platform_code": "PLT-M1A2",
          "hull_count": 42,
          "fuel_kg": 79800.0
        }
      ],
      "Installations": [
        {
          "node_id": 5001,
          "name": "Suwalki Forward Supply Depot",
          "node_type": "DEPOT",
          "location_wgs84": {
            "lat_deg": 54.10,
            "lon_deg": 22.93,
            "alt_m": 142.0
          },
          "max_throughput_tons_day": 1200.0,
          "structural_hp": 1.0
        }
      ],
      "Overlays": [
        {
          "overlay_id": "OVL-PHASE-LINES",
          "name": "Operational Phase Lines",
          "control_measures": [
            {
              "measure_id": "PL-ALPHA",
              "measure_type": "PHASE_LINE",
              "vertices": [
                { "lat_deg": 54.0, "lon_deg": 22.5, "alt_m": 120.0 },
                { "lat_deg": 54.5, "lon_deg": 23.0, "alt_m": 130.0 }
              ]
            }
          ]
        }
      ]
    }"#;

    let parsed = validate_msdl_scenario_json(valid_msdl_fixture)
        .expect("valid SISO MSDL scenario should pass msdl_scenario.schema.json");
    assert_eq!(parsed["ScenarioId"]["name"], "Baltic Corridor Defense");

    // Mutate SIDC to an invalid short string and verify rejection
    let invalid_msdl = valid_msdl_fixture.replace("10031000161211000000", "BAD-SIDC");
    assert!(
        validate_msdl_scenario_json(&invalid_msdl).is_err(),
        "invalid 2525E SIDC must be rejected by msdl_scenario.schema.json"
    );
}

#[test]
fn sim_core_salvo_and_lanchester_geodesic_telemetry_persists_to_duckdb_olap() {
    let mut world = DeterministicWorldEcs::new("MC-PHASE2-ELLIPSOID-01", 0x7711_2233_4455_6688);
    let blue_pos = Wgs84Coord::new(54.1500, 22.8500, 135.0).unwrap();
    let red_pos = Wgs84Coord::new(54.2850, 23.0400, 148.0).unwrap();
    let expected_vincenty_m = Wgs84GeodesicSolver.inverse_geodesic_distance_m(blue_pos, red_pos);

    world.register_unit(UnitEcsComponent::new(UnitInitSpec {
        entity_id: 101,
        faction_id: 1,
        sidc_2525e: "10031000161211000000".to_string(),
        position: blue_pos,
        readiness_pct: 0.96,
        cohesion_pct: 0.94,
        fuel_kg: 12_000.0,
        hull_count: 14,
        munition_rounds: 240,
    }));
    world.register_unit(UnitEcsComponent::new(UnitInitSpec {
        entity_id: 202,
        faction_id: 2,
        sidc_2525e: "10061000161211000000".to_string(),
        position: red_pos,
        readiness_pct: 0.90,
        cohesion_pct: 0.88,
        fuel_kg: 11_000.0,
        hull_count: 14,
        munition_rounds: 200,
    }));
    world.register_weapon_profile(SalvoWeaponProfile {
        munition_sku_id: "MUN-ATACMS-BLK1A".to_string(),
        max_range_m: 165_000.0,
        base_pk: 0.75,
        defender_intercept_pk: 0.20,
        defender_intercepts_per_hull: 1,
        suppression_per_leaker: 0.05,
    });

    let engage_order = OrderValidator::validate(CbmlOrderEnvelope {
        order_id: "ORD-SALVO-01".to_string(),
        issuer_id: "BLUE-FIRES-CELL".to_string(),
        faction_id: 1,
        target_unit_ids: vec![101],
        issued_tick: 0,
        c2_channel: "Fiber".to_string(),
        payload_type: "EngageOrder".to_string(),
        payload: CbmlOrderPayload::EngageOrder {
            target_track_or_node_id: 202,
            munition_sku_id: "MUN-ATACMS-BLK1A".to_string(),
            salvo_count: 8,
            max_range_m: 150_000.0,
        },
    })
    .expect("valid engage order");

    world
        .apply_validated_order(&engage_order)
        .expect("enqueue salvo");
    world.step_tick();

    world
        .adjudicate_lanchester_engagement(
            101,
            202,
            LanchesterLaw::AimedSquare,
            0.0012,
            0.0009,
            120.0,
        )
        .expect("operational Lanchester step");

    let telemetry = world.drain_engagement_telemetry();
    assert_eq!(telemetry.len(), 3);
    for rec in &telemetry {
        assert!(
            (rec.geodesic_range_m - expected_vincenty_m).abs() < 1e-6,
            "telemetry must store exact WGS-84 ellipsoid geodesic distance ({expected_vincenty_m}), got {}",
            rec.geodesic_range_m
        );
    }

    let mut store =
        sim_analytics::DuckDbTelemetryStore::open_in_memory().expect("open DuckDB telemetry store");
    let inserted = store
        .append_engagement_telemetry(&telemetry)
        .expect("persist Phase 2 telemetry into DuckDB");
    assert_eq!(inserted, 3);

    let (row_count, mean_range_m): (i64, f64) = store
        .connection()
        .query_row(
            "SELECT COUNT(*), AVG(geodesic_range_m) FROM mc_engagement_telemetry WHERE run_id = 'MC-PHASE2-ELLIPSOID-01'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("query DuckDB OLAP aggregates");
    assert_eq!(row_count, 3);
    assert!((mean_range_m - expected_vincenty_m).abs() < 1e-5);
}
