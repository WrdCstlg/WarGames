//! Phase 9 Global Coalition Gateway Store, Cached Snapshots & REST DTOs (`GW-T05b`).

use crate::security_competition::SidePostureDiagnosticDto;
use data_ingest::{
    AllianceHintRecord, FlashpointDyadHint, FrozenForceSnapshot, LocalDatasetReceipt,
};
use polemos_schemas::{
    CoalitionScenario, CoalitionSideSpec, CountryProfile, DataManifest, ForceInventory,
    SelectionRuleKind, SessionPurposeKind, SourcedValue, TheaterEngagementPosture,
};
use serde::{Deserialize, Serialize};
use sim_analytics::{CoalitionAnalyticalSweepReport, CountryBalanceRow, OpenIndexWeights};
use sim_invariants::AllocatedFrontForce;
use std::collections::BTreeMap;
use std::sync::OnceLock;

static BUNDLED_SNAPSHOT_CACHE: OnceLock<(FrozenForceSnapshot, FrozenForceSnapshot)> =
    OnceLock::new();

/// Returns cached `(2025, 2021)` Tier B `FrozenForceSnapshot` baselines so gateway startup stays `< 0.1 ms`.
pub fn cached_bundled_snapshots() -> &'static (FrozenForceSnapshot, FrozenForceSnapshot) {
    BUNDLED_SNAPSHOT_CACHE.get_or_init(|| {
        let snap_2025 = FrozenForceSnapshot::from_embedded_bundled(2025)
            .expect("valid embedded 2025 Tier B FrozenForceSnapshot");
        let snap_2021 = FrozenForceSnapshot::from_embedded_bundled(2021)
            .expect("valid embedded 2021 Tier B FrozenForceSnapshot");
        (snap_2025, snap_2021)
    })
}

/// Logged White-Cell semi-rigid RFLEX modifiers (`RAND RFLEX` / `Bartels RGSD-437`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RflexModifierState {
    pub side_a_readiness_mult: f64,
    pub side_b_readiness_mult: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_a_existential_override: Option<SourcedValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_b_existential_override: Option<SourcedValue>,
}

impl Default for RflexModifierState {
    fn default() -> Self {
        Self {
            side_a_readiness_mult: 1.0,
            side_b_readiness_mult: 1.0,
            side_a_existential_override: None,
            side_b_existential_override: None,
        }
    }
}

/// Auditable Assumption Ledger record capturing Tier A overrides, RFLEX actions, and scenario runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssumptionLedgerEntry {
    pub entry_id: String,
    pub seq: u64,
    pub actor_role: String,
    pub category: String,
    pub parameter_path: String,
    pub summary: String,
    pub rationale: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sourced_value: Option<SourcedValue>,
}

/// Completed deterministic coalition campaign + Monte Carlo / RDM / `D-019` deterrence record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoalitionRunRecord {
    pub run_id: String,
    pub scenario: CoalitionScenario,
    pub campaign_ticks: u16,
    pub mc_runs: u32,
    pub enable_extended_umbrella: bool,
    pub rflex_modifiers: RflexModifierState,
    pub final_state_sha256: String,
    pub snapshot_sha256_hex: String,
    pub allocated_forces: Vec<AllocatedFrontForce>,
    pub boulding_lsg_by_iso3: BTreeMap<String, f64>,
    pub sweep_report: CoalitionAnalyticalSweepReport,
    pub assumption_ledger_snapshot: Vec<AssumptionLedgerEntry>,
    pub tier_a_overrides_json: Vec<String>,
    pub local_dataset_receipts: Vec<LocalDatasetReceipt>,
    pub aar_markdown: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theater_posture: Option<TheaterEngagementPosture>,
    #[serde(default)]
    pub primary_security_competition_theater_id: String,
    #[serde(default)]
    pub posture_rationale: String,
    #[serde(default)]
    pub side_posture_diagnostics: Vec<SidePostureDiagnosticDto>,
}

/// Gateway-managed multi-year `FrozenForceSnapshot` store, Assumption Ledger, and run archive.
#[derive(Debug, Clone)]
pub struct CoalitionGatewayStore {
    pub snapshots: BTreeMap<u16, FrozenForceSnapshot>,
    pub rflex: RflexModifierState,
    pub assumption_ledger: Vec<AssumptionLedgerEntry>,
    pub completed_runs: BTreeMap<String, CoalitionRunRecord>,
    pub next_seq: u64,
}

