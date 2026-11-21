//! Coupled Multi-Phase Operational Campaign Trajectory Integrator (`RS-T03` / `OBS-17-1` / `OBS-17-2`).

use crate::campaign_types::TrialStepSnapshot;
pub use crate::campaign_types::{
    BranchForceProfile, BranchLossQuantilesDto, CampaignTimelinePointDto, CountryForceContribution,
    CountryLossQuantilesDto, CulminationSummaryDto, OperationalCampaignConfig, BRANCH_LABELS,
};
use crate::deterrence_and_rdm::{
    classify_conventional_outcome, CampaignRegimeOutcome, TrialSideRealization,
};
use rand_core::RngCore;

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

fn u01(rng: &mut impl RngCore) -> f64 {
    (rng.next_u64() as f64) / (u64::MAX as f64)
}

fn rk4_attrit_pair(a: f64, b: f64, k_ab: f64, k_ba: f64, dt: f64) -> (f64, f64) {
    let scale = (a + b).max(1e-6);
    let (xa, xb) = (a / scale, b / scale);
    let deriv = |x: f64, y: f64| -> (f64, f64) {
        let dx = if x > 1e-6 { -k_ba * y.max(0.0) } else { 0.0 };
        let dy = if y > 1e-6 { -k_ab * x.max(0.0) } else { 0.0 };
        (dx, dy)
    };
    let (da1, db1) = deriv(xa, xb);
    let (da2, db2) = deriv(
        (xa + 0.5 * dt * da1).max(0.0),
        (xb + 0.5 * dt * db1).max(0.0),
    );
    let (da3, db3) = deriv(
        (xa + 0.5 * dt * da2).max(0.0),
        (xb + 0.5 * dt * db2).max(0.0),
    );
    let (da4, db4) = deriv((xa + dt * da3).max(0.0), (xb + dt * db3).max(0.0));
    let na = (xa + (dt / 6.0) * (da1 + 2.0 * da2 + 2.0 * da3 + da4)).clamp(0.0, xa);
    let nb = (xb + (dt / 6.0) * (db1 + 2.0 * db2 + 2.0 * db3 + db4)).clamp(0.0, xb);
    (na * scale, nb * scale)
}

fn phase_label_for_frac(f: f64, maritime: bool) -> &'static str {
    if f <= 0.20 {
        "Phase I: Air/IADS/SEAD"
    } else if f <= 0.45 && maritime {
        "Phase II: Maritime/Littoral Salvo"
    } else if f <= 0.80 {
        "Phase III: Combined-Arms Maneuver"
    } else {
        "Phase IV: Sustainment & Termination"
    }
}

