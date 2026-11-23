//! Coupled Multi-Phase Operational Campaign Monte Carlo Sweep (`RS-T03` / `RM-T03`).
//! Computes platform-consistent per-branch and per-country `P10/P50/P90` loss quantiles,
//! time-series campaign envelopes, operational tornado/RDM tables, and culmination summaries.

use crate::campaign_trajectory::{
    simulate_operational_campaign_trial, BranchLossQuantilesDto, CampaignTimelinePointDto,
    CountryForceContribution, CountryLossQuantilesDto, CulminationSummaryDto,
    OperationalCampaignConfig, OperationalSideDraw, OperationalTrialOutcome, BRANCH_LABELS,
};
use crate::deterrence_and_rdm::{
    run_coalition_analytical_sweep, CampaignRegimeOutcome, CoalitionAnalyticalSweepReport,
    ExistentialDeterrenceSummary, SideAnalyticalInputs, TrialSideRealization,
};
use crate::rdm_sensitivity::build_operational_tornado_and_rdm;
use rand_core::RngCore;
use sim_core::{DeterministicRngHierarchy, SimCoreError};
use std::collections::BTreeMap;

fn u01(rng: &mut impl RngCore) -> f64 {
    (rng.next_u64() as f64) / (u64::MAX as f64)
}

fn sample_side(s: &SideAnalyticalInputs, nuc: bool, rng: &mut impl RngCore) -> OperationalSideDraw {
    let comm = s.committed_combat_power.sample(u01(rng));
    let rdy = s.readiness.sample(u01(rng));
    let pk = s.salvo_pk.sample(u01(rng));
    let interop = s.interoperability.sample(u01(rng));
    OperationalSideDraw {
        trial: TrialSideRealization {
            power: comm * rdy * pk * interop,
            breakpoint: s.will_to_fight_breakpoint.sample(u01(rng)),
            existential_threshold: s.existential_threat_threshold.sample(u01(rng)),
            nuclear_backed: nuc,
        },
        readiness: rdy,
        salvo_pk: pk,
    }
}

fn q_sorted(vals: &mut [f64]) -> [f64; 3] {
    if vals.is_empty() {
        return [0.0, 0.0, 0.0];
    }
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let pick = |q: f64| {
        let idx = ((vals.len() - 1) as f64 * q).round() as usize;
        vals[idx.min(vals.len() - 1)]
    };
    [pick(0.10), pick(0.50), pick(0.90)]
}

fn build_branch_quantiles(
    hulls: [u32; 4],
    trials: &[OperationalTrialOutcome],
    is_a: bool,
) -> Vec<BranchLossQuantilesDto> {
    (0..4)
        .map(|bi| {
            let mut ratios: Vec<f64> = trials
                .iter()
                .map(|t| {
                    if is_a {
                        t.branch_loss_a[bi]
                    } else {
                        t.branch_loss_b[bi]
                    }
                })
                .collect();
            let q = q_sorted(&mut ratios);
            let h = hulls[bi];
            BranchLossQuantilesDto {
                branch: BRANCH_LABELS[bi].to_string(),
                initial_hulls: h,
                loss_ratio_p10_p50_p90: q,
                lost_hulls_p10_p50_p90: [
                    (f64::from(h) * q[0]).round() as u32,
                    (f64::from(h) * q[1]).round() as u32,
                    (f64::from(h) * q[2]).round() as u32,
                ],
            }
        })
        .collect()
}

