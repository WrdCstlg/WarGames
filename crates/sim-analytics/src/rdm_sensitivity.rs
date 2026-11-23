//! Sensitivity Tornado & Lempert Robust Decision Making (`MR-1626`) Regret Evaluation (`GW-T04`).

use crate::deterrence_and_rdm::SideAnalyticalInputs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SensitivityTornadoBar {
    pub parameter_name: String,
    pub low_metric: f64,
    pub base_metric: f64,
    pub high_metric: f64,
    pub swing_magnitude: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RdmStrategyRow {
    pub strategy_id: String,
    pub description: String,
    pub utility_by_future: BTreeMap<String, f64>,
    pub max_regret: f64,
    pub mean_regret: f64,
}

fn net_advantage_metric(pa: f64, pb: f64) -> f64 {
    (pa - pb) / (pa + pb).max(1e-3)
}

fn mode_effective_power(s: &SideAnalyticalInputs) -> f64 {
    s.committed_combat_power.mode * s.readiness.mode * s.salvo_pk.mode * s.interoperability.mode
}

pub fn build_tornado_bars(
    a: &SideAnalyticalInputs,
    b: &SideAnalyticalInputs,
) -> Vec<SensitivityTornadoBar> {
    let base_a = mode_effective_power(a);
    let base_b = mode_effective_power(b);
    let base_m = net_advantage_metric(base_a, base_b);
    let p_a = a.committed_combat_power;
    let r_a = a.readiness;
    let k_a = a.salvo_pk;
    let p_b = b.committed_combat_power;
    let r_b = b.readiness;
    let factors = [
        (
            "Side A Committed Force",
            p_a.low / p_a.mode.max(1e-6),
            p_a.high / p_a.mode.max(1e-6),
            true,
        ),
        (
            "Side A Readiness",
            r_a.low / r_a.mode.max(1e-6),
            r_a.high / r_a.mode.max(1e-6),
            true,
        ),
        (
            "Side A Salvo Pk",
            k_a.low / k_a.mode.max(1e-6),
            k_a.high / k_a.mode.max(1e-6),
            true,
        ),
        (
            "Side B Committed Force",
            p_b.low / p_b.mode.max(1e-6),
            p_b.high / p_b.mode.max(1e-6),
            false,
        ),
        (
            "Side B Readiness",
            r_b.low / r_b.mode.max(1e-6),
            r_b.high / r_b.mode.max(1e-6),
            false,
        ),
    ];
    let mut bars: Vec<SensitivityTornadoBar> = factors
        .into_iter()
        .map(|(name, r_lo, r_hi, is_a)| {
            let (m_lo, m_hi) = if is_a {
                (
                    net_advantage_metric(base_a * r_lo, base_b),
                    net_advantage_metric(base_a * r_hi, base_b),
                )
            } else {
                (
                    net_advantage_metric(base_a, base_b * r_lo),
                    net_advantage_metric(base_a, base_b * r_hi),
                )
            };
            SensitivityTornadoBar {
                parameter_name: name.to_string(),
                low_metric: m_lo,
                base_metric: base_m,
                high_metric: m_hi,
                swing_magnitude: (m_hi - m_lo).abs(),
            }
        })
        .collect();
    bars.sort_by(|x, y| {
        y.swing_magnitude
            .partial_cmp(&x.swing_magnitude)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    bars
}

const RDM_STRATEGIES: [(&str, &str, f64, f64); 3] = [
    (
        "calibrated_denial",
        "Calibrated conventional denial below adversary existential threshold",
        1.00,
        0.12,
    ),
    (
        "defense_in_depth",
        "Dispersed resilient defense-in-depth with reserve preservation",
        0.88,
        0.04,
    ),
    (
        "maximal_counter_offensive",
        "High-commitment surge (elevated escalation shadow if nuclear-backed)",
        1.24,
        0.34,
    ),
];

const RDM_FUTURES: [(&str, f64, f64, f64); 4] = [
    ("F1_Baseline", 1.0, 1.0, 1.0),
    ("F2_LowReadiness", 0.78, 1.05, 1.0),
    ("F3_AdversarySurge", 0.95, 1.30, 1.15),
    ("F4_AcuteEscalationShadow", 1.05, 1.0, 1.85),
];

fn finalize_regrets(
    raw: Vec<(String, String, BTreeMap<String, f64>)>,
    best: &BTreeMap<String, f64>,
) -> Vec<RdmStrategyRow> {
    raw.into_iter()
        .map(|(strategy_id, description, utility_by_future)| {
            let regrets: Vec<f64> = utility_by_future
                .iter()
                .map(|(f, &u)| (best[f] - u).max(0.0))
                .collect();
            let max_regret = regrets.iter().copied().fold(0.0_f64, f64::max);
            let mean_regret = regrets.iter().sum::<f64>() / (regrets.len() as f64);
            RdmStrategyRow {
                strategy_id,
                description,
                utility_by_future,
                max_regret,
                mean_regret,
            }
        })
        .collect()
}

pub fn build_rdm_regret_table(
    a: &SideAnalyticalInputs,
    b: &SideAnalyticalInputs,
) -> Vec<RdmStrategyRow> {
    let (base_a, base_b) = (mode_effective_power(a), mode_effective_power(b));
    let esc_w = if a.has_active_nuclear_deterrent() || b.has_active_nuclear_deterrent() {
        1.0
    } else {
        0.25
    };
    let (mut raw, mut best) = (Vec::new(), BTreeMap::new());
    for (sid, desc, mult_a, esc_pen) in RDM_STRATEGIES {
        let mut u_map = BTreeMap::new();
        for (fid, fa, fb, f_esc) in RDM_FUTURES {
            let util =
                net_advantage_metric(base_a * mult_a * fa, base_b * fb) - (esc_pen * f_esc * esc_w);
            best.entry(fid.to_string())
                .and_modify(|m: &mut f64| *m = m.max(util))
                .or_insert(util);
            u_map.insert(fid.to_string(), util);
        }
        raw.push((sid.to_string(), desc.to_string(), u_map));
    }
    finalize_regrets(raw, &best)
}

fn mode_draw(
    s: &SideAnalyticalInputs,
    pow_mult: f64,
    rdy_ov: Option<f64>,
    pk_ov: Option<f64>,
) -> crate::campaign_types::OperationalSideDraw {
    let rdy = rdy_ov.unwrap_or(s.readiness.mode);
    let pk = pk_ov.unwrap_or(s.salvo_pk.mode);
    let pow = s.committed_combat_power.mode * pow_mult * rdy * pk * s.interoperability.mode;
    crate::campaign_types::OperationalSideDraw {
        trial: crate::deterrence_and_rdm::TrialSideRealization {
            power: pow,
            breakpoint: s.will_to_fight_breakpoint.mode,
            existential_threshold: s.existential_threat_threshold.mode,
            nuclear_backed: s.has_active_nuclear_deterrent(),
        },
        readiness: rdy,
        salvo_pk: pk,
    }
}

pub(crate) fn build_operational_tornado_and_rdm(
    a: &SideAnalyticalInputs,
    b: &SideAnalyticalInputs,
    cfg: &crate::campaign_types::OperationalCampaignConfig,
) -> (Vec<SensitivityTornadoBar>, Vec<RdmStrategyRow>) {
    let eval_adv = |da, db| -> (f64, f64) {
        let out =
            crate::campaign_trajectory::simulate_operational_campaign_trial(da, db, cfg, None);
        ((out.loss_b - out.loss_a).clamp(-1.0, 1.0), out.max_shadow)
    };
    let (base_m, _) = eval_adv(mode_draw(a, 1.0, None, None), mode_draw(b, 1.0, None, None));
    let (pa, pb) = (a.committed_combat_power, b.committed_combat_power);
    let specs = [
        (
            "Side A Committed Force",
            (pa.low / pa.mode.max(1e-6), None, None, true),
            (pa.high / pa.mode.max(1e-6), None, None, true),
        ),
        (
            "Side A Readiness",
            (1.0, Some(a.readiness.low), None, true),
            (1.0, Some(a.readiness.high), None, true),
        ),
        (
            "Side A Salvo Pk",
            (1.0, None, Some(a.salvo_pk.low), true),
            (1.0, None, Some(a.salvo_pk.high), true),
        ),
        (
            "Side B Committed Force",
            (pb.low / pb.mode.max(1e-6), None, None, false),
            (pb.high / pb.mode.max(1e-6), None, None, false),
        ),
        (
            "Side B Readiness",
            (1.0, Some(b.readiness.low), None, false),
            (1.0, Some(b.readiness.high), None, false),
        ),
    ];
    let mut bars: Vec<SensitivityTornadoBar> = specs
        .into_iter()
        .map(|(name, (ml, rl, kl, is_a), (mh, rh, kh, _))| {
            let run_pt = |m, r, k| {
                if is_a {
                    eval_adv(mode_draw(a, m, r, k), mode_draw(b, 1.0, None, None)).0
                } else {
                    eval_adv(mode_draw(a, 1.0, None, None), mode_draw(b, m, r, k)).0
                }
            };
            let (m_lo, m_hi) = (run_pt(ml, rl, kl), run_pt(mh, rh, kh));
            SensitivityTornadoBar {
                parameter_name: name.to_string(),
                low_metric: m_lo,
                base_metric: base_m,
                high_metric: m_hi,
                swing_magnitude: (m_hi - m_lo).abs(),
            }
        })
        .collect();
    bars.sort_by(|x, y| y.swing_magnitude.total_cmp(&x.swing_magnitude));

    let esc_w = if a.has_active_nuclear_deterrent() || b.has_active_nuclear_deterrent() {
        1.0
    } else {
        0.25
    };
    let (mut raw, mut best) = (Vec::new(), BTreeMap::new());
    for (sid, desc, mult_a, esc_pen) in RDM_STRATEGIES {
        let mut u_map = BTreeMap::new();
        for (fid, fa, fb, f_esc) in RDM_FUTURES {
            let (adv, sh) = eval_adv(
                mode_draw(a, mult_a * fa, None, None),
                mode_draw(b, fb, None, None),
            );
            let util = adv - ((esc_pen + 0.10 * sh) * f_esc * esc_w);
            best.entry(fid.to_string())
                .and_modify(|m: &mut f64| *m = m.max(util))
                .or_insert(util);
            u_map.insert(fid.to_string(), util);
        }
        raw.push((sid.to_string(), desc.to_string(), u_map));
    }
    (bars, finalize_regrets(raw, &best))
}
