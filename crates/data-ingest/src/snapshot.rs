//! Canonical SHA-256 Frozen Open-Source Force Snapshot (`GW-T03` / `D-002` / `D-017`).

use crate::{IngestError, DUCKDB_0002_SQL, DUCKDB_INIT_SQL, SQLITE_0002_SQL, SQLITE_INIT_SQL};
use duckdb::Connection as DuckConn;
use polemos_schemas::{
    validate_country_profile_json, validate_data_manifest_json, validate_force_inventory_json,
    verify_manifest_entry_gates, CountryProfile, DataManifest, ForceInventory, SelectionRuleKind,
};
use rusqlite::Connection as SqliteConn;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sim_invariants::is_prohibited_wmd_identifier;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const EMBEDDED_MANIFEST_JSON: &str = include_str!("../../../data/bundled/manifest.json");
pub const EMBEDDED_COUNTRIES_JSON: &str =
    include_str!("../../../data/bundled/countries_tier_b.json");
pub const EMBEDDED_INVENTORIES_JSON: &str =
    include_str!("../../../data/bundled/force_inventories_seed.json");
/// Hand-authored scenario dyad hints (`D-049`); not an extract of any conflict dataset.
pub const EMBEDDED_DYADS_JSON: &str = include_str!("../../../data/bundled/flashpoint_dyads.json");

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalDatasetReceipt {
    pub dataset_id: String,
    pub source_version: String,
    pub license_tier: String,
    pub sha256_hex: String,
    pub imported_rows: usize,
    pub download_instructions: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllianceHintRecord {
    pub iso3_a: String,
    pub iso3_b: String,
    pub defense_pact: bool,
    pub neutrality_pact: bool,
    pub source_id: String,
    pub as_of_year: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlashpointDyadHint {
    pub dyad_id: String,
    pub theater_ref: String,
    pub side_a_hint: Vec<String>,
    pub side_b_hint: Vec<String>,
    pub neutral_hint: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct DyadHintsFile {
    flashpoint_dyads: Vec<FlashpointDyadHint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrozenForceSnapshot {
    pub snapshot_version: String,
    pub as_of_year: u16,
    pub selection_rule: SelectionRuleKind,
    pub manifest: DataManifest,
    pub countries: BTreeMap<String, CountryProfile>,
    pub inventories: BTreeMap<String, ForceInventory>,
    pub local_dataset_digests: BTreeMap<String, LocalDatasetReceipt>,
    pub alliance_hints: Vec<AllianceHintRecord>,
    pub flashpoint_dyads: Vec<FlashpointDyadHint>,
    pub available_years: Vec<u16>,
    pub snapshot_sha256_hex: String,
}

pub fn sha256_hex_bytes(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

impl FrozenForceSnapshot {
    /// Loads and verifies the embedded Tier B bundled open-source dataset for `as_of_year`.
    pub fn from_embedded_bundled(as_of_year: u16) -> Result<Self, IngestError> {
        Self::from_raw_bundled_blobs(
            EMBEDDED_MANIFEST_JSON,
            EMBEDDED_COUNTRIES_JSON.as_bytes(),
            EMBEDDED_INVENTORIES_JSON.as_bytes(),
            EMBEDDED_DYADS_JSON.as_bytes(),
            as_of_year,
        )
    }

    /// Loads Tier B files from a directory on disk (`data/bundled/`), verifying exact file SHA-256 parity.
    pub fn load_from_bundled_dir(bundled_dir: &Path, as_of_year: u16) -> Result<Self, IngestError> {
        let m_str = std::fs::read_to_string(bundled_dir.join("manifest.json"))
            .map_err(|e| IngestError::SnapshotIntegrityError(e.to_string()))?;
        let c_bytes = std::fs::read(bundled_dir.join("countries_tier_b.json"))
            .map_err(|e| IngestError::SnapshotIntegrityError(e.to_string()))?;
        let i_bytes = std::fs::read(bundled_dir.join("force_inventories_seed.json"))
            .map_err(|e| IngestError::SnapshotIntegrityError(e.to_string()))?;
        let d_bytes = std::fs::read(bundled_dir.join("flashpoint_dyads.json"))
            .map_err(|e| IngestError::SnapshotIntegrityError(e.to_string()))?;
        Self::from_raw_bundled_blobs(&m_str, &c_bytes, &i_bytes, &d_bytes, as_of_year)
    }

    pub fn from_raw_bundled_blobs(
        manifest_json: &str,
        countries_bytes: &[u8],
        inventories_bytes: &[u8],
        dyad_bytes: &[u8],
        as_of_year: u16,
    ) -> Result<Self, IngestError> {
        let manifest = validate_data_manifest_json(manifest_json)
            .map_err(|e| IngestError::RedistributionViolation(e.to_string()))?;
        let sha_c = sha256_hex_bytes(countries_bytes);
        let sha_i = sha256_hex_bytes(inventories_bytes);
        let sha_d = sha256_hex_bytes(dyad_bytes);

        let sq =
            SqliteConn::open_in_memory().map_err(|e| IngestError::SqliteError(e.to_string()))?;
        sq.execute_batch(SQLITE_INIT_SQL)
            .and_then(|()| sq.execute_batch(SQLITE_0002_SQL))
            .map_err(|e| IngestError::SqliteError(e.to_string()))?;
        let duck =
            DuckConn::open_in_memory().map_err(|e| IngestError::DuckDbError(e.to_string()))?;
        duck.execute_batch(DUCKDB_INIT_SQL)
            .and_then(|()| duck.execute_batch(DUCKDB_0002_SQL))
            .map_err(|e| IngestError::DuckDbError(e.to_string()))?;

        for ds in &manifest.datasets {
            verify_manifest_entry_gates(ds)
                .map_err(|e| IngestError::RedistributionViolation(e.to_string()))?;
            sq.execute(
                "INSERT INTO dataset_provenance (provenance_id, source_name, source_version, source_uri, license_tier, commercial_build_allowed, redistribution_allowed, storage_scope, attribution_notice) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                rusqlite::params![ds.dataset_id, ds.source_name, ds.source_version, ds.source_uri, ds.license_tier, i32::from(ds.commercial_build_allowed), i32::from(ds.redistribution_allowed), ds.storage_scope, ds.attribution_notice],
            )
            .map_err(|e| IngestError::RedistributionViolation(e.to_string()))?;
            duck.execute(
                "INSERT INTO dataset_provenance (provenance_id, source_name, source_version, source_uri, license_tier, commercial_build_allowed, redistribution_allowed, storage_scope, sha256_hex, attribution_notice) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                duckdb::params![ds.dataset_id, ds.source_name, ds.source_version, ds.source_uri, ds.license_tier, ds.commercial_build_allowed, ds.redistribution_allowed, ds.storage_scope, ds.sha256_hex, ds.attribution_notice],
            )
            .map_err(|e| IngestError::RedistributionViolation(e.to_string()))?;
            if ds.storage_scope == "BUNDLED" {
                let expected = match ds.dataset_id.as_str() {
                    "SRC-CIA-WFB-2026"
                    | "SRC-WDI-MACRO"
                    | "SRC-NE-110M"
                    | "SRC-NATO-COMMUNIQUE-2025"
                    | "SRC-FAS-DETERRENCE-CTX"
                    | "SRC-POLEMOS-MODEL-PRIOR" => &sha_c,
                    "SRC-USGOV-CRS-DOD"
                    | "SRC-DIA-MILPOWER"
                    | "SRC-MOD-WHITEPAPERS-2025"
                    | "SRC-UNROCA-UNODA" => &sha_i,
                    "SRC-POLEMOS-SCENARIO-HINTS" => &sha_d,
                    other => {
                        return Err(IngestError::SnapshotIntegrityError(format!(
                            "unregistered BUNDLED dataset `{other}`"
                        )));
                    }
                };
                if &ds.sha256_hex != expected {
                    return Err(IngestError::SnapshotIntegrityError(format!(
                        "SHA-256 mismatch on bundled dataset `{}`: manifest={}, actual={expected}",
                        ds.dataset_id, ds.sha256_hex
                    )));
                }
            }
        }

        let raw_profiles: Vec<serde_json::Value> = serde_json::from_slice(countries_bytes)
            .map_err(|e| IngestError::SnapshotIntegrityError(e.to_string()))?;
        let mut available_years_set = BTreeSet::new();
        let mut countries = BTreeMap::new();
        for item in raw_profiles {
            let s = serde_json::to_string(&item)
                .map_err(|e| IngestError::SnapshotIntegrityError(e.to_string()))?;
            let prof = validate_country_profile_json(&s)
                .map_err(|e| IngestError::SnapshotIntegrityError(e.to_string()))?;
            available_years_set.insert(prof.as_of_year);
            if prof.as_of_year == as_of_year {
                countries.insert(prof.iso3.clone(), prof);
            }
        }
        if countries.is_empty() {
            return Err(IngestError::SnapshotIntegrityError(format!(
                "no CountryProfile snapshots found for as_of_year={as_of_year}"
            )));
        }

        let raw_invs: Vec<serde_json::Value> = serde_json::from_slice(inventories_bytes)
            .map_err(|e| IngestError::SnapshotIntegrityError(e.to_string()))?;
        let mut inventories = BTreeMap::new();
        for item in raw_invs {
            let s = serde_json::to_string(&item)
                .map_err(|e| IngestError::SnapshotIntegrityError(e.to_string()))?;
            let mut inv = validate_force_inventory_json(&s)
                .map_err(|e| IngestError::SnapshotIntegrityError(e.to_string()))?;
            for entry in &inv.entries {
                if is_prohibited_wmd_identifier(&entry.platform_label)
                    || is_prohibited_wmd_identifier(entry.equipment_class.class_code())
                {
                    return Err(IngestError::SnapshotIntegrityError(format!(
                        "prohibited WMD label `{}` in bundled inventory",
                        entry.platform_label
                    )));
                }
            }
            if inv.as_of_year == as_of_year {
                inv.entries.sort_by_key(|e| e.equipment_class);
                inventories.insert(inv.iso3.clone(), inv);
            }
        }

        let dyads: DyadHintsFile = serde_json::from_slice(dyad_bytes)
            .map_err(|e| IngestError::SnapshotIntegrityError(e.to_string()))?;

        let mut snap = Self {
            snapshot_version: "1.0.0".to_string(),
            as_of_year,
            selection_rule: manifest.selection_rule,
            manifest,
            countries,
            inventories,
            local_dataset_digests: BTreeMap::new(),
            alliance_hints: Vec::new(),
            flashpoint_dyads: dyads.flashpoint_dyads,
            available_years: available_years_set.into_iter().collect(),
            snapshot_sha256_hex: String::new(),
        };
        snap.recompute_sha256();
        Ok(snap)
    }

    pub fn recompute_sha256(&mut self) {
        self.alliance_hints.sort_by(|a, b| {
            (&a.iso3_a, &a.iso3_b, a.as_of_year).cmp(&(&b.iso3_a, &b.iso3_b, b.as_of_year))
        });
        let canonical = serde_json::json!({
            "as_of_year": self.as_of_year,
            "selection_rule": self.selection_rule,
            "countries": self.countries,
            "inventories": self.inventories,
            "local_dataset_digests": self.local_dataset_digests,
            "alliance_hints": self.alliance_hints,
        });
        let bytes = serde_json::to_vec(&canonical).expect("canonical snapshot JSON");
        self.snapshot_sha256_hex = sha256_hex_bytes(&bytes);
    }

    pub fn known_iso3_roster(&self) -> BTreeSet<String> {
        self.countries.keys().cloned().collect()
    }

    pub fn inventories_vec(&self) -> Vec<ForceInventory> {
        self.inventories.values().cloned().collect()
    }

    /// Merges an analyst-authored (`Tier A`) `ForceInventory` JSON payload (`GWS-5` + `NoWmdInvariant`).
    pub fn apply_tier_a_inventory_json(&mut self, raw_json: &str) -> Result<(), IngestError> {
        let mut inv = validate_force_inventory_json(raw_json)
            .map_err(|e| IngestError::SnapshotIntegrityError(e.to_string()))?;
        if !self.countries.contains_key(&inv.iso3) {
            return Err(IngestError::SnapshotIntegrityError(format!(
                "unknown country `{}` in Tier A inventory",
                inv.iso3
            )));
        }
        for e in &inv.entries {
            if is_prohibited_wmd_identifier(&e.platform_label) {
                return Err(IngestError::SnapshotIntegrityError(format!(
                    "WMD identifier rejected: {}",
                    e.platform_label
                )));
            }
        }
        inv.entries.sort_by_key(|e| e.equipment_class);
        self.inventories.insert(inv.iso3.clone(), inv);
        self.recompute_sha256();
        Ok(())
    }
}
