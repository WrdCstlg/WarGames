//! Columnar DuckDB OLAP analytical queries for single-run lethality and multi-seed Monte Carlo sweeps.
//! Evaluates WGS-84 ellipsoid `geodesic_range_m` distributions, per-SKU breakdowns, and deterministic
//! quantile (`p50`, `p90`) and MORS loss-exchange statistics without planar geometry distortion.

use crate::DuckDbTelemetryStore;
pub use crate::{MunitionSkuBreakdown, RunOutcomeRecord};
use duckdb::params;
use serde::{Deserialize, Serialize};
use sim_core::SimCoreError;
use std::collections::BTreeMap;

/// Run-level OLAP lethality summary backed by deterministic `BTreeMap` SKU ordering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunLethalitySummary {
    pub run_id: String,
    pub total_engagements: u64,
    pub total_kills: u64,
    pub mean_geodesic_range_m: f64,
    pub max_geodesic_range_m: f64,
    pub mean_hit_probability: f64,
    pub by_munition_sku: BTreeMap<String, MunitionSkuBreakdown>,
}

/// Deterministic multi-seed Monte Carlo sweep statistics over `mc_run_summaries` + `mc_engagement_telemetry`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonteCarloSweepSummary {
    pub scenario_id: String,
    pub run_count: u64,
    pub total_engagements: u64,
    pub min_kills: f64,
    pub max_kills: f64,
    pub mean_kills: f64,
    pub p50_kills: f64,
    pub p90_kills: f64,
    pub total_blue_casualties: u64,
    pub total_red_casualties: u64,
    pub mean_blue_casualties: f64,
    pub mean_red_casualties: f64,
    pub p50_blue_casualties: f64,
    pub p90_blue_casualties: f64,
    pub p50_red_casualties: f64,
    pub p90_red_casualties: f64,
    pub loss_exchange_ratio: f64,
    pub mean_run_loss_exchange_ratio: f64,
    pub mean_geodesic_range_m: f64,
}

const SQL_RUN_TOTALS: &str = "
SELECT CAST(COUNT(*) AS BIGINT), CAST(COALESCE(SUM(kills_inflicted), 0) AS BIGINT),
       CAST(COALESCE(AVG(geodesic_range_m), 0.0) AS DOUBLE),
       CAST(COALESCE(MAX(geodesic_range_m), 0.0) AS DOUBLE),
       CAST(COALESCE(AVG(hit_probability), 0.0) AS DOUBLE)
FROM mc_engagement_telemetry WHERE run_id = ?";

const SQL_RUN_BY_SKU: &str = "
SELECT munition_sku_id, CAST(COUNT(*) AS BIGINT),
       CAST(COALESCE(SUM(kills_inflicted), 0) AS BIGINT),
       CAST(COALESCE(AVG(geodesic_range_m), 0.0) AS DOUBLE),
       CAST(COALESCE(MAX(geodesic_range_m), 0.0) AS DOUBLE),
       CAST(COALESCE(AVG(hit_probability), 0.0) AS DOUBLE)
FROM mc_engagement_telemetry WHERE run_id = ?
GROUP BY munition_sku_id ORDER BY munition_sku_id ASC";