fn build_country_quantiles(
    contribs: &[CountryForceContribution],
    side_hulls: [u32; 4],
    trials: &[OperationalTrialOutcome],
    is_a: bool,
) -> Vec<CountryLossQuantilesDto> {
    if contribs.is_empty() {
        return Vec::new();
    }
    let mut per_country_ratios: Vec<Vec<f64>> =
        vec![Vec::with_capacity(trials.len()); contribs.len()];
    for t in trials {
        let br = if is_a {
            &t.branch_loss_a
        } else {
            &t.branch_loss_b
        };
        let side_lost: f64 = (0..4).map(|i| f64::from(side_hulls[i]) * br[i]).sum();
        let raw_losses: Vec<f64> = contribs
            .iter()
            .map(|c| {
                let exp_mult = (0.72 + 0.36 * c.lsg.clamp(0.25, 1.0)).clamp(0.65, 1.15);
                (0..4)
                    .map(|i| f64::from(c.hulls_by_branch[i]) * (br[i] * exp_mult).clamp(0.0, 0.98))
                    .sum()
            })
            .collect();
        let raw_sum: f64 = raw_losses.iter().sum();
        let norm = if raw_sum > 1e-6 {
            side_lost / raw_sum
        } else {
            0.0
        };
        for (ci, c) in contribs.iter().enumerate() {
            let init_h: u32 = c.hulls_by_branch.iter().copied().sum();
            let r = if init_h == 0 {
                0.0
            } else {
                ((raw_losses[ci] * norm) / f64::from(init_h)).clamp(0.0, 0.98)
            };
            per_country_ratios[ci].push(r);
        }
    }
    contribs
        .iter()
        .enumerate()
        .map(|(ci, c)| {
            let init_hulls: u32 = c.hulls_by_branch.iter().copied().sum();
            let q = q_sorted(&mut per_country_ratios[ci]);
            CountryLossQuantilesDto {
                iso3: c.iso3.clone(),
                side_index: c.side_index,
                initial_hulls: init_hulls,
                loss_ratio_p10_p50_p90: q,
                lost_hulls_p10_p50_p90: [
                    (f64::from(init_hulls) * q[0]).round() as u32,
                    (f64::from(init_hulls) * q[1]).round() as u32,
                    (f64::from(init_hulls) * q[2]).round() as u32,
                ],
            }
        })
        .collect()
}

fn build_timeline_quantiles(trials: &[OperationalTrialOutcome]) -> Vec<CampaignTimelinePointDto> {
    let n_pts = trials.first().map_or(0, |t| t.snapshots.len());
    (0..n_pts)
        .map(|pi| {
            let first = &trials[0].snapshots[pi];
            let mut la: Vec<f64> = trials.iter().map(|t| t.snapshots[pi].loss_a).collect();
            let mut lb: Vec<f64> = trials.iter().map(|t| t.snapshots[pi].loss_b).collect();
            let mut fl: Vec<f64> = trials.iter().map(|t| t.snapshots[pi].flot_km).collect();
            let mut sh: Vec<f64> = trials.iter().map(|t| t.snapshots[pi].shadow).collect();
            let mut pa: Vec<f64> = trials.iter().map(|t| t.snapshots[pi].pgm_a).collect();
            let mut pb: Vec<f64> = trials.iter().map(|t| t.snapshots[pi].pgm_b).collect();
            CampaignTimelinePointDto {
                elapsed_hours: first.elapsed_hours,
                phase_label: first.phase_label.to_string(),
                side_a_loss_p10_p50_p90: q_sorted(&mut la),
                side_b_loss_p10_p50_p90: q_sorted(&mut lb),
                flot_km_p10_p50_p90: q_sorted(&mut fl),
                escalation_shadow_p50: q_sorted(&mut sh)[1],
                side_a_pgm_remaining_p50: q_sorted(&mut pa)[1],
                side_b_pgm_remaining_p50: q_sorted(&mut pb)[1],
            }
        })
        .collect()
}

