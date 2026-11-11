#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Ring 2 DuckDB Columnar OLAP & Monte Carlo Telemetry Adapter (`sim-analytics`).
//! Implements `sim_core::TelemetryStore` over DuckDB using precomputed WGS-84 ellipsoid distances.

use duckdb::{params, Connection};
use sim_core::{EngagementTelemetryRecord, SimCoreError, TelemetryStore};

/// Embedded canonical DuckDB OLAP DDL migration (`0001_telemetry_olap.sql`).
pub const DUCKDB_INIT_SQL: &str =
    include_str!("../../../packages/schemas/sql/duckdb/0001_telemetry_olap.sql");

/// DuckDB-backed OLAP store for Monte Carlo simulation telemetry.
pub struct DuckDbTelemetryStore {
    conn: Connection,
}

impl std::fmt::Debug for DuckDbTelemetryStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DuckDbTelemetryStore")
            .finish_non_exhaustive()
    }
}

impl DuckDbTelemetryStore {
    /// Opens an in-memory DuckDB instance and applies `0001_telemetry_olap.sql`.
    pub fn open_in_memory() -> Result<Self, SimCoreError> {
        let conn = Connection::open_in_memory()
            .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
        conn.execute_batch(DUCKDB_INIT_SQL)
            .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
        Ok(Self { conn })
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }
}

impl TelemetryStore for DuckDbTelemetryStore {
    fn append_engagement_telemetry(
        &mut self,
        records: &[EngagementTelemetryRecord],
    ) -> Result<usize, SimCoreError> {
        let mut inserted = 0usize;
        for rec in records {
            self.conn
                .execute(
                    "INSERT INTO mc_engagement_telemetry (
                        run_id, tick_index, shooter_entity_id, target_entity_id,
                        munition_sku_id, geodesic_range_m, hit_probability, kills_inflicted
                    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
                    params![
                        rec.run_id,
                        rec.tick_index as i64,
                        rec.shooter_entity_id as i64,
                        rec.target_entity_id as i64,
                        rec.munition_sku_id,
                        rec.geodesic_range_m,
                        f64::from(rec.hit_probability),
                        rec.kills_inflicted as i32,
                    ],
                )
                .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
            inserted += 1;
        }
        Ok(inserted)
    }
}
