#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Ring 2 Data Ingestion, Provenance Licensing Guard & Triple-Engine SQL Schema Verifier (`data-ingest`).

pub mod alliance_importers;
pub mod contiguity_mid_importers;
pub mod local_importers;
pub mod snapshot;
pub use alliance_importers::import_atop_alliances_csv;
pub use contiguity_mid_importers::{
    import_cow_contiguity_csv, import_cow_mids_csv, import_local_csv_by_id,
    import_sipri_arms_tiv_csv, LOCAL_CSV_SPECS,
};
pub use local_importers::{import_cow_nmc_csv, import_sipri_milex_csv};
pub use snapshot::{
    AllianceHintRecord, FlashpointDyadHint, FrozenForceSnapshot, LocalDatasetReceipt,
};

use rusqlite::{params, Connection};
use sim_core::{DatasetProvenanceRecord, PortfolioStore, ScenarioUnitRecord, SimCoreError};
use sim_geodesy::Wgs84Coord;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use thiserror::Error;

/// Canonical PostgreSQL 17 + PostGIS + TimescaleDB DDL (`0001_init.sql` & `0002`).
pub const POSTGRES_INIT_SQL: &str =
    include_str!("../../../packages/schemas/sql/postgres/0001_init.sql");
pub const POSTGRES_0002_SQL: &str =
    include_str!("../../../packages/schemas/sql/postgres/0002_provenance_redistribution.sql");

/// Canonical SQLite WAL + R-Tree DDL (`0001_init.sql` & `0002`).
pub const SQLITE_INIT_SQL: &str =
    include_str!("../../../packages/schemas/sql/sqlite/0001_init.sql");
pub const SQLITE_0002_SQL: &str =
    include_str!("../../../packages/schemas/sql/sqlite/0002_provenance_redistribution.sql");

/// Canonical DuckDB OLAP Telemetry DDL (`0001_telemetry_olap.sql` & `0002`).
pub const DUCKDB_INIT_SQL: &str =
    include_str!("../../../packages/schemas/sql/duckdb/0001_telemetry_olap.sql");
pub const DUCKDB_0002_SQL: &str =
    include_str!("../../../packages/schemas/sql/duckdb/0002_provenance_redistribution.sql");

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IngestError {
    #[error("SQL AST parse error: {0}")]
    SqlAstParseError(String),
    #[error("missing required PostGIS or TimescaleDB contract in DDL: {0}")]
    MissingDdlContract(String),
    #[error("provenance licensing violation: dataset `{0}` is NON_COMMERCIAL_RESTRICTED and cannot be enabled for commercial builds")]
    CommercialLicenseViolation(String),
    #[error("redistribution / provenance gate violation (`GWS-2`): {0}")]
    RedistributionViolation(String),
    #[error("snapshot or schema integrity error: {0}")]
    SnapshotIntegrityError(String),
    #[error("SQLite execution error: {0}")]
    SqliteError(String),
    #[error("DuckDB execution error: {0}")]
    DuckDbError(String),
}

/// Summary of the verified PostgreSQL + PostGIS + TimescaleDB schema AST.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostgresAstAuditReport {
    pub statement_count: usize,
    pub pointz_geography_columns: usize,
    pub linestringz_geography_columns: usize,
    pub hypertable_registrations: Vec<String>,
    pub has_commercial_license_gate: bool,
}

/// Parses `sql/postgres/0001_init.sql` using `sqlparser` (`PostgreSqlDialect`) and verifies
/// spherical `GEOGRAPHY(PointZ, 4326)`, `GEOGRAPHY(LineStringZ, 4326)`, and TimescaleDB hypertables.
pub fn verify_postgres_ddl_ast() -> Result<PostgresAstAuditReport, IngestError> {
    let dialect = PostgreSqlDialect {};
    let statements = Parser::parse_sql(&dialect, POSTGRES_INIT_SQL)
        .map_err(|e| IngestError::SqlAstParseError(e.to_string()))?;

    let normalized = POSTGRES_INIT_SQL.to_uppercase();
    let pointz_count = normalized.matches("GEOGRAPHY(POINTZ, 4326)").count();
    let linestringz_count = normalized.matches("GEOGRAPHY(LINESTRINGZ, 4326)").count();
    let has_gate = normalized.contains("CHK_LICENSE_COMMERCIAL_GATE");

    if pointz_count < 3 {
        return Err(IngestError::MissingDdlContract(
            "expected at least 3 GEOGRAPHY(PointZ, 4326) columns".to_string(),
        ));
    }
    if linestringz_count < 1 {
        return Err(IngestError::MissingDdlContract(
            "expected GEOGRAPHY(LineStringZ, 4326) column on infrastructure_edges".to_string(),
        ));
    }
    if !has_gate {
        return Err(IngestError::MissingDdlContract(
            "missing chk_license_commercial_gate constraint".to_string(),
        ));
    }

    let mut hypertables = Vec::new();
    for required_ht in ["sim_tick_states", "sim_combat_events", "sim_supply_ledger"] {
        let pattern = format!("create_hypertable('{required_ht}'");
        if POSTGRES_INIT_SQL.contains(&pattern) {
            hypertables.push(required_ht.to_string());
        } else {
            return Err(IngestError::MissingDdlContract(format!(
                "missing create_hypertable call for {required_ht}"
            )));
        }
    }

    Ok(PostgresAstAuditReport {
        statement_count: statements.len(),
        pointz_geography_columns: pointz_count,
        linestringz_geography_columns: linestringz_count,
        hypertable_registrations: hypertables,
        has_commercial_license_gate: has_gate,
    })
}