const SQL_SWEEP_SUMMARY: &str = "
WITH run_telemetry AS (
    SELECT run_id, CAST(COUNT(*) AS BIGINT) AS engagement_count,
           CAST(COALESCE(SUM(kills_inflicted), 0) AS DOUBLE) AS run_kills,
           CAST(COALESCE(SUM(geodesic_range_m), 0.0) AS DOUBLE) AS sum_range_m
    FROM mc_engagement_telemetry GROUP BY run_id
),
joined_runs AS (
    SELECT s.run_id, CAST(s.blue_casualties AS DOUBLE) AS blue_cas,
           CAST(s.red_casualties AS DOUBLE) AS red_cas,
           CAST(COALESCE(t.engagement_count, 0) AS BIGINT) AS engagement_count,
           CAST(COALESCE(t.run_kills, 0.0) AS DOUBLE) AS kills,
           CAST(COALESCE(t.sum_range_m, 0.0) AS DOUBLE) AS sum_range_m,
           CAST(s.red_casualties AS DOUBLE) / CAST(GREATEST(s.blue_casualties, 1) AS DOUBLE) AS run_ler
    FROM mc_run_summaries s LEFT JOIN run_telemetry t ON s.run_id = t.run_id
    WHERE s.scenario_id = ?
)
SELECT CAST(COUNT(*) AS BIGINT), CAST(COALESCE(SUM(engagement_count), 0) AS BIGINT),
       CAST(COALESCE(MIN(kills), 0.0) AS DOUBLE), CAST(COALESCE(MAX(kills), 0.0) AS DOUBLE),
       CAST(COALESCE(AVG(kills), 0.0) AS DOUBLE),
       CAST(COALESCE(QUANTILE_CONT(kills, 0.50), 0.0) AS DOUBLE),
       CAST(COALESCE(QUANTILE_CONT(kills, 0.90), 0.0) AS DOUBLE),
       CAST(COALESCE(SUM(blue_cas), 0) AS BIGINT), CAST(COALESCE(SUM(red_cas), 0) AS BIGINT),
       CAST(COALESCE(AVG(blue_cas), 0.0) AS DOUBLE), CAST(COALESCE(AVG(red_cas), 0.0) AS DOUBLE),
       CAST(COALESCE(QUANTILE_CONT(blue_cas, 0.50), 0.0) AS DOUBLE),
       CAST(COALESCE(QUANTILE_CONT(blue_cas, 0.90), 0.0) AS DOUBLE),
       CAST(COALESCE(QUANTILE_CONT(red_cas, 0.50), 0.0) AS DOUBLE),
       CAST(COALESCE(QUANTILE_CONT(red_cas, 0.90), 0.0) AS DOUBLE),
       CAST(COALESCE(AVG(run_ler), 0.0) AS DOUBLE),
       CASE WHEN COALESCE(SUM(engagement_count), 0) > 0
            THEN CAST(SUM(sum_range_m) AS DOUBLE) / CAST(SUM(engagement_count) AS DOUBLE)
            ELSE 0.0 END
FROM joined_runs";

impl DuckDbTelemetryStore {
    /// Summarizes engagement lethality, WGS-84 range statistics, and per-SKU breakdowns for `run_id`.
    pub fn summarize_run_lethality(
        &self,
        run_id: &str,
    ) -> Result<RunLethalitySummary, SimCoreError> {
        if run_id.trim().is_empty() {
            return Err(SimCoreError::PersistenceError(
                "run_id must be non-empty".to_string(),
            ));
        }

        let (engagements, kills, mean_range, max_range, mean_pk): (i64, i64, f64, f64, f64) = self
            .connection()
            .query_row(SQL_RUN_TOTALS, params![run_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })
            .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;

        let mut stmt = self
            .connection()
            .prepare(SQL_RUN_BY_SKU)
            .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
        let rows = stmt
            .query_map(params![run_id], |row| {
                Ok(MunitionSkuBreakdown {
                    munition_sku_id: row.get(0)?,
                    engagement_count: row.get::<_, i64>(1)?.max(0) as u64,
                    total_kills: row.get::<_, i64>(2)?.max(0) as u64,
                    mean_geodesic_range_m: row.get(3)?,
                    max_geodesic_range_m: row.get(4)?,
                    mean_hit_probability: row.get(5)?,
                })
            })
            .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;

        let mut by_munition_sku = BTreeMap::new();
        for item in rows {
            let b = item.map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
            by_munition_sku.insert(b.munition_sku_id.clone(), b);
        }

        Ok(RunLethalitySummary {
            run_id: run_id.to_string(),
            total_engagements: engagements.max(0) as u64,
            total_kills: kills.max(0) as u64,
            mean_geodesic_range_m: mean_range,
            max_geodesic_range_m: max_range,
            mean_hit_probability: mean_pk,
            by_munition_sku,
        })
    }