pub(crate) fn simulate_operational_campaign_trial(
    a: TrialSideRealization,
    b: TrialSideRealization,
    cfg: &OperationalCampaignConfig,
    rng: &mut impl RngCore,
) -> OperationalTrialOutcome {
    const N_STEPS: usize = 24;
    const SNAP_STEPS: [usize; 7] = [0, 2, 5, 8, 13, 19, 24];
    let horizon = cfg.horizon_hours.clamp(2.0, 720.0);
    let dt_hr = horizon / (N_STEPS as f64);
    let horizon_scale = (horizon / 168.0).powf(0.45).clamp(0.32, 1.35);

    let init_a = scaled_branch_vector(&cfg.side_a_branches, a.power);
    let init_b = scaled_branch_vector(&cfg.side_b_branches, b.power);
    let (mut cur_a, mut cur_b) = (init_a, init_b);
    let mut pgm_a = (0.85 + 0.30 * u01(rng)).clamp(0.65, 1.15);
    let mut pgm_b = (0.85 + 0.30 * u01(rng)).clamp(0.65, 1.15);
    let (mut pgm_ex_a, mut pgm_ex_b) = (None, None);
    let (mut flot_km, mut max_shadow) = (0.0_f64, 0.0_f64);
    let mut snapshots = Vec::with_capacity(SNAP_STEPS.len());
    let jitter_a = 0.88 + 0.24 * u01(rng);
    let jitter_b = 0.88 + 0.24 * u01(rng);

    for step in 0..=N_STEPS {
        let elapsed = (step as f64) * dt_hr;
        let frac = (step as f64) / (N_STEPS as f64);
        let loss_a = weighted_loss_ratio(&init_a, &cur_a);
        let loss_b = weighted_loss_ratio(&init_b, &cur_b);
        let sh_a = if a.nuclear_backed {
            (loss_a / a.existential_threshold.max(0.05)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let sh_b = if b.nuclear_backed {
            (loss_b / b.existential_threshold.max(0.05)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let sh = sh_a.max(sh_b);
        max_shadow = max_shadow.max(sh);

        if SNAP_STEPS.contains(&step) {
            snapshots.push(TrialStepSnapshot {
                elapsed_hours: (elapsed * 10.0).round() / 10.0,
                phase_label: phase_label_for_frac(frac, cfg.is_maritime_theater),
                loss_a,
                loss_b,
                flot_km,
                shadow: sh,
                pgm_a: pgm_a.clamp(0.0, 1.0),
                pgm_b: pgm_b.clamp(0.0, 1.0),
            });
        }
        if step == N_STEPS {
            break;
        }

        let tempo = (0.42 * horizon_scale) / (N_STEPS as f64);
        let pgm_mult_a = if pgm_a > 0.15 { 1.0 } else { 0.62 };
        let pgm_mult_b = if pgm_b > 0.15 { 1.0 } else { 0.62 };
        let air_w = if frac < 0.35 { 1.45 } else { 0.85 };
        let nav_w = if cfg.is_maritime_theater { 1.35 } else { 0.55 };
        let gnd_w = if frac < 0.18 { 0.45 } else { 1.25 };

        let air_eff_a = cur_a[1] + 0.35 * cur_a[3];
        let air_eff_b = cur_b[1] + 0.35 * cur_b[3];
        (cur_a[1], cur_b[1]) = rk4_attrit_pair(
            cur_a[1],
            cur_b[1],
            tempo * air_w * 1.15 * jitter_a * pgm_mult_a,
            tempo * air_w * 1.15 * jitter_b * pgm_mult_b,
            1.0,
        );
        let air_denom = air_eff_a + air_eff_b + 1.0;
        (cur_a[3], cur_b[3]) = rk4_attrit_pair(
            cur_a[3],
            cur_b[3],
            tempo * air_w * 0.85 * (0.75 + air_eff_a / air_denom),
            tempo * air_w * 0.85 * (0.75 + air_eff_b / air_denom),
            1.0,
        );

        let air_sup_a = ((cur_a[1] + 0.5 * cur_a[3] + 1.0) / (cur_b[1] + 0.5 * cur_b[3] + 1.0))
            .clamp(0.45, 2.2);
        let air_sup_b = (1.0 / air_sup_a).clamp(0.45, 2.2);

        (cur_a[2], cur_b[2]) = rk4_attrit_pair(
            cur_a[2],
            cur_b[2],
            tempo * nav_w * 1.05 * air_sup_a.sqrt() * jitter_a * pgm_mult_a,
            tempo * nav_w * 1.05 * air_sup_b.sqrt() * jitter_b * pgm_mult_b,
            1.0,
        );

        let enab_a = 0.85 + 0.30 * (cur_a[3] / init_a[3].max(1.0));
        let enab_b = 0.85 + 0.30 * (cur_b[3] / init_b[3].max(1.0));
        (cur_a[0], cur_b[0]) = rk4_attrit_pair(
            cur_a[0],
            cur_b[0],
            tempo * gnd_w * 0.95 * air_sup_a.powf(0.45) * enab_a * jitter_a * pgm_mult_a,
            tempo * gnd_w * 0.95 * air_sup_b.powf(0.45) * enab_b * jitter_b * pgm_mult_b,
            1.0,
        );

        let tot_a: f64 = cur_a.iter().sum::<f64>().max(1e-3);
        let tot_b: f64 = cur_b.iter().sum::<f64>().max(1e-3);
        let net_bal = (tot_a - tot_b) / (tot_a + tot_b);
        flot_km += net_bal * (dt_hr * 0.65) * (0.5 + 0.5 * pgm_mult_a.min(pgm_mult_b));

        pgm_a = (pgm_a - (0.022 + 0.024 * air_w) * (dt_hr / 7.0) * (1.25 - 0.25 * loss_a)).max(0.0);
        pgm_b = (pgm_b - (0.022 + 0.024 * air_w) * (dt_hr / 7.0) * (1.25 - 0.25 * loss_b)).max(0.0);
        if pgm_a <= 0.15 && pgm_ex_a.is_none() {
            pgm_ex_a = Some(((elapsed + dt_hr) * 10.0).round() / 10.0);
        }
        if pgm_b <= 0.15 && pgm_ex_b.is_none() {
            pgm_ex_b = Some(((elapsed + dt_hr) * 10.0).round() / 10.0);
        }
    }

    let loss_a = weighted_loss_ratio(&init_a, &cur_a);
    let loss_b = weighted_loss_ratio(&init_b, &cur_b);
    let conv = classify_conventional_outcome(a, b, loss_a, loss_b);
    let ext = (a.nuclear_backed && loss_a >= a.existential_threshold)
        || (b.nuclear_backed && loss_b >= b.existential_threshold);
    OperationalTrialOutcome {
        loss_a,
        loss_b,
        branch_loss_a: branch_loss_ratios(&init_a, &cur_a),
        branch_loss_b: branch_loss_ratios(&init_b, &cur_b),
        conventional_regime: conv,
        final_regime: if ext {
            CampaignRegimeOutcome::ExistentialDeterrenceStandoff
        } else {
            conv
        },
        max_shadow,
        final_flot_km: (flot_km * 10.0).round() / 10.0,
        side_a_culminated: pgm_a <= 0.15 || loss_a >= a.breakpoint,
        side_b_culminated: pgm_b <= 0.15 || loss_b >= b.breakpoint,
        side_a_pgm_exhaustion_hr: pgm_ex_a,
        side_b_pgm_exhaustion_hr: pgm_ex_b,
        snapshots,
    }
}

fn scaled_branch_vector(prof: &BranchForceProfile, total_power: f64) -> [f64; 4] {
    let raw_sum: f64 = prof.power_by_branch.iter().sum();
    if raw_sum <= 1e-6 {
        return [
            total_power * 0.45,
            total_power * 0.25,
            total_power * 0.15,
            total_power * 0.15,
        ];
    }
    let scale = total_power.max(1e-3) / raw_sum;
    [
        prof.power_by_branch[0] * scale,
        prof.power_by_branch[1] * scale,
        prof.power_by_branch[2] * scale,
        prof.power_by_branch[3] * scale,
    ]
}

fn weighted_loss_ratio(init: &[f64; 4], cur: &[f64; 4]) -> f64 {
    let i_sum: f64 = init.iter().sum();
    if i_sum <= 1e-9 {
        return 0.0;
    }
    let c_sum: f64 = cur.iter().sum();
    ((i_sum - c_sum) / i_sum).clamp(0.0, 0.98)
}

fn branch_loss_ratios(init: &[f64; 4], cur: &[f64; 4]) -> [f64; 4] {
    let mut out = [0.0; 4];
    for i in 0..4 {
        out[i] = if init[i] > 1e-6 {
            ((init[i] - cur[i]) / init[i]).clamp(0.0, 0.98)
        } else {
            0.0
        };
    }
    out
}
