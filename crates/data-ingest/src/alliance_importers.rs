//! Tier L ATOP Alliance CSV Importer & COW State-Code Crosswalk (`GW-T03`).

use crate::snapshot::{
    sha256_hex_bytes, AllianceHintRecord, FrozenForceSnapshot, LocalDatasetReceipt,
};
use crate::IngestError;
use duckdb::Connection as DuckConn;
use std::path::Path;

pub(crate) fn sql_path_literal(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .replace('\'', "''")
}

/// Imports user-supplied ATOP alliance obligations CSV (`iso3_a`, `iso3_b`, `defense`, `neutrality`, `year`).
pub fn import_atop_alliances_csv(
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
                CAST(defense AS BIGINT), CAST(neutrality AS BIGINT), CAST(year AS BIGINT)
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
                r.get::<_, i64>(4)?,
            ))
        })
        .map_err(|e| IngestError::DuckDbError(e.to_string()))?;

    let mut imported = 0usize;
    for item in rows {
        let (a, b, def, neut, yr) = item.map_err(|e| IngestError::DuckDbError(e.to_string()))?;
        snapshot.alliance_hints.push(AllianceHintRecord {
            iso3_a: a.trim().to_ascii_uppercase(),
            iso3_b: b.trim().to_ascii_uppercase(),
            defense_pact: def > 0,
            neutrality_pact: neut > 0,
            source_id: "SRC-ATOP-V51".to_string(),
            as_of_year: yr.clamp(1815, 2100) as u16,
        });
        imported += 1;
    }

    let receipt = LocalDatasetReceipt {
        dataset_id: "SRC-ATOP-V51".to_string(),
        source_version: "5.1".to_string(),
        license_tier: "NON_COMMERCIAL_RESTRICTED".to_string(),
        sha256_hex: sha_hex,
        imported_rows: imported,
        download_instructions:
            "Download atop5_1ddyr.csv from http://www.atopdata.org/data.html into data/local/atop_alliances.csv"
                .to_string(),
    };
    snapshot
        .local_dataset_digests
        .insert(receipt.dataset_id.clone(), receipt.clone());
    snapshot.recompute_sha256();
    Ok(receipt)
}

pub(crate) fn cow_abb_to_iso3(abb: &str) -> String {
    match abb.to_ascii_uppercase().as_str() {
        "UKG" => "GBR".to_string(),
        "FRN" => "FRA".to_string(),
        "GMY" | "GFR" => "DEU".to_string(),
        "ROK" => "KOR".to_string(),
        "TAW" => "TWN".to_string(),
        "AUL" => "AUS".to_string(),
        "NTH" => "NLD".to_string(),
        "SPN" => "ESP".to_string(),
        "SWD" => "SWE".to_string(),
        "RUM" => "ROU".to_string(),
        "UAE" => "ARE".to_string(),
        "SAF" => "ZAF".to_string(),
        "NIG" => "NGA".to_string(),
        "DRV" => "VNM".to_string(),
        "INS" => "IDN".to_string(),
        other => other.to_string(),
    }
}
