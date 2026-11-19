//! Phase 18 citation integrity (`OBS-17-4`): the two notices carried by every coalition sweep
//! report must carry the right report numbers and must not attribute this tool's own threshold
//! rule to a third-party publication.

use polemos_schemas::DeterrencePostureKind;
use sim_analytics::{
    run_coalition_analytical_sweep, CoalitionAnalyticalSweepReport, SideAnalyticalInputs, TriBand,
};

fn band(low: f64, mode: f64, high: f64) -> TriBand {
    TriBand { low, mode, high }
}

fn sweep_report() -> CoalitionAnalyticalSweepReport {
    let side_a = SideAnalyticalInputs {
        side_id: "SIDE_A".to_string(),
        committed_combat_power: band(240.0, 300.0, 350.0),
        readiness: band(0.80, 0.90, 0.95),
        salvo_pk: band(0.65, 0.75, 0.85),
        interoperability: band(0.85, 0.92, 0.98),
        will_to_fight_breakpoint: band(0.40, 0.50, 0.60),
        existential_threat_threshold: band(0.40, 0.45, 0.55),
        deterrence_posture: DeterrencePostureKind::IndependentDeterrent,
        enable_extended_umbrella: true,
    };
    let side_b = SideAnalyticalInputs {
        side_id: "SIDE_B".to_string(),
        committed_combat_power: band(90.0, 110.0, 135.0),
        readiness: band(0.70, 0.80, 0.88),
        salvo_pk: band(0.55, 0.68, 0.76),
        interoperability: band(0.80, 0.90, 0.95),
        will_to_fight_breakpoint: band(0.35, 0.45, 0.55),
        existential_threat_threshold: band(0.38, 0.42, 0.48),
        ..side_a.clone()
    };
    run_coalition_analytical_sweep(&side_a, &side_b, 20_261_119, 64).expect("sweep report")
}

/// Lists every required phrase missing from `text` and every forbidden phrase still present.
fn citation_violations(text: &str, required: &[&str], forbidden: &[&str]) -> Vec<String> {
    let mut violations = Vec::new();
    for &phrase in required {
        if !text.contains(phrase) {
            violations.push(format!("missing `{phrase}`"));
        }
    }
    for &phrase in forbidden {
        let hits = text.matches(phrase).count();
        if hits > 0 {
            violations.push(format!("still contains `{phrase}` ({hits}x)"));
        }
    }
    violations
}

// Given a sweep report, When built, Then its exploratory notice keeps the opening label, cites
// CB-399 and MR-638-AF/A/OSD, and no longer cites MR-1750.
#[test]
fn given_a_sweep_report_when_built_then_exploratory_notice_cites_cb_399_and_mr_638_af() {
    let notice = sweep_report().exploratory_notice;
    assert!(
        notice.starts_with("EXPLORATORY MODELING ONLY"),
        "exploratory_notice lost its opening label: {notice}"
    );
    let violations = citation_violations(&notice, &["CB-399", "MR-638-AF/A/OSD"], &["MR-1750"]);
    assert!(
        violations.is_empty(),
        "exploratory_notice citation violations {violations:?} in: {notice}"
    );
}

// Given a sweep report, When built, Then its deterrence note calls the threshold rule an
// assumption of this tool and cites neither RR-3144 nor Mazarr for it.
#[test]
fn given_a_sweep_report_when_built_then_deterrence_note_is_an_assumption_of_this_tool() {
    let note = sweep_report().deterrence_summary.deterrence_mechanism_note;
    let violations =
        citation_violations(&note, &["assumption of this tool"], &["RR-3144", "Mazarr"]);
    assert!(
        violations.is_empty(),
        "deterrence_mechanism_note citation violations {violations:?} in: {note}"
    );
}
