//! Publication-Grade Research Export Formatters (`RS-T07`): CSV, DuckDB Parquet, `booktabs` LaTeX, and Markdown.
//! Attaches automatic provenance & `MODEL_PRIOR` footnotes; zero Tier L raw row bytes; zero em dashes.

use crate::deterrence_and_rdm::CoalitionAnalyticalSweepReport;
pub use crate::export_olap::{export_sweep_research_parquet, export_sweep_research_parquet_bytes};
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResearchExportMetadata {
    pub run_id: String,
    pub scenario_name: String,
    pub theater_ref: String,
    pub as_of_year: u16,
    pub master_seed: u64,
    pub snapshot_sha256_hex: String,
    pub final_state_sha256: String,
    pub model_prior_count: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct ExportRow {
    pub section: &'static str,
    pub key: String,
    pub p10: f64,
    pub p50: f64,
    pub p90: f64,
    pub unit: &'static str,
    pub note: String,
}

fn push_row(
    rows: &mut Vec<ExportRow>,
    section: &'static str,
    key: String,
    q: [f64; 3],
    unit: &'static str,
    note: String,
) {
    rows.push(ExportRow {
        section,
        key,
        p10: q[0],
        p50: q[1],
        p90: q[2],
        unit,
        note,
    });
}

pub(crate) fn collect_export_rows(
    meta: &ResearchExportMetadata,
    sw: &CoalitionAnalyticalSweepReport,
) -> Vec<ExportRow> {
    let mut rows = Vec::new();
    for (k, &v) in &sw.conventional_outcome_probabilities {
        push_row(
            &mut rows,
            "conventional_regime",
            k.clone(),
            [v, v, v],
            "probability",
            format!("run_count={}", sw.run_count),
        );
    }
    for (k, &v) in &sw.regime_probabilities {
        push_row(
            &mut rows,
            "war_termination_regime",
            k.clone(),
            [v, v, v],
            "probability",
            "includes D-019 MODEL_PRIOR nuclear threshold".to_string(),
        );
    }
    if sw.side_a_loss_ratio_p10_p50_p90 != [0.0, 0.0, 0.0] || sw.side_a_combat_power_mode > 0.0 {
        push_row(
            &mut rows,
            "side_loss",
            "side_a_loss_ratio".to_string(),
            sw.side_a_loss_ratio_p10_p50_p90,
            "ratio",
            "overall Side A hull loss ratio".to_string(),
        );
    }
    if sw.side_b_loss_ratio_p10_p50_p90 != [0.0, 0.0, 0.0] || sw.side_b_combat_power_mode > 0.0 {
        push_row(
            &mut rows,
            "side_loss",
            "side_b_loss_ratio".to_string(),
            sw.side_b_loss_ratio_p10_p50_p90,
            "ratio",
            "overall Side B hull loss ratio".to_string(),
        );
    }
    for (prefix, list) in [
        ("side_a_branch", &sw.side_a_branch_loss_quantiles),
        ("side_b_branch", &sw.side_b_branch_loss_quantiles),
    ] {
        for b in list {
            push_row(
                &mut rows,
                prefix,
                b.branch.clone(),
                b.loss_ratio_p10_p50_p90,
                "ratio",
                format!(
                    "committed={} lost_p50={}",
                    b.initial_hulls, b.lost_hulls_p10_p50_p90[1]
                ),
            );
        }
    }
    for c in &sw.country_loss_quantiles {
        push_row(
            &mut rows,
            "country_loss",
            format!("S{}_{}", c.side_index + 1, c.iso3),
            c.loss_ratio_p10_p50_p90,
            "ratio",
            format!(
                "committed={} lost_p50={}",
                c.initial_hulls, c.lost_hulls_p10_p50_p90[1]
            ),
        );
    }
    let snap = &meta.snapshot_sha256_hex[..meta.snapshot_sha256_hex.len().min(12)];
    let state = &meta.final_state_sha256[..meta.final_state_sha256.len().min(12)];
    push_row(
        &mut rows,
        "provenance",
        "snapshot_sha256".to_string(),
        [
            f64::from(meta.as_of_year),
            f64::from(sw.run_count),
            meta.model_prior_count as f64,
        ],
        "metadata",
        format!(
            "seed={} snap={snap} state={state} model_priors={}",
            meta.master_seed, meta.model_prior_count
        ),
    );
    rows
}

fn csv_esc(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn tex_esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '_' => out.push_str("\\_"),
            '%' => out.push_str("\\%"),
            '&' => out.push_str("\\&"),
            '#' => out.push_str("\\#"),
            '$' => out.push_str("\\$"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '^' => out.push_str("\\textasciicircum{}"),
            '~' => out.push_str("\\textasciitilde{}"),
            other => out.push(other),
        }
    }
    out
}

