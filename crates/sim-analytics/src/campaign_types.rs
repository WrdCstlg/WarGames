//! Operational Campaign Monte Carlo DTOs & Shared Types (`RS-T03` / `D-043`).

use serde::{Deserialize, Serialize};

pub const BRANCH_LABELS: [&str; 4] = ["GroundForces", "AirForce", "NavalForces", "JointEnablers"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CampaignRegimeOutcome {
    SideAConventionalAdvantage,
    OperationalStalemate,
    SideBConventionalAdvantage,
    ExistentialDeterrenceStandoff,
}

impl CampaignRegimeOutcome {
    pub const fn key(self) -> &'static str {
        match self {
            Self::SideAConventionalAdvantage => "SideAConventionalAdvantage",
            Self::OperationalStalemate => "OperationalStalemate",
            Self::SideBConventionalAdvantage => "SideBConventionalAdvantage",
            Self::ExistentialDeterrenceStandoff => "ExistentialDeterrenceStandoff",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BranchForceProfile {
    pub power_by_branch: [f64; 4],
    pub hulls_by_branch: [u32; 4],
}

impl BranchForceProfile {
    pub fn total_power(&self) -> f64 {
        self.power_by_branch.iter().sum::<f64>().max(1e-3)
    }
    pub fn total_hulls(&self) -> u32 {
        self.hulls_by_branch.iter().copied().sum()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CountryForceContribution {
    pub iso3: String,
    pub side_index: u8,
    pub hulls_by_branch: [u32; 4],
    pub power_by_branch: [f64; 4],
    pub lsg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OperationalCampaignConfig {
    pub horizon_hours: f64,
    pub is_maritime_theater: bool,
    pub side_a_branches: BranchForceProfile,
    pub side_b_branches: BranchForceProfile,
    pub side_a_countries: Vec<CountryForceContribution>,
    pub side_b_countries: Vec<CountryForceContribution>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BranchLossQuantilesDto {
    pub branch: String,
    pub initial_hulls: u32,
    pub loss_ratio_p10_p50_p90: [f64; 3],
    pub lost_hulls_p10_p50_p90: [u32; 3],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CountryLossQuantilesDto {
    pub iso3: String,
    pub side_index: u8,
    pub initial_hulls: u32,
    pub loss_ratio_p10_p50_p90: [f64; 3],
    pub lost_hulls_p10_p50_p90: [u32; 3],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CampaignTimelinePointDto {
    pub elapsed_hours: f64,
    pub phase_label: String,
    pub side_a_loss_p10_p50_p90: [f64; 3],
    pub side_b_loss_p10_p50_p90: [f64; 3],
    pub flot_km_p10_p50_p90: [f64; 3],
    pub escalation_shadow_p50: f64,
    pub side_a_pgm_remaining_p50: f64,
    pub side_b_pgm_remaining_p50: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CulminationSummaryDto {
    pub horizon_hours: f64,
    pub side_a_culmination_probability: f64,
    pub side_b_culmination_probability: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_a_pgm_exhaustion_hour_p50: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_b_pgm_exhaustion_hour_p50: Option<f64>,
    pub mean_flot_km: f64,
    pub flot_km_p10_p50_p90: [f64; 3],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExistentialDeterrenceSummary {
    pub side_a_nuclear_backed: bool,
    pub side_b_nuclear_backed: bool,
    pub side_a_existential_threshold: f64,
    pub side_b_existential_threshold: f64,
    pub existential_standoff_probability: f64,
    pub mean_escalation_shadow_index: f64,
    pub p90_escalation_shadow_index: f64,
    pub deterrence_mechanism_note: String,
}

#[derive(Debug, Clone)]
pub(crate) struct TrialStepSnapshot {
    pub elapsed_hours: f64,
    pub phase_label: &'static str,
    pub loss_a: f64,
    pub loss_b: f64,
    pub flot_km: f64,
    pub shadow: f64,
    pub pgm_a: f64,
    pub pgm_b: f64,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct OperationalSideDraw {
    pub trial: crate::deterrence_and_rdm::TrialSideRealization,
    pub readiness: f64,
    pub salvo_pk: f64,
}

#[derive(Debug, Clone)]
pub(crate) struct OperationalTrialOutcome {
    pub loss_a: f64,
    pub loss_b: f64,
    pub branch_loss_a: [f64; 4],
    pub branch_loss_b: [f64; 4],
    pub conventional_regime: CampaignRegimeOutcome,
    pub final_regime: CampaignRegimeOutcome,
    pub max_shadow: f64,
    pub final_flot_km: f64,
    pub side_a_culminated: bool,
    pub side_b_culminated: bool,
    pub side_a_pgm_exhaustion_hr: Option<f64>,
    pub side_b_pgm_exhaustion_hr: Option<f64>,
    pub snapshots: Vec<TrialStepSnapshot>,
}
