//! Tier L Local Importers for COW Direct Contiguity v3.2, COW MIDs v5.0 & SIPRI Arms TIV (`D-028` / `GW-T14`).
//! Records SHA-256 digests and summary metadata only -- zero raw Tier L row redistribution (`GWS-2`).

use crate::alliance_importers::sql_path_literal;
use crate::snapshot::{
    sha256_hex_bytes, FlashpointDyadHint, FrozenForceSnapshot, LocalDatasetReceipt,
};
use crate::IngestError;
use duckdb::Connection as DuckConn;
use polemos_schemas::{CompetingFieldEstimate, DataSourceTier, SourceConfidence, SourcedValue};
use std::path::Path;

/// Imports user-supplied COW Direct Contiguity v3.2 CSV (`iso3_a`, `iso3_b`, `conttype`, `year`).
pub fn import_cow_contiguity_csv(
    snapshot: &mut FrozenForceSnapshot,
    csv_path: &Path,
) -> Result<LocalDatasetReceipt, IngestError> {
    let raw_bytes =
        std::fs::read(csv_path).map_err(|e| IngestError::SnapshotIntegrityError(e.to_string()))?;
    let sha_hex = sha256_hex_bytes(&raw_bytes);
    let conn = DuckConn::open_in_memory().map_err(|e| IngestError::DuckDbError(e.to_string()))?;
    let lit = sql_path_literal(csv_path);
    let sql = format!(
        "SELECT CAST(iso3_a AS VARCHAR), CAST(iso3_b AS VARCHAR),
                CAST(conttype AS BIGINT), CAST(year AS BIGINT)
         FROM read_csv_auto('{lit}', header=true)
         ORDER BY iso3_a ASC, iso3_b ASC"
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| IngestError::DuckDbError(e.to_string()))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })
        .map_err(|e| IngestError::DuckDbError(e.to_string()))?;

    let mut imported = 0usize;
    for item in rows {
        let (_a, _b, _ctype, _yr) = item.map_err(|e| IngestError::DuckDbError(e.to_string()))?;
        imported += 1;
    }

    let receipt = LocalDatasetReceipt {
        dataset_id: "SRC-COW-CONTIGUITY-V32".to_string(),
        source_version: "3.2".to_string(),
        license_tier: "NON_COMMERCIAL_RESTRICTED".to_string(),
        sha256_hex: sha_hex,
        imported_rows: imported,
        download_instructions:
            "Download contdird.csv from https://correlatesofwar.org/data-sets/direct-contiguity/ into data/local/cow_contiguity.csv"
                .to_string(),
    };
    snapshot
        .local_dataset_digests
        .insert(receipt.dataset_id.clone(), receipt.clone());
    snapshot.recompute_sha256();
    Ok(receipt)
}

/// Imports user-supplied COW Militarized Interstate Disputes v5.0 CSV (`iso3_a`, `iso3_b`, `hostlev`, `year`).
pub fn import_cow_mids_csv(
    snapshot: &mut FrozenForceSnapshot,
    csv_path: &Path,
) -> Result<LocalDatasetReceipt, IngestError> {
    let raw_bytes =
        std::fs::read(csv_path).map_err(|e| IngestError::SnapshotIntegrityError(e.to_string()))?;
    let sha_hex = sha256_hex_bytes(&raw_bytes);
    let conn = DuckConn::open_in_memory().map_err(|e| IngestError::DuckDbError(e.to_string()))?;
    let lit = sql_path_literal(csv_path);
    let sql = format!(
        "SELECT CAST(iso3_a AS VARCHAR), CAST(iso3_b AS VARCHAR),
                CAST(hostlev AS BIGINT), CAST(year AS BIGINT)
         FROM read_csv_auto('{lit}', header=true)
         ORDER BY iso3_a ASC, iso3_b ASC"
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| IngestError::DuckDbError(e.to_string()))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })
        .map_err(|e| IngestError::DuckDbError(e.to_string()))?;

    let mut imported = 0usize;
    for item in rows {
        let (a, b, hostlev, _yr) = item.map_err(|e| IngestError::DuckDbError(e.to_string()))?;
        let ua = a.trim().to_ascii_uppercase();
        let ub = b.trim().to_ascii_uppercase();
        if hostlev >= 4 {
            let dyad_id = format!("MID-{ua}-{ub}");
            if !snapshot
                .flashpoint_dyads
                .iter()
                .any(|d| d.dyad_id == dyad_id)
            {
                snapshot.flashpoint_dyads.push(FlashpointDyadHint {
                    dyad_id,
                    theater_ref: "auto_dyad".to_string(),
                    side_a_hint: vec![ua],
                    side_b_hint: vec![ub],
                    neutral_hint: vec![],
                });
            }
        }
        imported += 1;
    }

    let receipt = LocalDatasetReceipt {
        dataset_id: "SRC-COW-MID-V5".to_string(),
        source_version: "5.0".to_string(),
        license_tier: "NON_COMMERCIAL_RESTRICTED".to_string(),
        sha256_hex: sha_hex,
        imported_rows: imported,
        download_instructions:
            "Download MIDB_5.0.csv from https://correlatesofwar.org/data-sets/MIDs/ into data/local/cow_mids.csv"
                .to_string(),
    };
    snapshot
        .local_dataset_digests
        .insert(receipt.dataset_id.clone(), receipt.clone());
    snapshot.recompute_sha256();
    Ok(receipt)
}