impl Default for CoalitionGatewayStore {
    fn default() -> Self {
        let (s2025, s2021) = cached_bundled_snapshots();
        let mut snapshots = BTreeMap::new();
        snapshots.insert(2025, s2025.clone());
        snapshots.insert(2021, s2021.clone());
        Self {
            snapshots,
            rflex: RflexModifierState::default(),
            assumption_ledger: Vec::new(),
            completed_runs: BTreeMap::new(),
            next_seq: 1,
        }
    }
}

impl CoalitionGatewayStore {
    pub fn record_ledger_entry(
        &mut self,
        actor_role: &str,
        category: &str,
        parameter_path: &str,
        summary: String,
        rationale: String,
        sourced_value: Option<SourcedValue>,
    ) -> AssumptionLedgerEntry {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        let entry = AssumptionLedgerEntry {
            entry_id: format!("LEDG-{seq:04}"),
            seq,
            actor_role: actor_role.to_string(),
            category: category.to_string(),
            parameter_path: parameter_path.to_string(),
            summary,
            rationale,
            sourced_value,
        };
        self.assumption_ledger.push(entry.clone());
        entry
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct CountriesQuery {
    pub role: Option<String>,
    pub as_of_year: Option<u16>,
    pub w_gdp: Option<f64>,
    pub w_pop: Option<f64>,
    pub w_per: Option<f64>,
    pub w_mex: Option<f64>,
    pub w_rdy: Option<f64>,
    pub w_mob: Option<f64>,
}

impl CountriesQuery {
    pub fn weights(&self) -> OpenIndexWeights {
        let d = OpenIndexWeights::default();
        OpenIndexWeights {
            gdp_weight: self.w_gdp.unwrap_or(d.gdp_weight),
            population_weight: self.w_pop.unwrap_or(d.population_weight),
            personnel_weight: self.w_per.unwrap_or(d.personnel_weight),
            expenditure_weight: self.w_mex.unwrap_or(d.expenditure_weight),
            readiness_weight: self.w_rdy.unwrap_or(d.readiness_weight),
            mobilization_weight: self.w_mob.unwrap_or(d.mobilization_weight),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CountriesListResponse {
    pub as_of_year: u16,
    pub available_years: Vec<u16>,
    pub snapshot_sha256_hex: String,
    pub weights_used: OpenIndexWeights,
    pub countries: Vec<CountryProfile>,
    pub balance_rows: Vec<CountryBalanceRow>,
    pub flashpoint_dyads: Vec<FlashpointDyadHint>,
    pub alliance_hints: Vec<AllianceHintRecord>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CountryDetailResponse {
    pub profile: CountryProfile,
    pub inventory: ForceInventory,
    pub balance: CountryBalanceRow,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourcesCatalogResponse {
    pub selection_rule: SelectionRuleKind,
    pub snapshot_sha256_2025: String,
    pub snapshot_sha256_2021: String,
    pub manifest: DataManifest,
    pub local_receipts: Vec<LocalDatasetReceipt>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValidateCoalitionReq {
    #[serde(default)]
    pub as_of_year: Option<u16>,
    pub sides: Vec<CoalitionSideSpec>,
    #[serde(default)]
    pub neutrals: Vec<String>,
    #[serde(default)]
    pub tier_a_inventories_json: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValidateCoalitionResp {
    pub valid: bool,
    pub as_of_year: u16,
    pub snapshot_sha256_hex: String,
    pub allocated_forces: Vec<AllocatedFrontForce>,
    pub total_allocated_units: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LaunchCoalitionScenarioReq {
    pub scenario_id: String,
    pub name: String,
    pub session_purpose: SessionPurposeKind,
    pub theater_ref: String,
    #[serde(default)]
    pub as_of_year: Option<u16>,
    #[serde(default)]
    pub is_backcast: Option<bool>,
    #[serde(default)]
    pub historical_comparison_note: Option<String>,
    pub master_seed: u64,
    #[serde(default)]
    pub campaign_ticks: Option<u16>,
    #[serde(default)]
    pub campaign_horizon_hours: Option<f64>,
    #[serde(default)]
    pub mc_runs: Option<u32>,
    #[serde(default)]
    pub enable_extended_umbrella: Option<bool>,
    pub sides: Vec<CoalitionSideSpec>,
    #[serde(default)]
    pub neutrals: Vec<String>,
    #[serde(default)]
    pub tier_a_inventories_json: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RflexAdjudicationOverrideReq {
    pub target_scope: String,
    pub override_value: SourcedValue,
    pub rationale: String,
    #[serde(default)]
    pub cbml_order_json: Option<String>,
}
