//! Coupled Multi-Phase Operational Campaign Trajectory Integrator (`RS-T03` / `RM-T03`).
//! Integrates physical hours (`2h..720h`), real `salvo_pk` & `readiness` draws, force-ratio-driven
//! PGM expenditure, and platform-consistent branch/side hull loss accounting (`OBS-20-10`, `OBS-20-11`).

use crate::campaign_types::TrialStepSnapshot;
pub use crate::campaign_types::{
    BranchForceProfile, BranchLossQuantilesDto, CampaignTimelinePointDto, CountryForceContribution,
    CountryLossQuantilesDto, CulminationSummaryDto, OperationalCampaignConfig, BRANCH_LABELS,
};
pub(crate) use crate::campaign_types::{OperationalSideDraw, OperationalTrialOutcome};
use crate::deterrence_and_rdm::CampaignRegimeOutcome;
use rand_core::RngCore;

fn u01(rng: &mut (impl RngCore + ?Sized)) -> f64 {
    (rng.next_u64() as f64) / (u64::MAX as f64)
}

fn rk4_attrit_pair(pair: (f64, f64), init: (f64, f64), rates: (f64, f64)) -> (f64, f64) {
    let scale = (init.0 + init.1).max(1e-6);
    let (xa, xb) = (pair.0 / scale, pair.1 / scale);
    let (xa0, xb0) = ((init.0 / scale).max(1e-6), (init.1 / scale).max(1e-6));
    let deriv = |x: f64, y: f64| -> (f64, f64) {
        let da = if x > 1e-7 {
            -rates.1 * y.max(0.0) * (x.max(0.0) / xa0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let db = if y > 1e-7 {
            -rates.0 * x.max(0.0) * (y.max(0.0) / xb0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (da, db)
    };
    let (da1, db1) = deriv(xa, xb);
    let (da2, db2) = deriv((xa + 0.5 * da1).max(0.0), (xb + 0.5 * db1).max(0.0));
    let (da3, db3) = deriv((xa + 0.5 * da2).max(0.0), (xb + 0.5 * db2).max(0.0));
    let (da4, db4) = deriv((xa + da3).max(0.0), (xb + db3).max(0.0));
    let na = (xa + (da1 + 2.0 * da2 + 2.0 * da3 + da4) / 6.0).clamp(0.0, xa);
    let nb = (xb + (db1 + 2.0 * db2 + 2.0 * db3 + db4) / 6.0).clamp(0.0, xb);
    (na * scale, nb * scale)
}

fn phase_label_for_elapsed(elapsed_hr: f64, frac: f64, maritime: bool) -> &'static str {
    if elapsed_hr <= 18.0 || frac <= 0.15 {
        "Phase I: Air/IADS/SEAD"
    } else if maritime && (elapsed_hr <= 72.0 || frac <= 0.45) {
        "Phase II: Maritime/Littoral Salvo"
    } else if frac <= 0.80 {
        "Phase III: Combined-Arms Maneuver"
    } else {
        "Phase IV: Sustainment & Termination"
    }
}

pub(crate) fn simulate_operational_campaign_trial(
    da: OperationalSideDraw,
    db: OperationalSideDraw,
    cfg: &OperationalCampaignConfig,
    mut rng: Option<&mut dyn RngCore>,
) -> OperationalTrialOutcome {
    let (a, b) = (da.trial, db.trial);
    let horizon = cfg.horizon_hours.clamp(2.0, 720.0);
    let n_steps = ((horizon * 3.0).round() as usize).max(6);
    let dt_hr = horizon / (n_steps as f64);
    let snap_steps = if n_steps == 6 {
        [0, 1, 2, 3, 4, 5, 6]
    } else {
        [0, 2, 5, 8, 13, 19, 24].map(|k| (n_steps * k) / 24)
    };
    let init_a = scaled_branch_vector(&cfg.side_a_branches, a.power);
    let init_b = scaled_branch_vector(&cfg.side_b_branches, b.power);
    let (mut cur_a, mut cur_b) = (init_a, init_b);
    let draw = |r: &mut Option<&mut dyn RngCore>| r.as_deref_mut().map_or(0.5, u01);
    let mut pgm_a = (0.78 + 0.24 * da.readiness + 0.20 * (draw(&mut rng) - 0.5)).clamp(0.65, 1.15);
    let mut pgm_b = (0.78 + 0.24 * db.readiness + 0.20 * (draw(&mut rng) - 0.5)).clamp(0.65, 1.15);
    let (jitter_a, jitter_b) = (0.90 + 0.20 * draw(&mut rng), 0.90 + 0.20 * draw(&mut rng));
    let (pk_a, pk_b) = (
        (da.salvo_pk / 0.68).clamp(0.55, 1.45),
        (db.salvo_pk / 0.68).clamp(0.55, 1.45),
    );
    let (mut pgm_ex_a, mut pgm_ex_b, mut flot_km, mut max_shadow) = (None, None, 0.0_f64, 0.0_f64);
    let mut snapshots = Vec::with_capacity(snap_steps.len());

    for step in 0..=n_steps {
        let elapsed = (step as f64) * dt_hr;
        let (br_a, br_b) = (
            branch_loss_ratios(&init_a, &cur_a),
            branch_loss_ratios(&init_b, &cur_b),
        );
        let loss_a =
            platform_loss_ratio(&cfg.side_a_branches.hulls_by_branch, &br_a, &init_a, &cur_a);
        let loss_b =
            platform_loss_ratio(&cfg.side_b_branches.hulls_by_branch, &br_b, &init_b, &cur_b);
        let sh = shadow_idx(a.nuclear_backed, loss_a, a.existential_threshold).max(shadow_idx(
            b.nuclear_backed,
            loss_b,
            b.existential_threshold,
        ));
        max_shadow = max_shadow.max(sh);
        if snap_steps.contains(&step) {
            let frac = (step as f64) / (n_steps as f64);
            snapshots.push(TrialStepSnapshot {
                elapsed_hours: (elapsed * 10.0).round() / 10.0,
                phase_label: phase_label_for_elapsed(elapsed, frac, cfg.is_maritime_theater),
                loss_a,
                loss_b,
                flot_km,
                shadow: sh,
                pgm_a: pgm_a.clamp(0.0, 1.0),
                pgm_b: pgm_b.clamp(0.0, 1.0),
            });
        }
        if step == n_steps {
            break;
        }

        let t_mid = elapsed + 0.5 * dt_hr;
        let tempo = (0.0050 / (1.0 + t_mid / 140.0).powf(0.32)) * dt_hr;
        let pgm_mult_a = if pgm_a > 0.15 { 1.0 } else { 0.62 };
        let pgm_mult_b = if pgm_b > 0.15 { 1.0 } else { 0.62 };
        let air_w = if t_mid < 36.0 { 1.45 } else { 0.88 };
        let nav_w = if cfg.is_maritime_theater { 1.35 } else { 0.55 };
        let gnd_w = if t_mid < 12.0 { 0.65 } else { 1.22 };

        let iads_shield_a =
            (1.0 - 0.22 * (cur_a[3] / (cur_a[3] + cur_b[1] + 1.0))).clamp(0.72, 1.0);
        let iads_shield_b =
            (1.0 - 0.22 * (cur_b[3] / (cur_b[3] + cur_a[1] + 1.0))).clamp(0.72, 1.0);
        (cur_a[1], cur_b[1]) = rk4_attrit_pair(
            (cur_a[1], cur_b[1]),
            (init_a[1], init_b[1]),
            (
                tempo * air_w * 1.15 * pk_a * iads_shield_b * jitter_a * pgm_mult_a,
                tempo * air_w * 1.15 * pk_b * iads_shield_a * jitter_b * pgm_mult_b,
            ),
        );
        let air_eff_a = cur_a[1] + 0.35 * cur_a[3];
        let air_eff_b = cur_b[1] + 0.35 * cur_b[3];
        let air_denom = air_eff_a + air_eff_b + 1.0;
        (cur_a[3], cur_b[3]) = rk4_attrit_pair(
            (cur_a[3], cur_b[3]),
            (init_a[3], init_b[3]),
            (
                tempo * air_w * 0.85 * pk_a * (0.75 + air_eff_a / air_denom),
                tempo * air_w * 0.85 * pk_b * (0.75 + air_eff_b / air_denom),
            ),
        );

        let air_sup_a = ((cur_a[1] + 0.5 * cur_a[3] + 1.0) / (cur_b[1] + 0.5 * cur_b[3] + 1.0))
            .clamp(0.45, 2.2);
        let air_sup_b = (1.0 / air_sup_a).clamp(0.45, 2.2);
        (cur_a[2], cur_b[2]) = rk4_attrit_pair(
            (cur_a[2], cur_b[2]),
            (init_a[2], init_b[2]),
            (
                tempo * nav_w * 1.05 * pk_a * air_sup_a.sqrt() * jitter_a * pgm_mult_a,
                tempo * nav_w * 1.05 * pk_b * air_sup_b.sqrt() * jitter_b * pgm_mult_b,
            ),
        );

        let enab_a = 0.85 + 0.30 * (cur_a[3] / init_a[3].max(1.0));
        let enab_b = 0.85 + 0.30 * (cur_b[3] / init_b[3].max(1.0));
        (cur_a[0], cur_b[0]) = rk4_attrit_pair(
            (cur_a[0], cur_b[0]),
            (init_a[0], init_b[0]),
            (
                tempo * gnd_w * 0.95 * pk_a * air_sup_a.powf(0.45) * enab_a * jitter_a * pgm_mult_a,
                tempo * gnd_w * 0.95 * pk_b * air_sup_b.powf(0.45) * enab_b * jitter_b * pgm_mult_b,
            ),
        );

        let tot_a: f64 = cur_a.iter().sum::<f64>().max(1e-3);
        let tot_b: f64 = cur_b.iter().sum::<f64>().max(1e-3);
        let net_bal = (tot_a - tot_b) / (tot_a + tot_b);
        flot_km += net_bal * (dt_hr * 0.65) * (0.5 + 0.5 * pgm_mult_a.min(pgm_mult_b));

        let opp_share_a = (tot_b / (tot_a + tot_b)).clamp(0.05, 0.95);
        let opp_share_b = 1.0 - opp_share_a;
        let base_burn = (0.0038 + 0.0040 * air_w) * dt_hr;
        pgm_a =
            (pgm_a - base_burn * (2.0 * opp_share_a).powf(1.30) * (1.15 - 0.25 * loss_a)).max(0.0);
        pgm_b =
            (pgm_b - base_burn * (2.0 * opp_share_b).powf(1.30) * (1.15 - 0.25 * loss_b)).max(0.0);
        if pgm_a <= 0.15 && pgm_ex_a.is_none() {
            pgm_ex_a = Some(((elapsed + dt_hr) * 10.0).round() / 10.0);
        }
        if pgm_b <= 0.15 && pgm_ex_b.is_none() {
            pgm_ex_b = Some(((elapsed + dt_hr) * 10.0).round() / 10.0);
        }
    }

    let br_a = branch_loss_ratios(&init_a, &cur_a);
    let br_b = branch_loss_ratios(&init_b, &cur_b);
    let loss_a = platform_loss_ratio(&cfg.side_a_branches.hulls_by_branch, &br_a, &init_a, &cur_a);
    let loss_b = platform_loss_ratio(&cfg.side_b_branches.hulls_by_branch, &br_b, &init_b, &cur_b);
    let rem_a: f64 = cur_a.iter().sum::<f64>().max(1e-3);
    let rem_b: f64 = cur_b.iter().sum::<f64>().max(1e-3);
    let conv = classify_campaign_end_outcome(
        a.breakpoint,
        b.breakpoint,
        loss_a,
        loss_b,
        rem_a,
        rem_b,
        flot_km,
    );
    let ext = (a.nuclear_backed && loss_a >= a.existential_threshold)
        || (b.nuclear_backed && loss_b >= b.existential_threshold);
    OperationalTrialOutcome {
        loss_a,
        loss_b,
        branch_loss_a: br_a,
        branch_loss_b: br_b,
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

fn classify_campaign_end_outcome(
    bp_a: f64,
    bp_b: f64,
    loss_a: f64,
    loss_b: f64,
    rem_a: f64,
    rem_b: f64,
    flot_km: f64,
) -> CampaignRegimeOutcome {
    match (loss_a >= bp_a, loss_b >= bp_b) {
        (false, true) => CampaignRegimeOutcome::SideAConventionalAdvantage,
        (true, false) => CampaignRegimeOutcome::SideBConventionalAdvantage,
        _ if rem_a > rem_b * 1.22 || (flot_km > 8.0 && loss_b > loss_a * 1.15) => {
            CampaignRegimeOutcome::SideAConventionalAdvantage
        }
        _ if rem_b > rem_a * 1.22 || (flot_km < -8.0 && loss_a > loss_b * 1.15) => {
            CampaignRegimeOutcome::SideBConventionalAdvantage
        }
        _ => CampaignRegimeOutcome::OperationalStalemate,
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
    let s = total_power.max(1e-3) / raw_sum;
    prof.power_by_branch.map(|v| v * s)
}

fn platform_loss_ratio(hulls: &[u32; 4], br: &[f64; 4], init: &[f64; 4], cur: &[f64; 4]) -> f64 {
    let tot_h: u32 = hulls.iter().copied().sum();
    if tot_h > 0 {
        let lost_h: f64 = (0..4).map(|i| f64::from(hulls[i]) * br[i]).sum();
        return (lost_h / f64::from(tot_h)).clamp(0.0, 0.98);
    }
    let i_sum: f64 = init.iter().sum();
    if i_sum <= 1e-9 {
        0.0
    } else {
        ((i_sum - cur.iter().sum::<f64>()) / i_sum).clamp(0.0, 0.98)
    }
}

fn shadow_idx(nuc: bool, loss: f64, thr: f64) -> f64 {
    if nuc {
        (loss / thr.max(0.05)).clamp(0.0, 1.0)
    } else {
        0.0
    }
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
