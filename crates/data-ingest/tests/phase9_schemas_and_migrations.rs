use duckdb::Connection as DuckConnection;
use polemos_schemas::{
    resolve_competing_sourced_values, validate_coalition_scenario_json,
    validate_country_profile_json, validate_data_manifest_json, validate_force_inventory_json,
    validate_sourced_value_json, DataSourceTier, SelectionRuleKind, SourceConfidence, SourcedValue,
};
use rusqlite::Connection as SqliteConnection;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

const PG_0001: &str = include_str!("../../../packages/schemas/sql/postgres/0001_init.sql");
const PG_0002: &str =
    include_str!("../../../packages/schemas/sql/postgres/0002_provenance_redistribution.sql");
const SQLITE_0001: &str = include_str!("../../../packages/schemas/sql/sqlite/0001_init.sql");
const SQLITE_0002: &str =
    include_str!("../../../packages/schemas/sql/sqlite/0002_provenance_redistribution.sql");
const DUCK_0001: &str =
    include_str!("../../../packages/schemas/sql/duckdb/0001_telemetry_olap.sql");
const DUCK_0002: &str =
    include_str!("../../../packages/schemas/sql/duckdb/0002_provenance_redistribution.sql");

#[test]
fn validates_phase9_draft_2020_12_json_schemas_and_rejects_unsourced_or_restricted_bundles() {
    let valid_sv = r#"{
        "value": 1328000,
        "low": 1300000,
        "high": 1350000,
        "source_id": "SRC-CIA-WFB-2026",
        "locator": "north-america/us.json#Military_and_Security",
        "retrieved_on": "2026-11-12",
        "confidence": "High",
        "tier": "BUNDLED",
        "as_of_year": 2025
    }"#;
    let sv = validate_sourced_value_json(valid_sv).expect("valid SourcedValue fixture");
    assert_eq!(sv.source_id, "SRC-CIA-WFB-2026");

    // GWS-5: empty source_id or inverted interval must fail
    let bad_sv_unsourced = valid_sv.replace("SRC-CIA-WFB-2026", "");
    assert!(validate_sourced_value_json(&bad_sv_unsourced).is_err());
    let bad_sv_bounds = valid_sv.replace("\"low\": 1300000", "\"low\": 1400000");
    assert!(validate_sourced_value_json(&bad_sv_bounds).is_err());

    let valid_profile = format!(
        r#"{{
        "iso3": "USA",
        "name": "United States",
        "region": "North America",
        "cow_ccode": 2,
        "gw_code": 2,
        "capital_lat_deg": 38.8951,
        "capital_lon_deg": -77.0364,
        "as_of_year": 2025,
        "is_stale_snapshot": true,
        "national_resources": {{
            "population": {valid_sv},
            "gdp_usd": {valid_sv}
        }},
        "national_performance": {{
            "mobilization_capacity": {{
                "value": 0.85, "low": 0.75, "high": 0.92,
                "source_id": "SRC-USGOV-CRS-DOD", "locator": "CRS-IF10548",
                "retrieved_on": "2026-11-12", "confidence": "Likely", "tier": "ANALYST_AUTHORED"
            }},
            "c2_readiness_index": {{
                "value": 0.90, "low": 0.82, "high": 0.95,
                "source_id": "SRC-USGOV-CRS-DOD", "locator": "CRS-IF10548",
                "retrieved_on": "2026-11-12", "confidence": "Likely", "tier": "ANALYST_AUTHORED"
            }}
        }},
        "military_capability": {{
            "active_personnel": {valid_sv},
            "military_expenditure_pct_gdp": {{
                "value": 3.4, "low": 3.2, "high": 3.6,
                "source_id": "SRC-CIA-WFB-2026", "locator": "north-america/us.json#Military_expenditures",
                "retrieved_on": "2026-11-12", "confidence": "High", "tier": "BUNDLED"
            }}
        }},
        "service_branches": ["US Army", "US Navy", "US Air Force", "US Marine Corps"],
        "deterrence_posture": {{
            "posture": "IndependentDeterrent",
            "umbrella_guarantor_iso3": null,
            "existential_threat_threshold": {{
                "value": 0.55, "low": 0.45, "high": 0.65,
                "source_id": "SRC-RAND-METHODS", "locator": "10.7249/RR3144",
                "retrieved_on": "2026-11-12", "confidence": "Likely", "tier": "ANALYST_AUTHORED"
            }},
            "doctrine_note": "Strategic deterrent precludes conventional capitulation under existential homeland threat (D-019).",
            "source_id": "SRC-USGOV-CRS-DOD",
            "locator": "NPT-Depositary-1970",
            "retrieved_on": "2026-11-12"
        }}
    }}"#
    );
    let prof = validate_country_profile_json(&valid_profile).expect("valid CountryProfile");
    assert_eq!(prof.iso3, "USA");

    let valid_inventory = r#"{
        "iso3": "POL",
        "as_of_year": 2025,
        "entries": [
            {
                "equipment_class": "MainBattleTank",
                "platform_label": "M1A2 SEPv3 / K2 / Leopard 2PL",
                "inventory_count": {
                    "value": 360, "low": 320, "high": 400,
                    "source_id": "SRC-USGOV-CRS-DOD", "locator": "CRS-R47800#Table2",
                    "retrieved_on": "2026-11-12", "confidence": "Likely", "tier": "ANALYST_AUTHORED"
                },
                "readiness_rate": {
                    "value": 0.82, "low": 0.72, "high": 0.90,
                    "source_id": "SRC-USGOV-CRS-DOD", "locator": "CRS-R47800#Readiness",
                    "retrieved_on": "2026-11-12", "confidence": "Likely", "tier": "ANALYST_AUTHORED"
                }
            }
        ]
    }"#;
    let inv = validate_force_inventory_json(valid_inventory).expect("valid ForceInventory");
    assert_eq!(inv.entries.len(), 1);

    let valid_manifest = r#"{
        "manifest_version": "1.0.0",
        "generated_at": "2026-11-12T18:30:00Z",
        "selection_rule": "TierPrecedenceMostRecent",
        "datasets": [
            {
                "dataset_id": "SRC-CIA-WFB-2026",
                "source_name": "CIA World Factbook Final Edition",
                "source_version": "2026.01",
                "source_uri": "https://www.cia.gov/stories/story/spotlighting-the-world-factbook-as-we-bid-a-fond-farewell/",
                "license_tier": "PUBLIC_DOMAIN",
                "commercial_build_allowed": false,
                "redistribution_allowed": true,
                "storage_scope": "BUNDLED",
                "sha256_hex": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
                "attribution_notice": "US Government Public Domain (17 U.S.C. 105); CIA seal excluded."
            },
            {
                "dataset_id": "SRC-COW-NMC-V7",
                "source_name": "COW National Material Capabilities",
                "source_version": "7.0",
                "source_uri": "https://correlatesofwar.org/data-sets/national-material-capabilities/",
                "license_tier": "NON_COMMERCIAL_RESTRICTED",
                "commercial_build_allowed": false,
                "redistribution_allowed": false,
                "storage_scope": "LOCAL_ONLY",
                "sha256_hex": "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
                "attribution_notice": "Singer, Bremer, and Stuckey (1972), NMC v7.0."
            }
        ]
    }"#;
    validate_data_manifest_json(valid_manifest).expect("valid DataManifest");

    // GWS-2: restricted dataset marked BUNDLED must be rejected
    let illegal_manifest = valid_manifest.replace(
        "\"storage_scope\": \"LOCAL_ONLY\"",
        "\"storage_scope\": \"BUNDLED\"",
    );
    assert!(validate_data_manifest_json(&illegal_manifest).is_err());

    let valid_scenario = format!(
        r#"{{
        "scenario_id": "COAL-BALTIC-2026",
        "name": "Baltic Allied Deterrence Exercise",
        "security_classification": "UNCLASSIFIED",
        "session_purpose": "SystemExploration",
        "theater_ref": "suwalki_baltic",
        "start_date": "2026-11-12",
        "as_of_year": 2025,
        "master_seed": 424242,
        "sides": [
            {{
                "side_id": "SIDE-A",
                "name": "Allied Baltic Task Force",
                "faction_id": 1,
                "lead_nation": "POL",
                "members": ["POL", "LTU", "USA"],
                "commitments": [
                    {{ "iso3": "POL", "front_id": "SUWALKI", "equipment_class": "MainBattleTank", "committed_share": 0.6 }}
                ],
                "interoperability_factor": {{
                    "value": 0.92, "low": 0.85, "high": 0.97,
                    "source_id": "SRC-RAND-METHODS", "locator": "10.7249/RR1253",
                    "retrieved_on": "2026-11-12", "confidence": "Likely", "tier": "ANALYST_AUTHORED"
                }},
                "will_to_fight_breakpoint": {{
                    "value": 0.35, "low": 0.25, "high": 0.45,
                    "source_id": "SRC-RAND-METHODS", "locator": "10.7249/RR2341",
                    "retrieved_on": "2026-11-12", "confidence": "Likely", "tier": "ANALYST_AUTHORED"
                }}
            }},
            {{
                "side_id": "SIDE-B",
                "name": "Opposing Grouping",
                "faction_id": 2,
                "lead_nation": "RUS",
                "members": ["RUS"],
                "commitments": [
                    {{ "iso3": "RUS", "front_id": "SUWALKI", "equipment_class": "MainBattleTank", "committed_share": 0.4 }}
                ],
                "interoperability_factor": {{
                    "value": 0.88, "low": 0.78, "high": 0.94,
                    "source_id": "SRC-RAND-METHODS", "locator": "10.7249/RRA2031-1",
                    "retrieved_on": "2026-11-12", "confidence": "Likely", "tier": "ANALYST_AUTHORED"
                }},
                "will_to_fight_breakpoint": {{
                    "value": 0.40, "low": 0.30, "high": 0.50,
                    "source_id": "SRC-RAND-METHODS", "locator": "10.7249/RR2341",
                    "retrieved_on": "2026-11-12", "confidence": "Likely", "tier": "ANALYST_AUTHORED"
                }}
            }}
        ],
        "neutrals": ["SWE"],
        "data_manifest": {valid_manifest}
    }}"#
    );
    let scen = validate_coalition_scenario_json(&valid_scenario).expect("valid CoalitionScenario");
    assert_eq!(scen.sides.len(), 2);

    // GWS-3: non-UNCLASSIFIED classification must fail
    let classified_attempt = valid_scenario.replace("UNCLASSIFIED", "SECRET");
    assert!(validate_coalition_scenario_json(&classified_attempt).is_err());
}