/// Executes the coupled 4-phase operational campaign Monte Carlo sweep (`RS-T03` / `RM-T03`).
pub fn run_operational_campaign_sweep(
    side_a: &SideAnalyticalInputs,
    side_b: &SideAnalyticalInputs,
    cfg: &OperationalCampaignConfig,
    master_seed: u64,
    run_count: u32,
) -> Result<CoalitionAnalyticalSweepReport, SimCoreError> {
    let mut base = run_coalition_analytical_sweep(side_a, side_b, master_seed, run_count)?;
    let static_baseline = base.regime_probabilities.clone();
    let n = run_count.clamp(8, 2_000);
    let hierarchy = DeterministicRngHierarchy::new(master_seed);
    let (nuc_a, nuc_b) = (
        side_a.has_active_nuclear_deterrent(),
        side_b.has_active_nuclear_deterrent(),
    );
    let mut counts: BTreeMap<String, u32> = [
        CampaignRegimeOutcome::SideAConventionalAdvantage,
        CampaignRegimeOutcome::OperationalStalemate,
        CampaignRegimeOutcome::SideBConventionalAdvantage,
        CampaignRegimeOutcome::ExistentialDeterrenceStandoff,
    ]
    .into_iter()
    .map(|r| (r.key().to_string(), 0))
    .collect();
    let mut conv_counts: BTreeMap<String, u32> = [
        CampaignRegimeOutcome::SideAConventionalAdvantage,
        CampaignRegimeOutcome::OperationalStalemate,
        CampaignRegimeOutcome::SideBConventionalAdvantage,
    ]
    .into_iter()
    .map(|r| (r.key().to_string(), 0))
    .collect();
    let mut trials = Vec::with_capacity(n as usize);
    for run_idx in 0..u64::from(n) {
        let mut rng = hierarchy.stream_for(run_idx, 6, 902);
        let ta = sample_side(side_a, nuc_a, &mut rng);
        let tb = sample_side(side_b, nuc_b, &mut rng);
        let outcome = simulate_operational_campaign_trial(ta, tb, cfg, Some(&mut rng));
        *counts
            .entry(outcome.final_regime.key().to_string())
            .or_insert(0) += 1;
        *conv_counts
            .entry(outcome.conventional_regime.key().to_string())
            .or_insert(0) += 1;
        trials.push(outcome);
    }
    let nf = f64::from(n);
    let mut la: Vec<f64> = trials.iter().map(|t| t.loss_a).collect();
    let mut lb: Vec<f64> = trials.iter().map(|t| t.loss_b).collect();
    let mut sh: Vec<f64> = trials.iter().map(|t| t.max_shadow).collect();
    let mut fl: Vec<f64> = trials.iter().map(|t| t.final_flot_km).collect();
    let mut ex_a: Vec<f64> = trials
        .iter()
        .filter_map(|t| t.side_a_pgm_exhaustion_hr)
        .collect();
    let mut ex_b: Vec<f64> = trials
        .iter()
        .filter_map(|t| t.side_b_pgm_exhaustion_hr)
        .collect();
    let probs: BTreeMap<String, f64> = counts
        .into_iter()
        .map(|(k, c)| (k, f64::from(c) / nf))
        .collect();
    let conv_probs: BTreeMap<String, f64> = conv_counts
        .into_iter()
        .map(|(k, c)| (k, f64::from(c) / nf))
        .collect();
    let standoff_p = probs
        .get(CampaignRegimeOutcome::ExistentialDeterrenceStandoff.key())
        .copied()
        .unwrap_or(0.0);
    let mean_sh = sh.iter().sum::<f64>() / nf;
    let mean_flot = fl.iter().sum::<f64>() / nf;
    let culm_a = trials.iter().filter(|t| t.side_a_culminated).count() as f64 / nf;
    let culm_b = trials.iter().filter(|t| t.side_b_culminated).count() as f64 / nf;
    let mut countries = build_country_quantiles(
        &cfg.side_a_countries,
        cfg.side_a_branches.hulls_by_branch,
        &trials,
        true,
    );
    countries.extend(build_country_quantiles(
        &cfg.side_b_countries,
        cfg.side_b_branches.hulls_by_branch,
        &trials,
        false,
    ));
    let (bars, rdm) = build_operational_tornado_and_rdm(side_a, side_b, cfg);
    base.regime_probabilities = probs;
    base.conventional_outcome_probabilities = conv_probs;
    base.static_baseline_probabilities = static_baseline;
    base.side_a_loss_ratio_p10_p50_p90 = q_sorted(&mut la);
    base.side_b_loss_ratio_p10_p50_p90 = q_sorted(&mut lb);
    base.deterrence_summary = ExistentialDeterrenceSummary {
        existential_standoff_probability: standoff_p,
        mean_escalation_shadow_index: mean_sh,
        p90_escalation_shadow_index: q_sorted(&mut sh)[2],
        ..base.deterrence_summary
    };
    base.side_a_branch_loss_quantiles =
        build_branch_quantiles(cfg.side_a_branches.hulls_by_branch, &trials, true);
    base.side_b_branch_loss_quantiles =
        build_branch_quantiles(cfg.side_b_branches.hulls_by_branch, &trials, false);
    base.country_loss_quantiles = countries;
    base.timeline_quantiles = build_timeline_quantiles(&trials);
    base.tornado_bars = bars;
    base.rdm_regret_table = rdm;
    base.culmination_summary = Some(CulminationSummaryDto {
        horizon_hours: cfg.horizon_hours.clamp(2.0, 720.0),
        side_a_culmination_probability: culm_a,
        side_b_culmination_probability: culm_b,
        side_a_pgm_exhaustion_hour_p50: (!ex_a.is_empty()).then(|| q_sorted(&mut ex_a)[1]),
        side_b_pgm_exhaustion_hour_p50: (!ex_b.is_empty()).then(|| q_sorted(&mut ex_b)[1]),
        mean_flot_km: (mean_flot * 10.0).round() / 10.0,
        flot_km_p10_p50_p90: q_sorted(&mut fl),
    });
    Ok(base)
}
