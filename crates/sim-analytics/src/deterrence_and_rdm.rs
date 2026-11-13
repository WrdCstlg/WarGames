//! Existential Nuclear Deterrence War-Termination Factor (`D-019` / `RR-3144-A`)
//! and Deterministic `ChaCha8Rng` Uncertainty Sweep (`GW-T04` / `UC-2`).

use crate::rdm_sensitivity::{build_rdm_regret_table, build_tornado_bars};
pub use crate::rdm_sensitivity::{RdmStrategyRow, SensitivityTornadoBar};
use polemos_schemas::DeterrencePostureKind;
use rand_core::RngCore;
use serde::{Deserialize, Serialize};
use sim_core::{DeterministicRngHierarchy, SimCoreError};
use std::collections::BTreeMap;

/// Exploratory war-termination & operational regime classification (`D-019`, Guardrail 5).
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

/// Triangular uncertainty bounds `[low, mode, high]` aggregated from `SourcedValue` inputs.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TriBand {
    pub low: f64,
    pub mode: f64,
    pub high: f64,
}

impl TriBand {
    pub fn sample(self, u01: f64) -> f64 {
        let lo = self.low.min(self.mode);
        let hi = self.high.max(self.mode);
        let span = hi - lo;
        if span <= 1e-12 {
            return self.mode;
        }
        let u = u01.clamp(0.0, 1.0);
        let fc = ((self.mode - lo) / span).clamp(0.0, 1.0);
        if u < fc {
            lo + (u * span * (self.mode - lo)).sqrt()
        } else {
            hi - ((1.0 - u) * span * (hi - self.mode)).sqrt()
        }
    }
}

/// Aggregated coalition side parameters entering Monte Carlo, Sensitivity, and RDM analysis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SideAnalyticalInputs {
    pub side_id: String,
    pub committed_combat_power: TriBand,
    pub readiness: TriBand,
    pub salvo_pk: TriBand,
    pub interoperability: TriBand,
    pub will_to_fight_breakpoint: TriBand,
    pub existential_threat_threshold: TriBand,
    pub deterrence_posture: DeterrencePostureKind,
    pub enable_extended_umbrella: bool,
}

impl SideAnalyticalInputs {
    pub const fn has_active_nuclear_deterrent(&self) -> bool {
        matches!(
            self.deterrence_posture,
            DeterrencePostureKind::IndependentDeterrent
        ) || (matches!(
            self.deterrence_posture,
            DeterrencePostureKind::ExtendedUmbrella
        ) && self.enable_extended_umbrella)
    }
}

/// Sampled realization parameters for one side in a single Monte Carlo trial.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TrialSideRealization {
    pub power: f64,
    pub breakpoint: f64,
    pub existential_threshold: f64,
    pub nuclear_backed: bool,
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoalitionAnalyticalSweepReport {
    pub exploratory_notice: String,
    pub run_count: u32,
    pub regime_probabilities: BTreeMap<String, f64>,
    pub side_a_loss_ratio_p10_p50_p90: [f64; 3],
    pub side_b_loss_ratio_p10_p50_p90: [f64; 3],
    pub deterrence_summary: ExistentialDeterrenceSummary,
    pub tornado_bars: Vec<SensitivityTornadoBar>,
    pub rdm_regret_table: Vec<RdmStrategyRow>,
}