/// Formats deterministic machine-readable CSV with provenance and `MODEL_PRIOR` disclosure.
pub fn format_sweep_research_csv(
    meta: &ResearchExportMetadata,
    sw: &CoalitionAnalyticalSweepReport,
) -> String {
    let mut out = String::with_capacity(2048);
    let _ = writeln!(out, "run_id,section,key,p10,p50,p90,unit,note");
    for r in collect_export_rows(meta, sw) {
        let _ = writeln!(
            out,
            "{},{},{},{:.6},{:.6},{:.6},{},{}",
            csv_esc(&meta.run_id),
            r.section,
            csv_esc(&r.key),
            r.p10,
            r.p50,
            r.p90,
            r.unit,
            csv_esc(&r.note)
        );
    }
    out
}

/// Formats publication-ready `booktabs` LaTeX table with provenance & `MODEL_PRIOR` footnote.
pub fn format_sweep_research_latex(
    meta: &ResearchExportMetadata,
    sw: &CoalitionAnalyticalSweepReport,
) -> String {
    let mut out = String::with_capacity(2048);
    let _ = writeln!(
        out,
        "% Project Polemos Exploratory Analysis Export (zero Tier L raw data)"
    );
    let _ = writeln!(out, "\\begin{{table}}[htbp]");
    let _ = writeln!(out, "\\centering");
    let _ = writeln!(
        out,
        "\\caption{{Operational Campaign Monte Carlo Results: {} ({} runs, {} data)}}",
        tex_esc(&meta.scenario_name),
        sw.run_count,
        meta.as_of_year
    );
    let _ = writeln!(out, "\\begin{{tabular}}{{llrrr}}");
    let _ = writeln!(out, "\\toprule");
    let _ = writeln!(out, "Section & Metric & P10 & P50 & P90 \\\\");
    let _ = writeln!(out, "\\midrule");
    for r in collect_export_rows(meta, sw)
        .into_iter()
        .filter(|r| r.section != "provenance")
    {
        let _ = writeln!(
            out,
            "{} & {} & {:.3} & {:.3} & {:.3} \\\\",
            tex_esc(r.section),
            tex_esc(&r.key),
            r.p10,
            r.p50,
            r.p90
        );
    }
    let _ = writeln!(out, "\\bottomrule");
    let _ = writeln!(out, "\\end{{tabular}}");
    let _ = writeln!(
        out,
        "\\par\\smallskip\\footnotesize{{Exploratory modeling only (Dewar, RAND CB-399). Seed: {}. Snapshot SHA-256: {}. Contains {} explicit MODEL\\_PRIOR assumptions (rank 0 under TierPrecedenceMostRecent).}}",
        meta.master_seed,
        tex_esc(&meta.snapshot_sha256_hex[..meta.snapshot_sha256_hex.len().min(16)]),
        meta.model_prior_count
    );
    let _ = writeln!(out, "\\end{{table}}");
    out
}

/// Formats structured publication Markdown table with provenance & `MODEL_PRIOR` footer.
pub fn format_sweep_research_markdown(
    meta: &ResearchExportMetadata,
    sw: &CoalitionAnalyticalSweepReport,
) -> String {
    let mut out = String::with_capacity(2048);
    let _ = writeln!(out, "# Research Export: {}", meta.scenario_name);
    let _ = writeln!(
        out,
        "- Run ID: `{}` | Theater: `{}` | Year: `{}` | Seed: `{}` | Runs: `{}`",
        meta.run_id, meta.theater_ref, meta.as_of_year, meta.master_seed, sw.run_count
    );
    let _ = writeln!(
        out,
        "- Snapshot SHA-256: `{}` | Final State SHA-256: `{}`",
        meta.snapshot_sha256_hex, meta.final_state_sha256
    );
    let _ = writeln!(out, "\n| Section | Metric | P10 | P50 | P90 | Note |");
    let _ = writeln!(out, "| :--- | :--- | ---: | ---: | ---: | :--- |");
    for r in collect_export_rows(meta, sw) {
        let _ = writeln!(
            out,
            "| {} | {} | {:.4} | {:.4} | {:.4} | {} |",
            r.section, r.key, r.p10, r.p50, r.p90, r.note
        );
    }
    let _ = writeln!(
        out,
        "\n> Exploratory modeling only (Dewar, RAND CB-399). Includes {} explicit `MODEL_PRIOR` tool assumptions (precedence rank 0). Zero Tier L raw rows redistributed.",
        meta.model_prior_count
    );
    out
}
