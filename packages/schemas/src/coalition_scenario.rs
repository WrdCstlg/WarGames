//! Ring 0 Data Manifest & Multi-Country Coalition Scenario Contracts (`GW-T01`).

use crate::coalition::{AggregateEquipmentClass, SourcedValue};
use serde::{Deserialize, Serialize};

/// Service branch grouping for intuitive multi-domain force selection (`D-027`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ServiceBranchKind {
    GroundForces,
    AirForce,
    NavalForces,
    JointEnablers,
}

/// Strategic relationship between a selected theater and the belligerents (`D-029`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TheaterEngagementPosture {
    CoreSecurityCompetition,
    PeripheryExpeditionary,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForceInventoryEntry {
    pub equipment_class: AggregateEquipmentClass,
    pub platform_label: String,
    pub inventory_count: SourcedValue,
    pub readiness_rate: SourcedValue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForceInventory {
    pub iso3: String,
    pub as_of_year: u16,
    pub entries: Vec<ForceInventoryEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SelectionRuleKind {
    TierPrecedenceMostRecent,
    EnvelopeSpanningAllSources,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DatasetManifestEntry {
    pub dataset_id: String,
    pub source_name: String,
    pub source_version: String,
    pub source_uri: String,
    pub license_tier: String,
    pub commercial_build_allowed: bool,
    pub redistribution_allowed: bool,
    pub storage_scope: String,
    pub sha256_hex: String,
    pub attribution_notice: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub download_instructions: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataManifest {
    pub manifest_version: String,
    pub generated_at: String,
    pub selection_rule: SelectionRuleKind,
    pub datasets: Vec<DatasetManifestEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionPurposeKind {
    SystemExploration,
    Innovation,
    AlternativeConditions,
    Evaluation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrontClassCommitment {
    pub iso3: String,
    pub front_id: String,
    pub equipment_class: String,
    pub committed_share: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoalitionSideSpec {
    pub side_id: String,
    pub name: String,
    pub faction_id: u16,
    pub lead_nation: String,
    pub members: Vec<String>,
    pub commitments: Vec<FrontClassCommitment>,
    pub interoperability_factor: SourcedValue,
    pub will_to_fight_breakpoint: SourcedValue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoalitionScenario {
    pub scenario_id: String,
    pub name: String,
    pub security_classification: String,
    pub session_purpose: SessionPurposeKind,
    pub theater_ref: String,
    pub start_date: String,
    pub as_of_year: u16,
    #[serde(default)]
    pub is_backcast: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub historical_comparison_note: Option<String>,
    pub master_seed: u64,
    pub sides: Vec<CoalitionSideSpec>,
    pub neutrals: Vec<String>,
    pub data_manifest: DataManifest,
}
