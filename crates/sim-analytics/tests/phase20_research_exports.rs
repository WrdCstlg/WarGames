#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 20 (`RS-T07`) Research Export Formatters & Headless `polemos_sweep` CLI Audit.

use polemos_schemas::DeterrencePostureKind;
use sim_analytics::{
    export_sweep_research_parquet_bytes, format_sweep_research_csv, format_sweep_research_latex,
    format_sweep_research_markdown, run_operational_campaign_sweep, BranchForceProfile,
    CountryForceContribution, OperationalCampaignConfig, ResearchExportMetadata,
    SideAnalyticalInputs, TriBand,
};
use std::process::Command;

fn sample_side(id: &str, p: f64, posture: DeterrencePostureKind) -> SideAnalyticalInputs {
    SideAnalyticalInputs {
        side_id: id.to_string(),
        committed_combat_power: TriBand {
            low: p * 0.85,
            mode: p,
            high: p * 1.15,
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

fn sample_cfg() -> OperationalCampaignConfig {
    OperationalCampaignConfig {
        horizon_hours: 168.0,
        is_maritime_theater: false,
        side_a_branches: BranchForceProfile {
            power_by_branch: [800.0, 600.0, 120.0, 280.0],
            hulls_by_branch: [450, 140, 12, 65],
        },
        side_b_branches: BranchForceProfile {
            power_by_branch: [950.0, 420.0, 90.0, 240.0],
            hulls_by_branch: [620, 110, 10, 55],
        },
        side_a_countries: vec![CountryForceContribution {
            iso3: "POL".to_string(),
            side_index: 0,
            hulls_by_branch: [450, 140, 12, 65],
            power_by_branch: [800.0, 600.0, 120.0, 280.0],
            lsg: 0.98,
        }],
        side_b_countries: vec![CountryForceContribution {
            iso3: "RUS".to_string(),
            side_index: 1,
            hulls_by_branch: [620, 110, 10, 55],
            power_by_branch: [950.0, 420.0, 90.0, 240.0],
            lsg: 0.92,
        }],
    }
}

#[test]
fn formats_csv_latex_markdown_and_parquet_with_model_prior_footnotes_and_zero_em_dashes() {
    let a = sample_side("side_a", 1_800.0, DeterrencePostureKind::ExtendedUmbrella);
    let b = sample_side(
        "side_b",
        1_700.0,
        DeterrencePostureKind::IndependentDeterrent,
    );
    let cfg = sample_cfg();
    let sw = run_operational_campaign_sweep(&a, &b, &cfg, 2026_0701, 48).expect("sweep");
    let meta = ResearchExportMetadata {
        run_id: "p20_export_test".to_string(),
        scenario_name: "Baltic_Corridor_7D".to_string(),
        theater_ref: "suwalki_baltic".to_string(),
        as_of_year: 2025,
        master_seed: 2026_0701,
        snapshot_sha256_hex: "a".repeat(64),
        final_state_sha256: "b".repeat(64),
        model_prior_count: 2,
    };

    let csv = format_sweep_research_csv(&meta, &sw);
    assert!(csv.starts_with("run_id,section,key,p10,p50,p90,unit,note"));
    assert!(csv.contains("side_a_branch,AirForce"));
    assert!(csv.contains("MODEL_PRIOR"));
    assert!(!csv.contains('\u{2014}'));

    let tex = format_sweep_research_latex(&meta, &sw);
    assert!(tex.contains("\\toprule") && tex.contains("\\midrule") && tex.contains("\\bottomrule"));
    assert!(tex.contains("MODEL\\_PRIOR") && tex.contains("RAND CB-399"));
    assert!(!tex.contains('\u{2014}'));

    let md = format_sweep_research_markdown(&meta, &sw);
    assert!(md.contains("# Research Export:") && md.contains("MODEL_PRIOR"));
    assert!(!md.contains('\u{2014}'));

    let pq = export_sweep_research_parquet_bytes(&meta, &sw).expect("parquet bytes");
    assert!(
        pq.len() > 64 && &pq[0..4] == b"PAR1",
        "must produce valid Parquet PAR1 header"
    );
}

#[test]
fn headless_polemos_sweep_cli_executes_experiment_matrix_and_writes_sha256sums() {
    let dir = std::env::temp_dir().join(format!("polemos_sweep_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let matrix_path = dir.join("matrix.json");
    let out_dir = dir.join("out");

    let matrix = serde_json::json!({
        "experiment_name": "p20_headless_smoke",
        "cases": [
            {
                "case_id": "case_baseline",
                "scenario_name": "Baltic Baseline",
                "theater_ref": "suwalki_baltic",
                "as_of_year": 2025,
                "master_seed": 202611,
                "run_count": 24,
                "side_a": sample_side("side_a", 1_600.0, DeterrencePostureKind::ExtendedUmbrella),
                "side_b": sample_side("side_b", 1_700.0, DeterrencePostureKind::IndependentDeterrent),
                "config": sample_cfg()
            },
            {
                "case_id": "case_reinforced",
                "scenario_name": "Baltic Reinforced",
                "theater_ref": "suwalki_baltic",
                "as_of_year": 2025,
                "master_seed": 202611,
                "run_count": 24,
                "side_a": sample_side("side_a", 2_400.0, DeterrencePostureKind::ExtendedUmbrella),
                "side_b": sample_side("side_b", 1_700.0, DeterrencePostureKind::IndependentDeterrent),
                "config": sample_cfg()
            }
        ]
    });
    std::fs::write(&matrix_path, serde_json::to_string_pretty(&matrix).unwrap()).expect("write");

    let bin = env!("CARGO_BIN_EXE_polemos_sweep");
    let output = Command::new(bin)
        .args([
            "--matrix",
            matrix_path.to_str().unwrap(),
            "--out",
            out_dir.to_str().unwrap(),
        ])
        .output()
        .expect("run polemos_sweep");
    assert!(
        output.status.success(),
        "polemos_sweep failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("POLEMOS_SWEEP_OK|experiment=p20_headless_smoke|cases=2"));

    let sums = std::fs::read_to_string(out_dir.join("SHA256SUMS.txt")).expect("read SHA256SUMS");
    assert!(sums.contains("case_baseline.csv") && sums.contains("case_baseline.parquet"));
    assert!(sums.contains("case_reinforced.tex") && sums.contains("matrix_summary.csv"));
    let _ = std::fs::remove_dir_all(&dir);
}
