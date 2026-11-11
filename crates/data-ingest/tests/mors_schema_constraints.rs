use data_ingest::SqlitePortfolioStore;
use rusqlite::params;
use sim_core::{DatasetProvenanceRecord, PortfolioStore, ScenarioUnitRecord};
use sim_geodesy::Wgs84Coord;
use sim_invariants::{ConservationGate, ConservedMassSnapshot, MorsConservationVerifier};

#[test]
fn mors_sqlite_schema_constraints_and_rtree_spatial_triggers() {
    let mut store = SqlitePortfolioStore::open_in_memory().expect("init in-memory sqlite");

    // 1. Valid provenance registration
    let valid_prov = DatasetProvenanceRecord {
        provenance_id: "PROV-OPEN-01".to_string(),
        source_name: "Open Defense Reference".to_string(),
        source_version: "2026.11".to_string(),
        license_tier: "CC_BY".to_string(),
        commercial_build_allowed: true,
    };
    store
        .register_provenance(&valid_prov)
        .expect("register valid CC_BY provenance");

    // 2. Persona 5 Licensing Gate: NON_COMMERCIAL_RESTRICTED + commercial_build_allowed=TRUE must fail
    let illegal_prov = DatasetProvenanceRecord {
        provenance_id: "PROV-SIPRI-ILLEGAL".to_string(),
        source_name: "SIPRI Arms Transfers".to_string(),
        source_version: "2026.1".to_string(),
        license_tier: "NON_COMMERCIAL_RESTRICTED".to_string(),
        commercial_build_allowed: true,
    };
    assert!(
        store.register_provenance(&illegal_prov).is_err(),
        "SQLite chk_license_commercial_gate must reject NON_COMMERCIAL_RESTRICTED with commercial_build_allowed=1"
    );

    // 3. Persona 1 MORS Constraint: non-positive mass_kg <= 0 must fail
    let bad_mass = store.connection().execute(
        "INSERT INTO reference_platforms (
            platform_code, display_name, domain, mass_kg, max_speed_mps,
            combat_range_km, fuel_cap_kg, unit_replacement_cost,
            rcs_m2_json, ir_sig_json, armor_rating_json, provenance_id
        ) VALUES ('PLT-BAD-MASS', 'Invalid Tank', 'Land', 0.0, 20.0, 450.0, 1500.0, 5000000.0, '{}', '{}', '{}', 'PROV-OPEN-01')",
        [],
    );
    assert!(
        bad_mass.is_err(),
        "non-positive mass_kg must fail CHECK constraint"
    );

    // Insert valid reference platform
    store
        .connection()
        .execute(
            "INSERT INTO reference_platforms (
                platform_code, display_name, domain, mass_kg, max_speed_mps,
                combat_range_km, fuel_cap_kg, unit_replacement_cost,
                rcs_m2_json, ir_sig_json, armor_rating_json, provenance_id
            ) VALUES ('PLT-M1A2', 'M1A2 Main Battle Tank', 'Land', 64800.0, 18.8, 426.0, 1900.0, 8900000.0, '{}', '{}', '{}', 'PROV-OPEN-01')",
            [],
        )
        .expect("insert valid platform");

    // 4. Persona 1 MORS Constraint: pk_base > 1.0 must fail
    let bad_pk = store.connection().execute(
        "INSERT INTO reference_weapons_munitions (
            munition_sku_id, display_name, guidance_type, kinematic_range_km,
            cruise_mach, pk_base, salvo_rof_rpm, cep_m, unit_cost,
            production_lead_days, provenance_id
        ) VALUES ('MUN-BAD-PK', 'Impossible Shell', 'BALLISTIC', 4.0, 4.5, 1.25, 10.0, 1.5, 9000.0, 30.0, 'PROV-OPEN-01')",
        [],
    );
    assert!(bad_pk.is_err(), "pk_base > 1.0 must fail CHECK constraint");

    // Insert valid munition
    store
        .connection()
        .execute(
            "INSERT INTO reference_weapons_munitions (
                munition_sku_id, display_name, guidance_type, kinematic_range_km,
                cruise_mach, pk_base, salvo_rof_rpm, cep_m, unit_cost,
                production_lead_days, provenance_id
            ) VALUES ('MUN-120MM-APFSDS', '120mm Sabot', 'KINETIC', 4.0, 4.8, 0.82, 8.0, 0.8, 8500.0, 14.0, 'PROV-OPEN-01')",
            [],
        )
        .expect("insert valid munition");

    // 5. Persona 1 MORS Constraint: negative magazine_qty < 0 must fail
    let bad_magazine = store.connection().execute(
        "INSERT INTO platform_loadouts (platform_code, munition_sku_id, magazine_qty, reload_time_s)
         VALUES ('PLT-M1A2', 'MUN-120MM-APFSDS', -5, 6.0)",
        [],
    );
    assert!(
        bad_magazine.is_err(),
        "negative magazine_qty must fail CHECK constraint"
    );

    // Insert valid scenario
    store
        .connection()
        .execute(
            "INSERT INTO scenarios (scenario_id, scenario_name, msdl_version, sim_epoch_utc, provenance_id)
             VALUES ('SCEN-SUWALKI-01', 'Suwalki Gap Exercise', '1.0', '2026-11-10T00:00:00Z', 'PROV-OPEN-01')",
            [],
        )
        .expect("insert valid scenario");

    // 6. Persona 1 MORS Constraint: readiness_pct < 0.0 must fail
    let bad_readiness = store.connection().execute(
        "INSERT INTO scenario_units (
            unit_id, scenario_id, faction_id, unit_name, sidc_2525e,
            platform_code, hull_count, readiness_pct, cohesion_pct,
            fuel_kg, lat_deg, lon_deg, alt_m
        ) VALUES (501, 'SCEN-SUWALKI-01', 1, 'Bad Readiness Co', '10031000161211000000',
                  'PLT-M1A2', 14, -0.15, 0.9, 5000.0, 54.10, 22.90, 140.0)",
        [],
    );
    assert!(
        bad_readiness.is_err(),
        "readiness_pct < 0.0 must fail CHECK constraint"
    );

    // 7. Insert valid units and verify R-Tree spatial triggers (INSERT, UPDATE, DELETE)
    let unit_a = ScenarioUnitRecord {
        unit_id: 1001,
        scenario_id: "SCEN-SUWALKI-01".to_string(),
        faction_id: 1,
        sidc_2525e: "10031000161211000000".to_string(),
        position: Wgs84Coord::new(54.15, 22.85, 135.0).expect("valid coord"),
        readiness_pct: 0.95,
        cohesion_pct: 0.92,
    };
    let unit_b = ScenarioUnitRecord {
        unit_id: 1002,
        scenario_id: "SCEN-SUWALKI-01".to_string(),
        faction_id: 2,
        sidc_2525e: "10061000161211000000".to_string(),
        position: Wgs84Coord::new(50.00, 30.00, 180.0).expect("valid coord"),
        readiness_pct: 0.88,
        cohesion_pct: 0.85,
    };

    store.upsert_scenario_unit(&unit_a).expect("insert unit_a");
    store.upsert_scenario_unit(&unit_b).expect("insert unit_b");

    let suwalki_hits = store
        .query_units_in_bbox(54.0, 54.5, 22.5, 23.5)
        .expect("query suwalki bbox");
    assert_eq!(suwalki_hits.len(), 1);
    assert_eq!(suwalki_hits[0].unit_id, 1001);

    // Update unit_a coordinates outside the Suwalki bbox and confirm R-Tree trigger updates
    store
        .connection()
        .execute(
            "UPDATE scenario_units SET lat_deg = ?1, lon_deg = ?2 WHERE unit_id = 1001",
            params![52.2297f64, 21.0122f64],
        )
        .expect("update unit_a position");

    let suwalki_after_move = store
        .query_units_in_bbox(54.0, 54.5, 22.5, 23.5)
        .expect("query suwalki bbox after update");
    assert!(suwalki_after_move.is_empty());

    let warsaw_hits = store
        .query_units_in_bbox(52.0, 52.5, 20.8, 21.2)
        .expect("query warsaw bbox");
    assert_eq!(warsaw_hits.len(), 1);
    assert_eq!(warsaw_hits[0].unit_id, 1001);
}

#[test]
fn mors_disaggregation_conserves_hulls_fuel_and_munitions() {
    let verifier = MorsConservationVerifier;
    let battalion = ConservedMassSnapshot {
        hull_count: 42,
        total_munition_rounds: 1_680,
        total_fuel_kg: 79_800.0,
    };
    let companies = [
        ConservedMassSnapshot {
            hull_count: 14,
            total_munition_rounds: 560,
            total_fuel_kg: 26_600.0,
        },
        ConservedMassSnapshot {
            hull_count: 14,
            total_munition_rounds: 560,
            total_fuel_kg: 26_600.0,
        },
        ConservedMassSnapshot {
            hull_count: 14,
            total_munition_rounds: 560,
            total_fuel_kg: 26_600.0,
        },
    ];

    assert!(verifier
        .verify_scale_transition_conservation(battalion, &companies)
        .is_ok());

    let phantom_hull_companies = [
        companies[0],
        companies[1],
        ConservedMassSnapshot {
            hull_count: 15,
            ..companies[2]
        },
    ];
    assert!(verifier
        .verify_scale_transition_conservation(battalion, &phantom_hull_companies)
        .is_err());
}