/// Imports user-supplied SIPRI Arms Transfers TIV CSV (`iso3`, `year`, `tiv_millions`).
pub fn import_sipri_arms_tiv_csv(
    snapshot: &mut FrozenForceSnapshot,
    csv_path: &Path,
) -> Result<LocalDatasetReceipt, IngestError> {
    let raw_bytes =
        std::fs::read(csv_path).map_err(|e| IngestError::SnapshotIntegrityError(e.to_string()))?;
    let sha_hex = sha256_hex_bytes(&raw_bytes);
    let conn = DuckConn::open_in_memory().map_err(|e| IngestError::DuckDbError(e.to_string()))?;
    let lit = sql_path_literal(csv_path);
    let sql = format!(
        "SELECT CAST(iso3 AS VARCHAR), CAST(year AS BIGINT), CAST(tiv_millions AS DOUBLE)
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
            ))
        })
        .map_err(|e| IngestError::DuckDbError(e.to_string()))?;

    let mut imported = 0usize;
    for item in rows {
        let (iso_raw, yr, tiv) = item.map_err(|e| IngestError::DuckDbError(e.to_string()))?;
        let iso3 = iso_raw.trim().to_ascii_uppercase();
        if let Some(prof) = snapshot.countries.get_mut(&iso3) {
            let y = yr.clamp(1950, 2100) as u16;
            if tiv >= 0.0 {
                prof.competing_estimates.push(CompetingFieldEstimate {
                    field_key: "sipri_arms_tiv_millions".to_string(),
                    estimate: SourcedValue {
                        value: tiv,
                        low: tiv * 0.90,
                        high: tiv * 1.10,
                        source_id: "SRC-SIPRI-ARMS-TIV".to_string(),
                        locator: format!("SIPRI-TIV#{iso3}-{y}"),
                        retrieved_on: "2026-11-14".to_string(),
                        confidence: SourceConfidence::High,
                        tier: DataSourceTier::LocalImport,
                        as_of_year: Some(y),
                        notes: None,
                    },
                });
            }
            imported += 1;
        }
    }

    let receipt = LocalDatasetReceipt {
        dataset_id: "SRC-SIPRI-ARMS-TIV".to_string(),
        source_version: "2025".to_string(),
        license_tier: "NON_COMMERCIAL_RESTRICTED".to_string(),
        sha256_hex: sha_hex,
        imported_rows: imported,
        download_instructions:
            "Export SIPRI Arms Transfers TIV CSV from https://www.sipri.org/databases/armstransfers into data/local/sipri_arms_tiv.csv"
                .to_string(),
    };
    snapshot
        .local_dataset_digests
        .insert(receipt.dataset_id.clone(), receipt.clone());
    snapshot.recompute_sha256();
    Ok(receipt)
}

/// Canonical 6 Tier L local CSV dataset descriptors (`D-028`).
pub const LOCAL_CSV_SPECS: [(&str, &str, &str); 6] = [
    (
        "SRC-COW-NMC-V7",
        "cow_nmc.csv",
        "https://correlatesofwar.org/data-sets/national-material-capabilities/",
    ),
    (
        "SRC-COW-CONTIGUITY-V32",
        "cow_contiguity.csv",
        "https://correlatesofwar.org/data-sets/direct-contiguity/",
    ),
    (
        "SRC-COW-MID-V5",
        "cow_mids.csv",
        "https://correlatesofwar.org/data-sets/MIDs/",
    ),
    (
        "SRC-SIPRI-MILEX-2025",
        "sipri_milex.csv",
        "https://www.sipri.org/databases/milex",
    ),
    (
        "SRC-SIPRI-ARMS-TIV",
        "sipri_arms_tiv.csv",
        "https://www.sipri.org/databases/armstransfers",
    ),
    (
        "SRC-ATOP-V51",
        "atop_alliances.csv",
        "http://www.atopdata.org/data.html",
    ),
];

/// Dispatches local CSV ingestion by `dataset_id` (`D-028`).
pub fn import_local_csv_by_id(
    snapshot: &mut FrozenForceSnapshot,
    dataset_id: &str,
    csv_path: &Path,
) -> Result<LocalDatasetReceipt, IngestError> {
    match dataset_id {
        "SRC-COW-NMC-V7" => crate::import_cow_nmc_csv(snapshot, csv_path),
        "SRC-COW-CONTIGUITY-V32" => import_cow_contiguity_csv(snapshot, csv_path),
        "SRC-COW-MID-V5" => import_cow_mids_csv(snapshot, csv_path),
        "SRC-SIPRI-MILEX-2025" => crate::import_sipri_milex_csv(snapshot, csv_path),
        "SRC-SIPRI-ARMS-TIV" => import_sipri_arms_tiv_csv(snapshot, csv_path),
        "SRC-ATOP-V51" => crate::import_atop_alliances_csv(snapshot, csv_path),
        other => Err(IngestError::SnapshotIntegrityError(format!(
            "Unsupported local CSV dataset `{other}`"
        ))),
    }
}
