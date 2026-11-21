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

/// Exports structured research results to columnar Parquet via DuckDB (`SL-14` Ring 2 boundary).
pub fn export_sweep_research_parquet(
    meta: &crate::research_export::ResearchExportMetadata,
    sw: &crate::CoalitionAnalyticalSweepReport,
    out_path: &Path,
) -> Result<usize, SimCoreError> {
    let rows = crate::research_export::collect_export_rows(meta, sw);
    let conn =
        Connection::open_in_memory().map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
    conn.execute_batch(
        "CREATE TABLE research_export (
            run_id VARCHAR NOT NULL, section VARCHAR NOT NULL, metric_key VARCHAR NOT NULL,
            p10 DOUBLE NOT NULL, p50 DOUBLE NOT NULL, p90 DOUBLE NOT NULL,
            unit VARCHAR NOT NULL, note VARCHAR NOT NULL
        );",
    )
    .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
    for r in &rows {
        conn.execute(
            "INSERT INTO research_export VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                meta.run_id,
                r.section,
                r.key,
                r.p10,
                r.p50,
                r.p90,
                r.unit,
                r.note
            ],
        )
        .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
    }
    let quoted = sql_quote_path(out_path)?;
    conn.execute_batch(&format!(
        "COPY (SELECT * FROM research_export ORDER BY section ASC, metric_key ASC) TO '{quoted}' (FORMAT PARQUET);"
    ))
    .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
    Ok(rows.len())
}

/// Produces in-memory Parquet file bytes (`PAR1`) using DuckDB without leaking `duckdb` to Ring 3.
pub fn export_sweep_research_parquet_bytes(
    meta: &crate::research_export::ResearchExportMetadata,
    sw: &crate::CoalitionAnalyticalSweepReport,
) -> Result<Vec<u8>, SimCoreError> {
    let safe_id: String = meta
        .run_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let tmp = std::env::temp_dir().join(format!(
        "polemos_export_{}_{}_{}.parquet",
        safe_id,
        meta.master_seed,
        std::process::id()
    ));
    export_sweep_research_parquet(meta, sw, &tmp)?;
    let bytes = std::fs::read(&tmp).map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
    let _ = std::fs::remove_file(&tmp);
    Ok(bytes)
}