#[test]
fn applies_migration_0002_and_enforces_chk_redistribution_gate_across_all_three_engines() {
    // 1. PostgreSQL AST verification (0001 + 0002)
    let pg_dialect = PostgreSqlDialect {};
    let stmts_0001 = Parser::parse_sql(&pg_dialect, PG_0001).expect("parse PG 0001");
    let stmts_0002 = Parser::parse_sql(&pg_dialect, PG_0002).expect("parse PG 0002");
    assert!(!stmts_0001.is_empty());
    assert!(stmts_0002.len() >= 7);
    let pg_norm = PG_0002.to_uppercase();
    assert!(pg_norm.contains("CHK_REDISTRIBUTION_GATE"));
    assert!(pg_norm.contains("CHK_LICENSE_COMMERCIAL_GATE"));
    assert!(pg_norm.contains("PROPRIETARY_SUBSCRIPTION"));
    assert!(pg_norm.contains("PERMISSION_REQUIRED"));
    assert!(pg_norm.contains("CC0"));
    assert!(pg_norm.contains("CC_BY_SA"));

    // 2. SQLite live execution (0001 -> seed row -> 0002 rebuild -> constraint verification)
    let sq = SqliteConnection::open_in_memory().expect("open sqlite");
    sq.execute_batch(SQLITE_0001).expect("apply sqlite 0001");
    sq.execute(
        "INSERT INTO dataset_provenance (
            provenance_id, source_name, source_version, source_uri,
            license_tier, commercial_build_allowed, attribution_notice
        ) VALUES ('PROV-WFB', 'CIA Factbook', '2026', 'https://cia.gov', 'PUBLIC_DOMAIN', 0, 'PD')",
        [],
    )
    .expect("seed 0001 row");
    sq.execute_batch(SQLITE_0002)
        .expect("apply sqlite 0002 rebuild");

    // Existing row migrated cleanly to BUNDLED
    let migrated_scope: String = sq
        .query_row(
            "SELECT storage_scope FROM dataset_provenance WHERE provenance_id = 'PROV-WFB'",
            [],
            |r| r.get(0),
        )
        .expect("query migrated row");
    assert_eq!(migrated_scope, "BUNDLED");

    // Valid LOCAL_ONLY COW row passes
    sq.execute(
        "INSERT INTO dataset_provenance (
            provenance_id, source_name, source_version, source_uri,
            license_tier, commercial_build_allowed, redistribution_allowed, storage_scope, attribution_notice
        ) VALUES ('PROV-COW', 'COW NMC', '7.0', 'https://correlatesofwar.org', 'NON_COMMERCIAL_RESTRICTED', 0, 0, 'LOCAL_ONLY', 'Singer et al.')",
        [],
    )
    .expect("insert valid LOCAL_ONLY COW row in SQLite");

    // Restricted tiers marked BUNDLED or redistribution_allowed=1 MUST fail chk_redistribution_gate
    for restricted in [
        "NON_COMMERCIAL_RESTRICTED",
        "PERMISSION_REQUIRED",
        "PROPRIETARY_SUBSCRIPTION",
    ] {
        let bad_bundled = sq.execute(
            "INSERT INTO dataset_provenance (
                provenance_id, source_name, source_version, source_uri,
                license_tier, commercial_build_allowed, redistribution_allowed, storage_scope, attribution_notice
            ) VALUES (?1, 'Restricted', '1.0', 'https://example.org', ?2, 0, 0, 'BUNDLED', 'Notice')",
            rusqlite::params![format!("BAD-BUNDLED-{restricted}"), restricted],
        );
        assert!(
            bad_bundled.is_err(),
            "SQLite chk_redistribution_gate must reject {restricted} + BUNDLED"
        );

        let bad_redist = sq.execute(
            "INSERT INTO dataset_provenance (
                provenance_id, source_name, source_version, source_uri,
                license_tier, commercial_build_allowed, redistribution_allowed, storage_scope, attribution_notice
            ) VALUES (?1, 'Restricted', '1.0', 'https://example.org', ?2, 0, 1, 'LOCAL_ONLY', 'Notice')",
            rusqlite::params![format!("BAD-REDIST-{restricted}"), restricted],
        );
        assert!(
            bad_redist.is_err(),
            "SQLite chk_redistribution_gate must reject {restricted} + redistribution_allowed=1"
        );
    }

    // 3. DuckDB live execution (0001 + 0002)
    let duck = DuckConnection::open_in_memory().expect("open duckdb");
    duck.execute_batch(DUCK_0001).expect("apply duckdb 0001");
    duck.execute_batch(DUCK_0002).expect("apply duckdb 0002");

    duck.execute(
        "INSERT INTO dataset_provenance (
            provenance_id, source_name, source_version, source_uri,
            license_tier, commercial_build_allowed, redistribution_allowed, storage_scope, sha256_hex, attribution_notice
        ) VALUES ('PROV-UCDP', 'UCDP', '26.1', 'https://ucdp.uu.se', 'CC_BY', FALSE, TRUE, 'BUNDLED',
                  '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef', 'CC BY 4.0')",
        [],
    )
    .expect("insert valid CC_BY BUNDLED row in DuckDB");

    for restricted in [
        "NON_COMMERCIAL_RESTRICTED",
        "PERMISSION_REQUIRED",
        "PROPRIETARY_SUBSCRIPTION",
    ] {
        let bad_duck = duck.execute(
            "INSERT INTO dataset_provenance (
                provenance_id, source_name, source_version, source_uri,
                license_tier, commercial_build_allowed, redistribution_allowed, storage_scope, sha256_hex, attribution_notice
            ) VALUES (?, 'Restricted', '1.0', 'https://example.org', ?, FALSE, FALSE, 'BUNDLED',
                      'abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789', 'Notice')",
            duckdb::params![format!("DUCK-BAD-{restricted}"), restricted],
        );
        assert!(
            bad_duck.is_err(),
            "DuckDB chk_redistribution_gate must reject {restricted} + BUNDLED"
        );
    }
}

