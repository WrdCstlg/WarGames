#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Headless Batch Experiment Matrix CLI (`polemos_sweep`, `RS-T07`).
//! Executes a JSON experiment matrix deterministically and emits CSV, Parquet, LaTeX, Markdown, and `SHA256SUMS.txt`.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sim_analytics::{
    export_sweep_research_parquet, format_sha256_hex, format_sweep_research_csv,
    format_sweep_research_latex, format_sweep_research_markdown, run_operational_campaign_sweep,
    OperationalCampaignConfig, ResearchExportMetadata, SideAnalyticalInputs,
};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExperimentCaseSpec {
    case_id: String,
    scenario_name: String,
    theater_ref: String,
    as_of_year: u16,
    master_seed: u64,
    run_count: u32,
    side_a: SideAnalyticalInputs,
    side_b: SideAnalyticalInputs,
    config: OperationalCampaignConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExperimentMatrixSpec {
    experiment_name: String,
    cases: Vec<ExperimentCaseSpec>,
}

fn sha256_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let mut out = [0u8; 32];
    out.copy_from_slice(&hasher.finalize());
    format_sha256_hex(&out)
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    Ok(sha256_bytes(&bytes))
}

fn parse_args() -> Result<(PathBuf, PathBuf), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut matrix: Option<PathBuf> = None;
    let mut out_dir: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--matrix" if i + 1 < args.len() => {
                matrix = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--out" if i + 1 < args.len() => {
                out_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--help" | "-h" => {
                return Err(
                    "Usage: polemos_sweep --matrix <experiment_matrix.json> --out <output_dir>"
                        .to_string(),
                );
            }
            other => return Err(format!("Unknown argument: {other}")),
        }
    }
    match (matrix, out_dir) {
        (Some(m), Some(o)) => Ok((m, o)),
        _ => Err(
            "Both --matrix <path> and --out <dir> are required. Use --help for usage.".to_string(),
        ),
    }
}

fn run_matrix(matrix_path: &Path, out_dir: &Path) -> Result<usize, String> {
    let raw = std::fs::read_to_string(matrix_path)
        .map_err(|e| format!("read matrix {}: {e}", matrix_path.display()))?;
    if raw.contains("\"LOCAL_IMPORT\"") || raw.contains("NON_COMMERCIAL_RESTRICTED") {
        return Err(
            "Tier L restricted inputs are prohibited in portable sweep matrices".to_string(),
        );
    }
    let spec: ExperimentMatrixSpec =
        serde_json::from_str(&raw).map_err(|e| format!("invalid matrix JSON: {e}"))?;
    if spec.cases.is_empty() {
        return Err("experiment matrix must contain at least one case".to_string());
    }
    std::fs::create_dir_all(out_dir)
        .map_err(|e| format!("create out dir {}: {e}", out_dir.display()))?;

    let mut summary_csv = String::from(
        "case_id,theater_ref,master_seed,run_count,side_a_conv_adv,stalemate,side_b_conv_adv,standoff_prob,side_a_loss_p50,side_b_loss_p50,flot_p50_km\n",
    );
    let mut checksum_files: Vec<(String, PathBuf)> = Vec::new();

    for c in &spec.cases {
        let sw = run_operational_campaign_sweep(
            &c.side_a,
            &c.side_b,
            &c.config,
            c.master_seed,
            c.run_count,
        )
        .map_err(|e| format!("case {} failed: {e}", c.case_id))?;

        let case_input_sha = sha256_bytes(
            serde_json::to_string(c)
                .map_err(|e| format!("serialize case {}: {e}", c.case_id))?
                .as_bytes(),
        );
        let sweep_out_sha = sha256_bytes(
            serde_json::to_string(&sw)
                .map_err(|e| format!("serialize sweep {}: {e}", c.case_id))?
                .as_bytes(),
        );
        let prior_count = c
            .config
            .side_a_countries
            .len()
            .saturating_add(c.config.side_b_countries.len())
            .saturating_add(15);
        let meta = ResearchExportMetadata {
            run_id: c.case_id.clone(),
            scenario_name: c.scenario_name.clone(),
            theater_ref: c.theater_ref.clone(),
            as_of_year: c.as_of_year,
            master_seed: c.master_seed,
            snapshot_sha256_hex: case_input_sha,
            final_state_sha256: sweep_out_sha,
            model_prior_count: prior_count,
        };

        let csv_p = out_dir.join(format!("{}.csv", c.case_id));
        let tex_p = out_dir.join(format!("{}.tex", c.case_id));
        let md_p = out_dir.join(format!("{}.md", c.case_id));
        let pq_p = out_dir.join(format!("{}.parquet", c.case_id));

        std::fs::write(&csv_p, format_sweep_research_csv(&meta, &sw))
            .map_err(|e| format!("write {}: {e}", csv_p.display()))?;
        std::fs::write(&tex_p, format_sweep_research_latex(&meta, &sw))
            .map_err(|e| format!("write {}: {e}", tex_p.display()))?;
        std::fs::write(&md_p, format_sweep_research_markdown(&meta, &sw))
            .map_err(|e| format!("write {}: {e}", md_p.display()))?;
        export_sweep_research_parquet(&meta, &sw, &pq_p)
            .map_err(|e| format!("write parquet {}: {e}", pq_p.display()))?;

        for p in [csv_p, tex_p, md_p, pq_p] {
            let name = p
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            checksum_files.push((name, p));
        }

        let conv = &sw.conventional_outcome_probabilities;
        let _ = writeln!(
            summary_csv,
            "{},{},{},{},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.2}",
            c.case_id,
            c.theater_ref,
            c.master_seed,
            sw.run_count,
            conv.get("SideAConventionalAdvantage")
                .copied()
                .unwrap_or(0.0),
            conv.get("OperationalStalemate").copied().unwrap_or(0.0),
            conv.get("SideBConventionalAdvantage")
                .copied()
                .unwrap_or(0.0),
            sw.deterrence_summary.existential_standoff_probability,
            sw.side_a_loss_ratio_p10_p50_p90[1],
            sw.side_b_loss_ratio_p10_p50_p90[1],
            sw.culmination_summary
                .as_ref()
                .map_or(0.0, |x| x.flot_km_p10_p50_p90[1]),
        );
    }

    let sum_p = out_dir.join("matrix_summary.csv");
    std::fs::write(&sum_p, summary_csv).map_err(|e| format!("write summary: {e}"))?;
    checksum_files.push(("matrix_summary.csv".to_string(), sum_p));
    checksum_files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut sums = String::new();
    for (name, path) in &checksum_files {
        let digest = sha256_file(path)?;
        let _ = writeln!(sums, "{digest}  {name}");
    }
    std::fs::write(out_dir.join("SHA256SUMS.txt"), sums)
        .map_err(|e| format!("write SHA256SUMS.txt: {e}"))?;

    println!(
        "POLEMOS_SWEEP_OK|experiment={}|cases={}|files={}",
        spec.experiment_name,
        spec.cases.len(),
        checksum_files.len()
    );
    Ok(spec.cases.len())
}

fn main() {
    let (matrix_path, out_dir) = match parse_args() {
        Ok(v) => v,
        Err(msg) => {
            eprintln!("{msg}");
            std::process::exit(2);
        }
    };
    if let Err(err) = run_matrix(&matrix_path, &out_dir) {
        eprintln!("POLEMOS_SWEEP_ERR: {err}");
        std::process::exit(1);
    }
}
