#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Ring 2 DuckDB Columnar OLAP & Monte Carlo Telemetry Adapter (`sim-analytics`).
//! Implements `sim_core::TelemetryStore` over DuckDB using precomputed WGS-84 ellipsoid distances.

pub mod analytics;
pub mod campaign_trajectory;
pub mod campaign_types;
pub mod cinc_and_index;
pub mod deterrence_and_rdm;
pub mod export_olap;
pub mod operational_campaign_mc;
pub mod rdm_sensitivity;
pub mod research_export;

pub use analytics::{MonteCarloSweepSummary, RunLethalitySummary};
pub use campaign_trajectory::{
    BranchForceProfile, BranchLossQuantilesDto, CampaignTimelinePointDto, CountryForceContribution,
    CountryLossQuantilesDto, CulminationSummaryDto, OperationalCampaignConfig,
};
pub use cinc_and_index::{
    compute_boulding_lsg_multiplier, compute_cow_cinc_shares, compute_open_composite_index,
    CountryBalanceRow, CowCincShareResult, CowNmcSixIndicators, OpenIndexWeights,
};
pub use deterrence_and_rdm::{
    classify_conventional_outcome, evaluate_trial_realization, run_coalition_analytical_sweep,
    CampaignRegimeOutcome, CoalitionAnalyticalSweepReport, ExistentialDeterrenceSummary,
    RdmStrategyRow, SensitivityTornadoBar, SideAnalyticalInputs, TriBand, TrialSideRealization,
};
pub use export_olap::export_country_balance_csv_and_parquet;
pub use operational_campaign_mc::run_operational_campaign_sweep;
pub use research_export::{
    export_sweep_research_parquet, export_sweep_research_parquet_bytes, format_sweep_research_csv,
    format_sweep_research_latex, format_sweep_research_markdown, ResearchExportMetadata,
};

use duckdb::{params, Connection};
use serde::{Deserialize, Serialize};
use sim_core::{EngagementTelemetryRecord, SimCoreError, TelemetryStore};

/// Embedded canonical DuckDB OLAP DDL migration (`0001_telemetry_olap.sql`).
pub const DUCKDB_INIT_SQL: &str =
    include_str!("../../../packages/schemas/sql/duckdb/0001_telemetry_olap.sql");

/// Supplemental DuckDB OLAP DDL for per-seed Monte Carlo run outcome summaries.
pub const MC_RUN_SUMMARIES_DDL: &str = "
CREATE TABLE IF NOT EXISTS mc_run_summaries (
    run_id VARCHAR PRIMARY KEY,
    scenario_id VARCHAR NOT NULL,
    master_seed UBIGINT NOT NULL,
    total_ticks UBIGINT NOT NULL,
    scale_tier VARCHAR NOT NULL CHECK (scale_tier IN ('Tactical', 'Operational', 'Strategic')),
    blue_casualties UINTEGER NOT NULL CHECK (blue_casualties >= 0),
    red_casualties UINTEGER NOT NULL CHECK (red_casualties >= 0),
    munitions_expended UBIGINT NOT NULL CHECK (munitions_expended >= 0),
    fuel_burned_kg DOUBLE NOT NULL CHECK (fuel_burned_kg >= 0.0),
    final_state_sha256 VARCHAR(64) NOT NULL
);
";

/// Per-munition SKU OLAP lethality and WGS-84 range breakdown for a simulation run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MunitionSkuBreakdown {
    pub munition_sku_id: String,
    pub engagement_count: u64,
    pub total_kills: u64,
    pub mean_geodesic_range_m: f64,
    pub max_geodesic_range_m: f64,
    pub mean_hit_probability: f64,
}

/// Completed single-seed simulation outcome persisted into `mc_run_summaries` and `mc_run_metadata`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunOutcomeRecord {
    pub run_id: String,
    pub scenario_id: String,
    pub master_seed: u64,
    pub total_ticks: u64,
    pub scale_tier: String,
    pub blue_casualties: u32,
    pub red_casualties: u32,
    pub munitions_expended: u64,
    pub fuel_burned_kg: f64,
    pub final_state_sha256: String,
}

/// Formats a 32-byte SHA-256 digest into a canonical 64-character lowercase hex string.
pub fn format_sha256_hex(digest: &[u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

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
    /// Opens an in-memory DuckDB instance and applies `0001_telemetry_olap.sql` and `mc_run_summaries`.
    pub fn open_in_memory() -> Result<Self, SimCoreError> {
        let conn = Connection::open_in_memory()
            .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
        conn.execute_batch(DUCKDB_INIT_SQL)
            .map_err(|e| SimCoreError::PersistenceError(e.to_string()))?;
        conn.execute_batch(MC_RUN_SUMMARIES_DDL)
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