#[test]
fn resolves_competing_sourced_values_without_silent_averaging() {
    let bundled = SourcedValue {
        value: 100.0,
        low: 80.0,
        high: 120.0,
        source_id: "SRC-BUNDLED".to_string(),
        locator: "table-1".to_string(),
        retrieved_on: "2026-11-12".to_string(),
        confidence: SourceConfidence::Low,
        tier: DataSourceTier::Bundled,
        as_of_year: Some(2025),
        notes: None,
    };
    let local_cow = SourcedValue {
        value: 140.0,
        low: 130.0,
        high: 155.0,
        source_id: "SRC-COW".to_string(),
        locator: "NMC_v7".to_string(),
        retrieved_on: "2026-11-12".to_string(),
        confidence: SourceConfidence::High,
        tier: DataSourceTier::LocalImport,
        as_of_year: Some(2022),
        notes: None,
    };
    let chosen = resolve_competing_sourced_values(
        &[bundled.clone(), local_cow.clone()],
        SelectionRuleKind::TierPrecedenceMostRecent,
    )
    .expect("resolve by tier precedence");
    assert_eq!(chosen.source_id, "SRC-COW");
    assert!((chosen.value - 140.0).abs() < 1e-9);

    let envelope = resolve_competing_sourced_values(
        &[bundled, local_cow],
        SelectionRuleKind::EnvelopeSpanningAllSources,
    )
    .expect("resolve spanning envelope");
    assert!((envelope.value - 140.0).abs() < 1e-9);
    assert!((envelope.low - 80.0).abs() < 1e-9);
    assert!((envelope.high - 155.0).abs() < 1e-9);
}