/// Evaluates `(loss_ratio_a, loss_ratio_b, regime, escalation_shadow_index)` for one trial.
/// Per `D-019` (`Mazarr et al. 2021, 10.7249/RR3144`), a nuclear-backed state whose losses cross
/// `existential_threshold` refuses conventional capitulation and enters `ExistentialDeterrenceStandoff`.
pub fn evaluate_trial_realization(
    a: TrialSideRealization,
    b: TrialSideRealization,
) -> (f64, f64, CampaignRegimeOutcome, f64) {
    let pa = a.power.max(1e-3);
    let pb = b.power.max(1e-3);
    let sum_sq = pa * pa + pb * pb;
    let loss_a = (0.72 * (pb * pb) / sum_sq).clamp(0.02, 0.96);
    let loss_b = (0.72 * (pa * pa) / sum_sq).clamp(0.02, 0.96);

    let shadow_a = if a.nuclear_backed {
        (loss_a / a.existential_threshold.max(0.05)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let shadow_b = if b.nuclear_backed {
        (loss_b / b.existential_threshold.max(0.05)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let shadow = shadow_a.max(shadow_b);

    let existential_triggered = (a.nuclear_backed && loss_a >= a.existential_threshold)
        || (b.nuclear_backed && loss_b >= b.existential_threshold);
    if existential_triggered {
        return (
            loss_a,
            loss_b,
            CampaignRegimeOutcome::ExistentialDeterrenceStandoff,
            shadow,
        );
    }

    let a_collapsed = loss_a >= a.breakpoint;
    let b_collapsed = loss_b >= b.breakpoint;
    let regime = match (a_collapsed, b_collapsed) {
        (false, true) => CampaignRegimeOutcome::SideAConventionalAdvantage,
        (true, false) => CampaignRegimeOutcome::SideBConventionalAdvantage,
        _ if pa > pb * 1.25 => CampaignRegimeOutcome::SideAConventionalAdvantage,
        _ if pb > pa * 1.25 => CampaignRegimeOutcome::SideBConventionalAdvantage,
        _ => CampaignRegimeOutcome::OperationalStalemate,
    };
    (loss_a, loss_b, regime, shadow)
}

fn quantile_sorted(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * q.clamp(0.0, 1.0)).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn u01_from_rng(rng: &mut impl RngCore) -> f64 {
    (rng.next_u64() as f64) / (u64::MAX as f64)
}

/// Runs deterministic `ChaCha8Rng` Monte Carlo uncertainty sweep, sensitivity tornado, and RDM regret analysis.
pub fn run_coalition_analytical_sweep(
    side_a: &SideAnalyticalInputs,
    side_b: &SideAnalyticalInputs,
    master_seed: u64,
    run_count: u32,
) -> Result<CoalitionAnalyticalSweepReport, SimCoreError> {
    let n = run_count.clamp(8, 2_000);
    let hierarchy = DeterministicRngHierarchy::new(master_seed);
    let nuc_a = side_a.has_active_nuclear_deterrent();
    let nuc_b = side_b.has_active_nuclear_deterrent();
    let mut counts: BTreeMap<String, u32> = [
        CampaignRegimeOutcome::SideAConventionalAdvantage,
        CampaignRegimeOutcome::OperationalStalemate,
        CampaignRegimeOutcome::SideBConventionalAdvantage,
        CampaignRegimeOutcome::ExistentialDeterrenceStandoff,
    ]
    .into_iter()
    .map(|r| (r.key().to_string(), 0))
    .collect();
    let mut losses_a = Vec::with_capacity(n as usize);
    let mut losses_b = Vec::with_capacity(n as usize);
    let mut shadows = Vec::with_capacity(n as usize);

    for run_idx in 0..u64::from(n) {
        let mut rng = hierarchy.stream_for(run_idx, 6, 901);
        let eff_a = side_a.committed_combat_power.sample(u01_from_rng(&mut rng))
            * side_a.readiness.sample(u01_from_rng(&mut rng))
            * side_a.salvo_pk.sample(u01_from_rng(&mut rng))
            * side_a.interoperability.sample(u01_from_rng(&mut rng));
        let eff_b = side_b.committed_combat_power.sample(u01_from_rng(&mut rng))
            * side_b.readiness.sample(u01_from_rng(&mut rng))
            * side_b.salvo_pk.sample(u01_from_rng(&mut rng))
            * side_b.interoperability.sample(u01_from_rng(&mut rng));
        let trial_a = TrialSideRealization {
            power: eff_a,
            breakpoint: side_a
                .will_to_fight_breakpoint
                .sample(u01_from_rng(&mut rng)),
            existential_threshold: side_a
                .existential_threat_threshold
                .sample(u01_from_rng(&mut rng)),
            nuclear_backed: nuc_a,
        };
        let trial_b = TrialSideRealization {
            power: eff_b,
            breakpoint: side_b
                .will_to_fight_breakpoint
                .sample(u01_from_rng(&mut rng)),
            existential_threshold: side_b
                .existential_threat_threshold
                .sample(u01_from_rng(&mut rng)),
            nuclear_backed: nuc_b,
        };
        let (la, lb, reg, sh) = evaluate_trial_realization(trial_a, trial_b);
        losses_a.push(la);
        losses_b.push(lb);
        shadows.push(sh);
        *counts.entry(reg.key().to_string()).or_insert(0) += 1;
    }

    losses_a.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    losses_b.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    shadows.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let probs: BTreeMap<String, f64> = counts
        .into_iter()
        .map(|(k, c)| (k, f64::from(c) / f64::from(n)))
        .collect();
    let standoff_p = probs
        .get(CampaignRegimeOutcome::ExistentialDeterrenceStandoff.key())
        .copied()
        .unwrap_or(0.0);
    let mean_sh = shadows.iter().sum::<f64>() / (shadows.len() as f64);

    Ok(CoalitionAnalyticalSweepReport {
        exploratory_notice: "EXPLORATORY MODELING ONLY (Dewar MR-1750 / Davis MR-638): Outputs show outcome distributions conditional on cited open-source assumptions, never point predictions. Conventional forces only; zero WMD playable.".to_string(),
        run_count: n,
        regime_probabilities: probs,
        side_a_loss_ratio_p10_p50_p90: [quantile_sorted(&losses_a, 0.10), quantile_sorted(&losses_a, 0.50), quantile_sorted(&losses_a, 0.90)],
        side_b_loss_ratio_p10_p50_p90: [quantile_sorted(&losses_b, 0.10), quantile_sorted(&losses_b, 0.50), quantile_sorted(&losses_b, 0.90)],
        deterrence_summary: ExistentialDeterrenceSummary {
            side_a_nuclear_backed: nuc_a,
            side_b_nuclear_backed: nuc_b,
            side_a_existential_threshold: side_a.existential_threat_threshold.mode,
            side_b_existential_threshold: side_b.existential_threat_threshold.mode,
            existential_standoff_probability: standoff_p,
            mean_escalation_shadow_index: mean_sh,
            p90_escalation_shadow_index: quantile_sorted(&shadows, 0.90),
            deterrence_mechanism_note: "Per D-019 and Mazarr et al. (RAND RR-3144), nuclear-backed states do not accept unconditional conventional capitulation once losses cross their existential threat threshold; conflict shifts into an escalation-shadow standoff.".to_string(),
        },
        tornado_bars: build_tornado_bars(side_a, side_b),
        rdm_regret_table: build_rdm_regret_table(side_a, side_b),
    })
}
