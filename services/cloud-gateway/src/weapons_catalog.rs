//! Conventional-only weapons catalog and deployable joint-force reserve templates (`D-014` / `D-024`).
//! Attaches `SourcedValue` provenance to every weapon (`OBS-1`) and calibrates `SKU-152MM-KRASNOPOL` (`OBS-2`).

use crate::catalog_provenance_data::{
    ProvenancedCatalogRow, PROVENANCED_RESERVE_SPECS, PROVENANCED_WEAPON_SPECS,
};
use polemos_schemas::{DataSourceTier, SourceConfidence, SourcedValue};
use serde::{Deserialize, Serialize};
use sim_core::{DeterministicWorldEcs, SalvoWeaponProfile};

/// Metadata describing an authentic conventional munition profile with `SourcedValue` provenance (`D-024`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConventionalWeaponDto {
    pub sku: String,
    pub name: String,
    pub category: String,
    pub max_range_m: f64,
    pub base_pk: f32,
    pub defender_intercept_pk: f32,
    pub defender_intercepts_per_hull: u32,
    pub suppression_per_leaker: f32,
    pub default_salvo: u32,
    pub warhead_class: String,
    pub range_m_sourced: SourcedValue,
    pub base_pk_sourced: SourcedValue,
}

/// Pre-validated conventional unit template available for theater reinforcement (`POST /api/v1/deploy`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReserveUnitTemplateDto {
    pub template_id: String,
    pub faction_id: u16,
    pub branch: String,
    pub callsign_prefix: String,
    pub platform: String,
    pub sidc_2525e: String,
    pub domain: String,
    pub default_alt_m: f64,
    pub hull_count: u32,
    pub munition_rounds: u32,
    pub fuel_kg: f32,
    pub max_speed_mps: f32,
    pub sensor_range_km: f64,
    pub primary_sku: String,
    pub secondary_sku: String,
}

fn parse_weapon_row(entry: &ProvenancedCatalogRow) -> ConventionalWeaponDto {
    let p: Vec<&str> = entry.raw.split('|').collect();
    let max_range_m: f64 = p[3].parse().expect("valid range");
    let low_range_m: f64 = p[4].parse().expect("valid low range");
    let high_range_m: f64 = p[5].parse().expect("valid high range");
    let base_pk: f32 = p[6].parse().expect("valid pk");
    let pk64 = f64::from(base_pk);
    ConventionalWeaponDto {
        sku: p[0].to_string(),
        name: p[1].to_string(),
        category: p[2].to_string(),
        max_range_m,
        base_pk,
        defender_intercept_pk: p[7].parse().expect("valid ipk"),
        defender_intercepts_per_hull: 1,
        suppression_per_leaker: p[8].parse().expect("valid sup"),
        default_salvo: p[9].parse().expect("valid salvo"),
        warhead_class: "Conventional HE / Kinetic".to_string(),
        range_m_sourced: SourcedValue {
            value: max_range_m,
            low: low_range_m,
            high: high_range_m,
            source_id: "SRC-USGOV-CRS-DOD".to_string(),
            locator: entry.source_ref.to_string(),
            retrieved_on: "2026-11-12".to_string(),
            confidence: SourceConfidence::High,
            tier: DataSourceTier::Bundled,
            as_of_year: Some(2025),
            notes: None,
        },
        base_pk_sourced: SourcedValue {
            value: pk64,
            low: (pk64 - 0.14).max(0.15),
            high: (pk64 + 0.10).min(0.95),
            source_id: "SRC-RAND-MG888".to_string(),
            locator: format!(
                "{} (weapon reference); Pk from this tool's weapons table",
                entry.source_ref
            ),
            retrieved_on: "2026-11-12".to_string(),
            confidence: SourceConfidence::Likely,
            tier: DataSourceTier::Bundled,
            as_of_year: Some(2025),
            // D-039: the table row carries one reference per weapon and none for its Pk; the source
            // id above is carried over from Phase 9 and nobody has checked the report for these values.
            notes: Some(
                "Exploratory single-shot Pk. The point value comes from this tool's weapons table, which records no source for it. The low and high bounds are fixed offsets from it (0.14 below, 0.10 above, clamped to 0.15 and 0.95). The RAND MG-888-SRF attribution has not been checked against the source."
                    .to_string(),
            ),
        },
    }
}

fn parse_reserve_row(row: &str) -> ReserveUnitTemplateDto {
    let p: Vec<&str> = row.split('|').collect();
    ReserveUnitTemplateDto {
        template_id: p[0].to_string(),
        faction_id: p[1].parse().expect("valid faction"),
        branch: p[2].to_string(),
        callsign_prefix: p[3].to_string(),
        platform: p[4].to_string(),
        sidc_2525e: p[5].to_string(),
        domain: p[6].to_string(),
        default_alt_m: p[7].parse().expect("valid alt"),
        hull_count: p[8].parse().expect("valid hulls"),
        munition_rounds: p[9].parse().expect("valid rounds"),
        fuel_kg: p[10].parse().expect("valid fuel"),
        max_speed_mps: p[11].parse().expect("valid speed"),
        sensor_range_km: p[12].parse().expect("valid sensor"),
        primary_sku: p[13].to_string(),
        secondary_sku: p[14].to_string(),
    }
}

/// Returns the complete catalog of strictly conventional weapon profiles (`0` WMD).
pub fn conventional_weapons_catalog() -> Vec<ConventionalWeaponDto> {
    PROVENANCED_WEAPON_SPECS
        .iter()
        .map(parse_weapon_row)
        .collect()
}

/// Registers every conventional weapon profile onto `world`.
pub fn register_all_conventional_weapons(world: &mut DeterministicWorldEcs) {
    for spec in conventional_weapons_catalog() {
        world.register_weapon_profile(SalvoWeaponProfile {
            munition_sku_id: spec.sku,
            max_range_m: spec.max_range_m,
            base_pk: spec.base_pk,
            defender_intercept_pk: spec.defender_intercept_pk,
            defender_intercepts_per_hull: spec.defender_intercepts_per_hull,
            suppression_per_leaker: spec.suppression_per_leaker,
        });
    }
    world.register_weapon_profile(SalvoWeaponProfile {
        munition_sku_id: "SKU-FGM148-JAVELIN".to_string(),
        max_range_m: 4_750.0,
        base_pk: 0.78,
        defender_intercept_pk: 0.14,
        defender_intercepts_per_hull: 1,
        suppression_per_leaker: 0.08,
    });
}

/// Returns pre-validated Air Force, Navy, Submarine, Infantry, Armor, Artillery, and SAM reserves.
pub fn reserve_unit_templates() -> Vec<ReserveUnitTemplateDto> {
    PROVENANCED_RESERVE_SPECS
        .iter()
        .map(|entry| parse_reserve_row(entry.raw))
        .collect()
}
