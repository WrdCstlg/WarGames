#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 21 (`RM-T03`, `D-045`) Operational Campaign Model Consistency Audit (`OBS-20-10`, `OBS-20-11`).
//! Verifies strict horizon responsiveness (`H+2h < H+12h < D+3 < D+7 < D+14 < D+30`),
//! force-ratio-dependent PGM culmination, and platform hull consistency across side, branch, and country tables.

use polemos_schemas::DeterrencePostureKind;
use sim_analytics::{
    run_operational_campaign_sweep, BranchForceProfile, CountryForceContribution,
    OperationalCampaignConfig, SideAnalyticalInputs, TriBand,
};

fn mk_side(id: &str, power: f64, pk: f64, posture: DeterrencePostureKind) -> SideAnalyticalInputs {
    SideAnalyticalInputs {
        side_id: id.to_string(),
        committed_combat_power: TriBand {
            low: power * 0.90,
            mode: power,
            high: power * 1.10,
        },
        readiness: TriBand {
            low: 0.78,
            mode: 0.86,
            high: 0.94,
        },
        salvo_pk: TriBand {
            low: (pk - 0.08).max(0.1),
            mode: pk,
            high: (pk + 0.08).min(0.95),
        },
        interoperability: TriBand {
            low: 0.82,
            mode: 0.90,
            high: 0.96,
        },
        will_to_fight_breakpoint: TriBand {
            low: 0.30,
            mode: 0.38,
            high: 0.48,
        },
        existential_threat_threshold: TriBand {
            low: 0.42,
            mode: 0.50,
            high: 0.58,
        },
        deterrence_posture: posture,
        enable_extended_umbrella: true,
    }
}

fn mk_cfg(horizon_hours: f64) -> OperationalCampaignConfig {
    OperationalCampaignConfig {
        horizon_hours,
        is_maritime_theater: false,
        side_a_branches: BranchForceProfile {
            power_by_branch: [900.0, 1_100.0, 150.0, 450.0],
            hulls_by_branch: [500, 180, 15, 80],
        },
        side_b_branches: BranchForceProfile {
            power_by_branch: [1_150.0, 400.0, 80.0, 220.0],
            hulls_by_branch: [700, 90, 8, 52],
        },
        side_a_countries: vec![
            CountryForceContribution {
                iso3: "USA".to_string(),
                side_index: 0,
                hulls_by_branch: [150, 130, 10, 50],
                power_by_branch: [300.0, 850.0, 110.0, 300.0],
                lsg: 0.86,
            },
            CountryForceContribution {
                iso3: "POL".to_string(),
                side_index: 0,
                hulls_by_branch: [350, 50, 5, 30],
                power_by_branch: [600.0, 250.0, 40.0, 150.0],
                lsg: 0.99,
            },
        ],
        side_b_countries: vec![CountryForceContribution {
            iso3: "RUS".to_string(),
            side_index: 1,
            hulls_by_branch: [700, 90, 8, 52],
            power_by_branch: [1_150.0, 400.0, 80.0, 220.0],
            lsg: 0.94,
        }],
    }
}

#[test]
fn obs20_10_attrition_increases_monotonically_from_h2_through_d30_without_flat_clamps() {
    let a = mk_side(
        "side_a",
        2_600.0,
        0.72,
        DeterrencePostureKind::ExtendedUmbrella,
    );
    let b = mk_side(
        "side_b",
        1_850.0,
        0.62,
        DeterrencePostureKind::IndependentDeterrent,
    );
    let horizons = [2.0, 12.0, 72.0, 168.0, 336.0, 720.0];
    let mut prev_a = 0.0_f64;
    let mut prev_b = 0.0_f64;

    for h in horizons {
        let rep = run_operational_campaign_sweep(&a, &b, &mk_cfg(h), 2026_1122, 64).expect("sweep");
        let med_a = rep.side_a_loss_ratio_p10_p50_p90[1];
        let med_b = rep.side_b_loss_ratio_p10_p50_p90[1];
        assert!(
            med_a > prev_a + 0.002 && med_b > prev_b + 0.002,
            "OBS-20-10: horizon {h}h median losses ({med_a:.4}, {med_b:.4}) must strictly exceed prior ({prev_a:.4}, {prev_b:.4})"
        );
        prev_a = med_a;
        prev_b = med_b;
    }
}

#[test]
fn obs20_11_pgm_culmination_depends_on_force_balance_and_platform_loss_totals_reconcile() {
    // Overwhelming 4:1 Side A vs weak Side B at D+7 (168h): Side A must NOT culminate near 100%
    let a_dom = mk_side(
        "side_a",
        4_800.0,
        0.78,
        DeterrencePostureKind::ConventionalOnly,
    );
    let b_weak = mk_side(
        "side_b",
        1_100.0,
        0.52,
        DeterrencePostureKind::ConventionalOnly,
    );
    let rep_asym =
        run_operational_campaign_sweep(&a_dom, &b_weak, &mk_cfg(168.0), 9090, 64).expect("asym");
    let culm = rep_asym.culmination_summary.expect("culmination");
    assert!(
        culm.side_a_culmination_probability < 0.35,
        "OBS-20-11: dominant Side A must not auto-culminate at D+7, got {}",
        culm.side_a_culmination_probability
    );
    assert!(
        culm.side_b_culmination_probability > culm.side_a_culmination_probability + 0.25,
        "OBS-20-11: overmatched Side B must culminate far more often than dominant Side A"
    );

    // Deterministic single-point band (`low == mode == high`) to verify exact single-trial platform reconciliation!
    let fixed = |id: &str, p: f64| SideAnalyticalInputs {
        side_id: id.to_string(),
        committed_combat_power: TriBand {
            low: p,
            mode: p,
            high: p,
        },
        readiness: TriBand {
            low: 0.85,
            mode: 0.85,
            high: 0.85,
        },
        salvo_pk: TriBand {
            low: 0.68,
            mode: 0.68,
            high: 0.68,
        },
        interoperability: TriBand {
            low: 0.90,
            mode: 0.90,
            high: 0.90,
        },
        will_to_fight_breakpoint: TriBand {
            low: 0.40,
            mode: 0.40,
            high: 0.40,
        },
        existential_threat_threshold: TriBand {
            low: 0.50,
            mode: 0.50,
            high: 0.50,
        },
        deterrence_posture: DeterrencePostureKind::ConventionalOnly,
        enable_extended_umbrella: false,
    };
    let cfg = mk_cfg(168.0);
    let rep =
        run_operational_campaign_sweep(&fixed("a", 2_600.0), &fixed("b", 1_850.0), &cfg, 77, 16)
            .expect("fixed sweep");
    let total_hulls_a: f64 = f64::from(cfg.side_a_branches.total_hulls());
    let side_lost_a = (total_hulls_a * rep.side_a_loss_ratio_p10_p50_p90[1]).round() as i64;
    let branch_sum_a: i64 = rep
        .side_a_branch_loss_quantiles
        .iter()
        .map(|b| i64::from(b.lost_hulls_p10_p50_p90[1]))
        .sum();
    let country_sum_a: i64 = rep
        .country_loss_quantiles
        .iter()
        .filter(|c| c.side_index == 0)
        .map(|c| i64::from(c.lost_hulls_p10_p50_p90[1]))
        .sum();
    assert!(
        (side_lost_a - branch_sum_a).abs() <= 3 && (side_lost_a - country_sum_a).abs() <= 3,
        "OBS-20-11: platform loss mismatch: side={side_lost_a}, branch_sum={branch_sum_a}, country_sum={country_sum_a}"
    );
}