/// Application-layer provenance guard complementing the SQL `chk_license_commercial_gate` constraint.
#[derive(Debug, Default, Clone, Copy)]
pub struct ProvenanceGuard;

impl ProvenanceGuard {
    pub fn validate_record(record: &DatasetProvenanceRecord) -> Result<(), IngestError> {
        if record.license_tier == "NON_COMMERCIAL_RESTRICTED" && record.commercial_build_allowed {
            return Err(IngestError::CommercialLicenseViolation(
                record.provenance_id.clone(),
            ));
        }
        Ok(())
    }
}

/// SQLite WAL + R-Tree implementation of `sim_core::PortfolioStore`.
pub struct SqlitePortfolioStore {
    conn: Connection,
}

impl std::fmt::Debug for SqlitePortfolioStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SqlitePortfolioStore")
            .finish_non_exhaustive()
    }
}

impl SqlitePortfolioStore {
    /// Initializes an in-memory SQLite database and applies `sql/sqlite/0001_init.sql`.
    pub fn open_in_memory() -> Result<Self, IngestError> {
        let conn =
            Connection::open_in_memory().map_err(|e| IngestError::SqliteError(e.to_string()))?;
        conn.execute_batch(SQLITE_INIT_SQL)
            .map_err(|e| IngestError::SqliteError(e.to_string()))?;
        Ok(Self { conn })
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }
}

impl PortfolioStore for SqlitePortfolioStore {
    fn register_provenance(
        &mut self,
        record: &DatasetProvenanceRecord,
    ) -> Result<(), SimCoreError> {
        let allowed_int = i32::from(record.commercial_build_allowed);
        self.conn
            .execute(
                "INSERT INTO dataset_provenance (
                    provenance_id, source_name, source_version, source_uri,
                    license_tier, commercial_build_allowed, attribution_notice
                ) VALUES (?1, ?2, ?3, 'https://polemos.local/source', ?4, ?5, 'Attribution required')",
                params![
                    record.provenance_id,
                    record.source_name,
                    record.source_version,
                    record.license_tier,
                    allowed_int
                ],
            )
            .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
        Ok(())
    }

    fn upsert_scenario_unit(&mut self, unit: &ScenarioUnitRecord) -> Result<(), SimCoreError> {
        self.conn
            .execute(
                "INSERT INTO scenario_units (
                    unit_id, scenario_id, faction_id, unit_name, sidc_2525e,
                    platform_code, hull_count, readiness_pct, cohesion_pct,
                    fuel_kg, lat_deg, lon_deg, alt_m
                ) VALUES (?1, ?2, ?3, ?4, ?5, 'PLT-M1A2', 4, ?6, ?7, 1500.0, ?8, ?9, ?10)",
                params![
                    unit.unit_id as i64,
                    unit.scenario_id,
                    i32::from(unit.faction_id),
                    format!("UNIT-{}", unit.unit_id),
                    unit.sidc_2525e,
                    f64::from(unit.readiness_pct),
                    f64::from(unit.cohesion_pct),
                    unit.position.lat_deg,
                    unit.position.lon_deg,
                    unit.position.alt_m,
                ],
            )
            .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
        Ok(())
    }

    fn query_units_in_bbox(
        &self,
        min_lat: f64,
        max_lat: f64,
        min_lon: f64,
        max_lon: f64,
    ) -> Result<Vec<ScenarioUnitRecord>, SimCoreError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT u.unit_id, u.scenario_id, u.faction_id, u.sidc_2525e,
                        u.lat_deg, u.lon_deg, u.alt_m, u.readiness_pct, u.cohesion_pct
                 FROM scenario_units u
                 INNER JOIN rtree_scenario_units r ON u.unit_id = r.unit_id
                 WHERE r.min_lon >= ?1 AND r.max_lon <= ?2
                   AND r.min_lat >= ?3 AND r.max_lat <= ?4
                 ORDER BY u.unit_id ASC",
            )
            .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;

        let rows = stmt
            .query_map(params![min_lon, max_lon, min_lat, max_lat], |row| {
                let unit_id: i64 = row.get(0)?;
                let scenario_id: String = row.get(1)?;
                let faction_id: u16 = row.get(2)?;
                let sidc_2525e: String = row.get(3)?;
                let lat_deg: f64 = row.get(4)?;
                let lon_deg: f64 = row.get(5)?;
                let alt_m: f64 = row.get(6)?;
                let readiness_pct: f64 = row.get(7)?;
                let cohesion_pct: f64 = row.get(8)?;
                Ok((
                    unit_id as u64,
                    scenario_id,
                    faction_id,
                    sidc_2525e,
                    lat_deg,
                    lon_deg,
                    alt_m,
                    readiness_pct as f32,
                    cohesion_pct as f32,
                ))
            })
            .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;

        let mut results = Vec::new();
        for row in rows {
            let (
                unit_id,
                scenario_id,
                faction_id,
                sidc_2525e,
                lat_deg,
                lon_deg,
                alt_m,
                readiness_pct,
                cohesion_pct,
            ) = row.map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
            let position = Wgs84Coord::new(lat_deg, lon_deg, alt_m)
                .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
            results.push(ScenarioUnitRecord {
                unit_id,
                scenario_id,
                faction_id,
                sidc_2525e,
                position,
                readiness_pct,
                cohesion_pct,
            });
        }
        Ok(results)
    }
}
