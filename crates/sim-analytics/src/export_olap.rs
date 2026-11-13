//! DuckDB Columnar CSV & Parquet Export Adapter (`GW-T04` / `UC-1` / `UC-2`).

use crate::cinc_and_index::CountryBalanceRow;
use crate::DuckDbTelemetryStore;
use duckdb::{params, Connection};
use sim_core::SimCoreError;
use std::path::Path;

fn sql_quote_path(path: &Path) -> Result<String, SimCoreError> {
    let raw = path.to_str().ok_or_else(|| {
        SimCoreError::PersistenceError("export path must be valid UTF-8".to_string())
    })?;
    Ok(raw.replace('\\', "/").replace('\'', "''"))
}

impl DuckDbTelemetryStore {
    /// Exports `mc_run_summaries` rows for `scenario_id` to a CSV file via DuckDB `COPY`.
    pub fn export_mc_summaries_csv(
        &self,
        scenario_id: &str,
        out_path: &Path,
    ) -> Result<usize, SimCoreError> {
        let escaped_scen = scenario_id.replace('\'', "''");
        let quoted_path = sql_quote_path(out_path)?;
        let count: i64 = self
            .connection()
            .query_row(
                "SELECT CAST(COUNT(*) AS BIGINT) FROM mc_run_summaries WHERE scenario_id = ?",
                params![scenario_id],
                |r| r.get(0),
            )
            .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
        let copy_sql = format!(
            "COPY (SELECT * FROM mc_run_summaries WHERE scenario_id = '{escaped_scen}' ORDER BY run_id ASC) TO '{quoted_path}' (FORMAT CSV, HEADER)"
        );
        self.connection()
            .execute_batch(&copy_sql)
            .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
        Ok(count.max(0) as usize)
    }

    /// Exports `mc_run_summaries` rows for `scenario_id` to a Parquet file via DuckDB `COPY`.
    pub fn export_mc_summaries_parquet(
        &self,
        scenario_id: &str,
        out_path: &Path,
    ) -> Result<usize, SimCoreError> {
        let escaped_scen = scenario_id.replace('\'', "''");
        let quoted_path = sql_quote_path(out_path)?;
        let count: i64 = self
            .connection()
            .query_row(
                "SELECT CAST(COUNT(*) AS BIGINT) FROM mc_run_summaries WHERE scenario_id = ?",
                params![scenario_id],
                |r| r.get(0),
            )
            .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
        let copy_sql = format!(
            "COPY (SELECT * FROM mc_run_summaries WHERE scenario_id = '{escaped_scen}' ORDER BY run_id ASC) TO '{quoted_path}' (FORMAT PARQUET)"
        );
        self.connection()
            .execute_batch(&copy_sql)
            .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
        Ok(count.max(0) as usize)
    }
}

/// Exports `CountryBalanceRow` static balance indicators to both CSV and Parquet via DuckDB `COPY`.
pub fn export_country_balance_csv_and_parquet(
    rows: &[CountryBalanceRow],
    csv_path: &Path,
    parquet_path: &Path,
) -> Result<usize, SimCoreError> {
    let conn =
        Connection::open_in_memory().map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
    conn.execute_batch(
        "CREATE TABLE country_static_balance (
            iso3 VARCHAR NOT NULL,
            name VARCHAR NOT NULL,
            as_of_year USMALLINT NOT NULL,
            deterrence_posture VARCHAR NOT NULL,
            existential_threat_threshold DOUBLE NOT NULL,
            tellis_resources_score DOUBLE NOT NULL,
            tellis_performance_score DOUBLE NOT NULL,
            tellis_military_score DOUBLE NOT NULL,
            cinc_or_proxy_share DOUBLE NOT NULL,
            open_composite_score DOUBLE NOT NULL
        );",
    )
    .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;

    for r in rows {
        conn.execute(
            "INSERT INTO country_static_balance VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                r.iso3,
                r.name,
                r.as_of_year,
                format!("{:?}", r.deterrence_posture),
                r.existential_threat_threshold,
                r.tellis_resources_score,
                r.tellis_performance_score,
                r.tellis_military_score,
                r.cinc_or_proxy_share,
                r.open_composite_score,
            ],
        )
        .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
    }

    let q_csv = sql_quote_path(csv_path)?;
    let q_pq = sql_quote_path(parquet_path)?;
    conn.execute_batch(&format!(
        "COPY (SELECT * FROM country_static_balance ORDER BY open_composite_score DESC, iso3 ASC) TO '{q_csv}' (FORMAT CSV, HEADER);
         COPY (SELECT * FROM country_static_balance ORDER BY open_composite_score DESC, iso3 ASC) TO '{q_pq}' (FORMAT PARQUET);"
    ))
    .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
    Ok(rows.len())
}
