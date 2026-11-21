#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 20 (`RS-T03`, `OBS-17-1`, `OBS-17-2`) Coupled Multi-Phase Operational Campaign MC Audit.

use polemos_schemas::DeterrencePostureKind;
use sim_analytics::{
    run_operational_campaign_sweep, BranchForceProfile, CountryForceContribution,
    OperationalCampaignConfig, SideAnalyticalInputs, TriBand,
};

fn side(id: &str, power: f64, posture: DeterrencePostureKind) -> SideAnalyticalInputs {
    SideAnalyticalInputs {
        side_id: id.to_string(),
        committed_combat_power: TriBand {
            low: power * 0.85,
            mode: power,
            high: power * 1.15,
        },
        readiness: TriBand {
            low: 0.65,
            mode: 0.78,
            high: 0.88,
        },
        salvo_pk: TriBand {
            low: 0.56,
            mode: 0.70,
            high: 0.82,
        },
        interoperability: TriBand {
            low: 0.80,
            mode: 0.88,
            high: 0.95,
        },
        will_to_fight_breakpoint: TriBand {
            low: 0.30,
            mode: 0.40,
            high: 0.52,
        },
        existential_threat_threshold: TriBand {
            low: 0.35,
            mode: 0.45,
            high: 0.55,
        },
        deterrence_posture: posture,
        enable_extended_umbrella: true,
    }
}

fn asymmetric_cfg(horizon_hours: f64) -> OperationalCampaignConfig {
    OperationalCampaignConfig {
        horizon_hours,
        is_maritime_theater: true,
        side_a_branches: BranchForceProfile {
            power_by_branch: [600.0, 950.0, 720.0, 340.0],
            hulls_by_branch: [400, 220, 48, 80],
        },
        side_b_branches: BranchForceProfile {
            power_by_branch: [1200.0, 420.0, 310.0, 290.0],
            hulls_by_branch: [900, 140, 32, 70],
        },
        side_a_countries: vec![
            CountryForceContribution {
                iso3: "TWN".to_string(),
                side_index: 0,
                hulls_by_branch: [360, 80, 12, 50],
                power_by_branch: [500.0, 300.0, 120.0, 200.0],
                lsg: 0.99,
            },
            CountryForceContribution {
                iso3: "USA".to_string(),
                side_index: 0,
                hulls_by_branch: [40, 140, 36, 30],
                power_by_branch: [100.0, 650.0, 600.0, 140.0],
                lsg: 0.58,
            },
        ],
        side_b_countries: vec![CountryForceContribution {
            iso3: "CHN".to_string(),
            side_index: 1,
            hulls_by_branch: [900, 140, 32, 70],
            power_by_branch: [1200.0, 420.0, 310.0, 290.0],
            lsg: 0.96,
        }],
    }
}

#[test]
fn operational_campaign_mc_is_deterministic_and_differentiates_branches_countries_and_horizon() {
    let a = side("side_a", 2_610.0, DeterrencePostureKind::ExtendedUmbrella);
    let b = side(
        "side_b",
        2_220.0,
        DeterrencePostureKind::IndependentDeterrent,
    );
    let cfg_7d = asymmetric_cfg(168.0);
    let cfg_12h = asymmetric_cfg(12.0);

    let r1 = run_operational_campaign_sweep(&a, &b, &cfg_7d, 2026_1121, 96).expect("run 1");
    let r2 = run_operational_campaign_sweep(&a, &b, &cfg_7d, 2026_1121, 96).expect("run 2");
    assert_eq!(
        r1, r2,
        "operational campaign MC must be bit-identical for same seed"
    );

    // Static baseline preserved alongside operational distribution
    assert!(!r1.static_baseline_probabilities.is_empty());
    assert_eq!(r1.side_a_branch_loss_quantiles.len(), 4);
    assert_eq!(r1.side_b_branch_loss_quantiles.len(), 4);

    // OBS-17-2: branch loss ratios must NOT collapse to one uniform scalar across all branches
    let gnd_p50 = r1.side_a_branch_loss_quantiles[0].loss_ratio_p10_p50_p90[1];
    let air_p50 = r1.side_a_branch_loss_quantiles[1].loss_ratio_p10_p50_p90[1];
    assert!(
        (gnd_p50 - air_p50).abs() > 0.03,
        "Ground ({gnd_p50:.3}) and Air ({air_p50:.3}) loss ratios must diverge under coupled multi-phase attrition"
    );

    // Per-country loss ratios reflect distinct branch mixes & LSG exposure
    let twn = r1
        .country_loss_quantiles
        .iter()
        .find(|c| c.iso3 == "TWN")
        .expect("TWN");
    let usa = r1
        .country_loss_quantiles
        .iter()
        .find(|c| c.iso3 == "USA")
        .expect("USA");
    assert!(
        (twn.loss_ratio_p10_p50_p90[1] - usa.loss_ratio_p10_p50_p90[1]).abs() > 0.02,
        "TWN ({:.3}) and USA ({:.3}) country loss ratios must diverge",
        twn.loss_ratio_p10_p50_p90[1],
        usa.loss_ratio_p10_p50_p90[1]
    );

    // Timeline trajectory monotonically accumulates attrition and tracks PGM depletion
    assert_eq!(r1.timeline_quantiles.len(), 7);
    let first = &r1.timeline_quantiles[0];
    let last = r1.timeline_quantiles.last().expect("last");
    assert!(last.side_a_loss_p10_p50_p90[1] > first.side_a_loss_p10_p50_p90[1]);
    assert!(last.side_a_pgm_remaining_p50 < first.side_a_pgm_remaining_p50);
    let culm = r1
        .culmination_summary
        .as_ref()
        .expect("culmination summary");
    assert!((culm.horizon_hours - 168.0).abs() < 1e-6);

    // Horizon sensitivity: D+7 accumulates strictly more attrition than H+12h
    let r_short = run_operational_campaign_sweep(&a, &b, &cfg_12h, 2026_1121, 96).expect("12h");
    assert!(
        r1.side_a_loss_ratio_p10_p50_p90[1] > r_short.side_a_loss_ratio_p10_p50_p90[1],
        "D+7 loss ({:.3}) must exceed H+12h loss ({:.3})",
        r1.side_a_loss_ratio_p10_p50_p90[1],
        r_short.side_a_loss_ratio_p10_p50_p90[1]
    );
}