    /// Persists a completed simulation run summary into `mc_run_summaries` and `mc_run_metadata`.
    pub fn record_run_outcome(&mut self, outcome: &RunOutcomeRecord) -> Result<(), SimCoreError> {
        if outcome.run_id.trim().is_empty() || outcome.scenario_id.trim().is_empty() {
            return Err(SimCoreError::PersistenceError(
                "empty run_id or scenario_id".to_string(),
            ));
        }
        if outcome.final_state_sha256.len() != 64
            || !outcome
                .final_state_sha256
                .chars()
                .all(|c| c.is_ascii_hexdigit())
        {
            return Err(SimCoreError::PersistenceError(
                "invalid 64-char hex digest".to_string(),
            ));
        }
        if !outcome.fuel_burned_kg.is_finite() || outcome.fuel_burned_kg < 0.0 {
            return Err(SimCoreError::PersistenceError(
                "invalid fuel_burned_kg".to_string(),
            ));
        }

        self.connection()
            .execute(
                "INSERT INTO mc_run_metadata (
                    run_id, scenario_id, master_seed, total_ticks, scale_tier, final_state_sha256
                ) VALUES (?, ?, ?, ?, ?, ?)",
                params![
                    outcome.run_id,
                    outcome.scenario_id,
                    outcome.master_seed,
                    outcome.total_ticks,
                    outcome.scale_tier,
                    outcome.final_state_sha256,
                ],
            )
            .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;

        self.connection()
            .execute(
                "INSERT INTO mc_run_summaries (
                    run_id, scenario_id, master_seed, total_ticks, scale_tier,
                    blue_casualties, red_casualties, munitions_expended,
                    fuel_burned_kg, final_state_sha256
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params![
                    outcome.run_id,
                    outcome.scenario_id,
                    outcome.master_seed,
                    outcome.total_ticks,
                    outcome.scale_tier,
                    outcome.blue_casualties,
                    outcome.red_casualties,
                    outcome.munitions_expended,
                    outcome.fuel_burned_kg,
                    outcome.final_state_sha256,
                ],
            )
            .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
        Ok(())
    }

    /// Aggregates multi-seed casualty, lethality, quantile (`p50`, `p90`), and loss-exchange metrics
    /// across `mc_run_summaries` joined with `mc_engagement_telemetry` for `scenario_id`.
    pub fn summarize_monte_carlo_sweep(
        &self,
        scenario_id: &str,
    ) -> Result<MonteCarloSweepSummary, SimCoreError> {
        if scenario_id.trim().is_empty() {
            return Err(SimCoreError::PersistenceError(
                "scenario_id must be non-empty".to_string(),
            ));
        }
        self.connection()
            .query_row(SQL_SWEEP_SUMMARY, params![scenario_id], |row| {
                let run_count: i64 = row.get(0)?;
                let total_engagements: i64 = row.get(1)?;
                let total_blue: i64 = row.get(7)?;
                let total_red: i64 = row.get(8)?;
                let ler = if total_blue > 0 {
                    (total_red as f64) / (total_blue as f64)
                } else {
                    total_red as f64
                };
                Ok(MonteCarloSweepSummary {
                    scenario_id: scenario_id.to_string(),
                    run_count: run_count.max(0) as u64,
                    total_engagements: total_engagements.max(0) as u64,
                    min_kills: row.get(2)?,
                    max_kills: row.get(3)?,
                    mean_kills: row.get(4)?,
                    p50_kills: row.get(5)?,
                    p90_kills: row.get(6)?,
                    total_blue_casualties: total_blue.max(0) as u64,
                    total_red_casualties: total_red.max(0) as u64,
                    mean_blue_casualties: row.get(9)?,
                    mean_red_casualties: row.get(10)?,
                    p50_blue_casualties: row.get(11)?,
                    p90_blue_casualties: row.get(12)?,
                    p50_red_casualties: row.get(13)?,
                    p90_red_casualties: row.get(14)?,
                    loss_exchange_ratio: ler,
                    mean_run_loss_exchange_ratio: row.get(15)?,
                    mean_geodesic_range_m: row.get(16)?,
                })
            })
            .map_err(|e| SimCoreError::PersistenceError(e.to_string()))
    }
}
