//! Tier L Local Open-Source CSV Importers (`COW NMC`, `SIPRI MILEX`, `ATOP`) via DuckDB `read_csv` (`GW-T03`).
//! Records SHA-256 digests and provenance metadata only -- never redistributes or leaks raw Tier L bytes.

use crate::alliance_importers::{cow_abb_to_iso3, sql_path_literal};
use crate::snapshot::{sha256_hex_bytes, FrozenForceSnapshot, LocalDatasetReceipt};
use crate::IngestError;
use duckdb::Connection as DuckConn;
use polemos_schemas::{
    resolve_competing_sourced_values, CompetingFieldEstimate, DataSourceTier, SourceConfidence,
    SourcedValue,
};
use std::path::Path;

fn mk_local_sv(val: f64, source_id: &str, locator: String, year: u16) -> SourcedValue {
    SourcedValue {
        value: val,
        low: val * 0.95,
        high: val * 1.05,
        source_id: source_id.to_string(),
        locator,
        retrieved_on: "2026-11-12".to_string(),
        confidence: SourceConfidence::High,
        tier: DataSourceTier::LocalImport,
        as_of_year: Some(year),
        notes: None,
    }
}

/// Imports user-supplied COW National Material Capabilities CSV (`stateabb`, `ccode`, `year`, `milex`, `milper`, `irst`, `pec`, `tpop`, `upop`, `cinc`).
pub fn import_cow_nmc_csv(
    snapshot: &mut FrozenForceSnapshot,
    csv_path: &Path,
) -> Result<LocalDatasetReceipt, IngestError> {
    let raw_bytes =
        std::fs::read(csv_path).map_err(|e| IngestError::SnapshotIntegrityError(e.to_string()))?;
    let sha_hex = sha256_hex_bytes(&raw_bytes);
    let conn = DuckConn::open_in_memory().map_err(|e| IngestError::DuckDbError(e.to_string()))?;
    let lit = sql_path_literal(csv_path);
    let sql = format!(
        "SELECT CAST(stateabb AS VARCHAR), CAST(ccode AS BIGINT), CAST(year AS BIGINT),
                CAST(milex AS DOUBLE), CAST(milper AS DOUBLE), CAST(irst AS DOUBLE),
                CAST(pec AS DOUBLE), CAST(upop AS DOUBLE), CAST(cinc AS DOUBLE)
         FROM read_csv_auto('{lit}', header=true)
         WHERE CAST(year AS BIGINT) <= {}
         ORDER BY stateabb ASC, year DESC",
        snapshot.as_of_year
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| IngestError::DuckDbError(e.to_string()))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, f64>(3)?,
                r.get::<_, f64>(4)?,
                r.get::<_, f64>(5)?,
                r.get::<_, f64>(6)?,
                r.get::<_, f64>(7)?,
                r.get::<_, f64>(8)?,
            ))
        })
        .map_err(|e| IngestError::DuckDbError(e.to_string()))?;

    let mut seen = std::collections::BTreeSet::new();
    let mut imported = 0usize;
    for item in rows {
        let (abb, ccode, yr, milex_k, milper_k, irst, pec, upop_k, cinc) =
            item.map_err(|e| IngestError::DuckDbError(e.to_string()))?;
        let iso3 = cow_abb_to_iso3(abb.trim());
        if !seen.insert(iso3.clone()) {
            continue;
        }
        let Some(prof) = snapshot.countries.get_mut(&iso3) else {
            continue;
        };
        let y = yr.clamp(1816, 2100) as u16;
        prof.cow_ccode = Some(ccode.max(0) as u16);
        if upop_k >= 0.0 {
            prof.national_resources.urban_population = Some(mk_local_sv(
                upop_k * 1000.0,
                "SRC-COW-NMC-V7",
                format!("NMC_v7#{iso3}-{y}:upop"),
                y,
            ));
        }
        if irst >= 0.0 {
            prof.national_resources.iron_steel_tons = Some(mk_local_sv(
                irst * 1000.0,
                "SRC-COW-NMC-V7",
                format!("NMC_v7#{iso3}-{y}:irst"),
                y,
            ));
        }
        if pec >= 0.0 {
            prof.national_resources.primary_energy_pec = Some(mk_local_sv(
                pec,
                "SRC-COW-NMC-V7",
                format!("NMC_v7#{iso3}-{y}:pec"),
                y,
            ));
        }
        if cinc >= 0.0 {
            let mut cs = mk_local_sv(cinc, "SRC-COW-NMC-V7", format!("NMC_v7#{iso3}-{y}:cinc"), y);
            cs.low = (cinc * 0.98).max(0.0);
            cs.high = (cinc * 1.02).min(1.0);
            prof.military_capability.cinc_score = Some(cs);
        }
        if milper_k >= 0.0 {
            let cand = mk_local_sv(
                milper_k * 1000.0,
                "SRC-COW-NMC-V7",
                format!("NMC_v7#{iso3}-{y}:milper"),
                y,
            );
            prof.competing_estimates.push(CompetingFieldEstimate {
                field_key: "active_personnel".to_string(),
                estimate: prof.military_capability.active_personnel.clone(),
            });
            let resolved = resolve_competing_sourced_values(
                &[prof.military_capability.active_personnel.clone(), cand],
                snapshot.selection_rule,
            )
            .map_err(|e| IngestError::SnapshotIntegrityError(e.to_string()))?;
            prof.military_capability.active_personnel = resolved;
        }
        if milex_k >= 0.0 {
            let _ = milex_k;
        }
        imported += 1;
    }

    let receipt = LocalDatasetReceipt {
        dataset_id: "SRC-COW-NMC-V7".to_string(),
        source_version: "7.0".to_string(),
        license_tier: "NON_COMMERCIAL_RESTRICTED".to_string(),
        sha256_hex: sha_hex,
        imported_rows: imported,
        download_instructions:
            "Download NMC_v7_0.csv from https://correlatesofwar.org/data-sets/national-material-capabilities/ into data/local/cow_nmc.csv"
                .to_string(),
    };
    snapshot
        .local_dataset_digests
        .insert(receipt.dataset_id.clone(), receipt.clone());
    snapshot.recompute_sha256();
    Ok(receipt)
}

/// Imports user-supplied SIPRI MILEX CSV (`iso3`, `year`, `milex_usd_m`, `milex_pct_gdp`).
pub fn import_sipri_milex_csv(
    snapshot: &mut FrozenForceSnapshot,
    csv_path: &Path,
) -> Result<LocalDatasetReceipt, IngestError> {
    let raw_bytes =
        std::fs::read(csv_path).map_err(|e| IngestError::SnapshotIntegrityError(e.to_string()))?;
    let sha_hex = sha256_hex_bytes(&raw_bytes);
    let conn = DuckConn::open_in_memory().map_err(|e| IngestError::DuckDbError(e.to_string()))?;
    let lit = sql_path_literal(csv_path);
    let sql = format!(
        "SELECT CAST(iso3 AS VARCHAR), CAST(year AS BIGINT),
                CAST(milex_usd_m AS DOUBLE), CAST(milex_pct_gdp AS DOUBLE)
         FROM read_csv_auto('{lit}', header=true)
         WHERE CAST(year AS BIGINT) <= {}
         ORDER BY iso3 ASC, year DESC",
        snapshot.as_of_year
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| IngestError::DuckDbError(e.to_string()))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, f64>(2)?,
                r.get::<_, f64>(3)?,
            ))
        })
        .map_err(|e| IngestError::DuckDbError(e.to_string()))?;

    let mut seen = std::collections::BTreeSet::new();
    let mut imported = 0usize;
    for item in rows {
        let (iso3_raw, yr, usd_m, pct) =
            item.map_err(|e| IngestError::DuckDbError(e.to_string()))?;
        let iso3 = iso3_raw.trim().to_ascii_uppercase();
        if !seen.insert(iso3.clone()) {
            continue;
        }
        let Some(prof) = snapshot.countries.get_mut(&iso3) else {
            continue;
        };
        let y = yr.clamp(1949, 2100) as u16;
        let usd_sv = mk_local_sv(
            usd_m * 1_000_000.0,
            "SRC-SIPRI-MILEX-2025",
            format!("SIPRI_MILEX#{iso3}-{y}:usd"),
            y,
        );
        prof.military_capability.military_expenditure_usd = Some(usd_sv);
        let pct_sv = mk_local_sv(
            pct,
            "SRC-SIPRI-MILEX-2025",
            format!("SIPRI_MILEX#{iso3}-{y}:pct_gdp"),
            y,
        );
        let resolved = resolve_competing_sourced_values(
            &[
                prof.military_capability
                    .military_expenditure_pct_gdp
                    .clone(),
                pct_sv,
            ],
            snapshot.selection_rule,
        )
        .map_err(|e| IngestError::SnapshotIntegrityError(e.to_string()))?;
        prof.military_capability.military_expenditure_pct_gdp = resolved;
        imported += 1;
    }

    let receipt = LocalDatasetReceipt {
        dataset_id: "SRC-SIPRI-MILEX-2025".to_string(),
        source_version: "2025".to_string(),
        license_tier: "NON_COMMERCIAL_RESTRICTED".to_string(),
        sha256_hex: sha_hex,
        imported_rows: imported,
        download_instructions:
            "Download SIPRI MILEX from https://www.sipri.org/databases/milex into data/local/sipri_milex.csv"
                .to_string(),
    };
    snapshot
        .local_dataset_digests
        .insert(receipt.dataset_id.clone(), receipt.clone());
    snapshot.recompute_sha256();
    Ok(receipt)
}
