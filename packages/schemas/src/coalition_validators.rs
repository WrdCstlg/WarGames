//! Ring 0 Draft 2020-12 JSON Schema & Provenance Invariant Validators (`GW-T01` / `GWS-2` / `GWS-5`).

use crate::coalition::{
    CoalitionScenario, CompetingFieldEstimate, CountryProfile, DataManifest, DatasetManifestEntry,
    ForceInventory, SelectionRuleKind, SourcedValue,
};
use crate::{SchemaValidationError, MSDL_SCENARIO_SCHEMA_JSON};

pub const SOURCED_VALUE_SCHEMA_JSON: &str = include_str!("../json/sourced_value.schema.json");
pub const COUNTRY_PROFILE_SCHEMA_JSON: &str = include_str!("../json/country_profile.schema.json");
pub const FORCE_INVENTORY_SCHEMA_JSON: &str = include_str!("../json/force_inventory.schema.json");
pub const DATA_MANIFEST_SCHEMA_JSON: &str = include_str!("../json/data_manifest.schema.json");
pub const COALITION_SCENARIO_SCHEMA_JSON: &str =
    include_str!("../json/coalition_scenario.schema.json");

const RESTRICTED_TIERS: &[&str] = &[
    "NON_COMMERCIAL_RESTRICTED",
    "PERMISSION_REQUIRED",
    "PROPRIETARY_SUBSCRIPTION",
];

fn parse_and_validate_schema<T: serde::de::DeserializeOwned>(
    raw_json: &str,
    _schema_str: &str,
) -> Result<T, SchemaValidationError> {
    let instance: serde_json::Value = serde_json::from_str(raw_json)
        .map_err(|e| SchemaValidationError::InvalidJsonSyntax(e.to_string()))?;

    #[cfg(not(target_arch = "wasm32"))]
    {
        let schema_val: serde_json::Value =
            serde_json::from_str(_schema_str).expect("valid embedded Draft 2020-12 JSON schema");
        let validator =
            jsonschema::validator_for(&schema_val).expect("compile embedded JSON schema");
        let mut errors = validator.iter_errors(&instance);
        if let Some(first_err) = errors.next() {
            return Err(SchemaValidationError::SchemaViolation(
                first_err.to_string(),
            ));
        }
    }

    serde_json::from_value(instance)
        .map_err(|e| SchemaValidationError::SchemaViolation(e.to_string()))
}

/// Validates a raw SISO MSDL JSON string against `msdl_scenario.schema.json`.
pub fn validate_msdl_scenario_json(
    raw_json: &str,
) -> Result<serde_json::Value, SchemaValidationError> {
    parse_and_validate_schema(raw_json, MSDL_SCENARIO_SCHEMA_JSON)
}

/// Enforces `GWS-5` (`source_id`, `locator`, `retrieved_on` non-empty and finite `low <= value <= high`).
pub fn verify_sourced_value_bounds(sv: &SourcedValue) -> Result<(), SchemaValidationError> {
    if sv.source_id.trim().is_empty()
        || sv.locator.trim().is_empty()
        || sv.retrieved_on.trim().is_empty()
    {
        return Err(SchemaValidationError::SchemaViolation(
            "GWS-5 violation: SourcedValue requires non-empty source_id, locator, and retrieved_on"
                .to_string(),
        ));
    }
    if !sv.value.is_finite() || !sv.low.is_finite() || !sv.high.is_finite() {
        return Err(SchemaValidationError::SchemaViolation(
            "SourcedValue bounds must be finite numbers".to_string(),
        ));
    }
    if sv.low > sv.value || sv.value > sv.high {
        return Err(SchemaValidationError::SchemaViolation(format!(
            "SourcedValue interval violation: expected low <= value <= high, got {} <= {} <= {}",
            sv.low, sv.value, sv.high
        )));
    }
    Ok(())
}

/// Enforces `chk_license_commercial_gate` and `chk_redistribution_gate` on a manifest entry (`GWS-2`).
pub fn verify_manifest_entry_gates(
    entry: &DatasetManifestEntry,
) -> Result<(), SchemaValidationError> {
    let is_restricted = RESTRICTED_TIERS.contains(&entry.license_tier.as_str());
    if is_restricted && entry.commercial_build_allowed {
        return Err(SchemaValidationError::SchemaViolation(format!(
            "chk_license_commercial_gate violation on `{}`: restricted tier `{}` cannot enable commercial_build_allowed",
            entry.dataset_id, entry.license_tier
        )));
    }
    if is_restricted && (entry.redistribution_allowed || entry.storage_scope == "BUNDLED") {
        return Err(SchemaValidationError::SchemaViolation(format!(
            "chk_redistribution_gate violation on `{}`: restricted tier `{}` cannot be BUNDLED or redistributed",
            entry.dataset_id, entry.license_tier
        )));
    }
    Ok(())
}

pub fn validate_sourced_value_json(raw_json: &str) -> Result<SourcedValue, SchemaValidationError> {
    let sv: SourcedValue = parse_and_validate_schema(raw_json, SOURCED_VALUE_SCHEMA_JSON)?;
    verify_sourced_value_bounds(&sv)?;
    Ok(sv)
}

pub fn validate_country_profile_json(
    raw_json: &str,
) -> Result<CountryProfile, SchemaValidationError> {
    let p: CountryProfile = parse_and_validate_schema(raw_json, COUNTRY_PROFILE_SCHEMA_JSON)?;
    verify_sourced_value_bounds(&p.national_resources.population)?;
    verify_sourced_value_bounds(&p.national_resources.gdp_usd)?;
    if let Some(ref u) = p.national_resources.urban_population {
        verify_sourced_value_bounds(u)?;
    }
    if let Some(ref s) = p.national_resources.iron_steel_tons {
        verify_sourced_value_bounds(s)?;
    }
    if let Some(ref e) = p.national_resources.primary_energy_pec {
        verify_sourced_value_bounds(e)?;
    }
    verify_sourced_value_bounds(&p.national_performance.mobilization_capacity)?;
    verify_sourced_value_bounds(&p.national_performance.c2_readiness_index)?;
    verify_sourced_value_bounds(&p.military_capability.active_personnel)?;
    if let Some(ref r) = p.military_capability.reserve_personnel {
        verify_sourced_value_bounds(r)?;
    }
    if let Some(ref m) = p.military_capability.military_expenditure_usd {
        verify_sourced_value_bounds(m)?;
    }
    verify_sourced_value_bounds(&p.military_capability.military_expenditure_pct_gdp)?;
    if let Some(ref c) = p.military_capability.cinc_score {
        verify_sourced_value_bounds(c)?;
    }
    verify_sourced_value_bounds(&p.deterrence_posture.existential_threat_threshold)?;
    let thr = p.deterrence_posture.existential_threat_threshold.value;
    if !(0.0..=1.0).contains(&thr) {
        return Err(SchemaValidationError::SchemaViolation(
            "existential_threat_threshold must be within [0.0, 1.0]".to_string(),
        ));
    }
    for CompetingFieldEstimate { estimate, .. } in &p.competing_estimates {
        verify_sourced_value_bounds(estimate)?;
    }
    Ok(p)
}

pub fn validate_force_inventory_json(
    raw_json: &str,
) -> Result<ForceInventory, SchemaValidationError> {
    let inv: ForceInventory = parse_and_validate_schema(raw_json, FORCE_INVENTORY_SCHEMA_JSON)?;
    for entry in &inv.entries {
        verify_sourced_value_bounds(&entry.inventory_count)?;
        verify_sourced_value_bounds(&entry.readiness_rate)?;
        if entry.inventory_count.low < 0.0 {
            return Err(SchemaValidationError::SchemaViolation(
                "inventory_count cannot be negative".to_string(),
            ));
        }
        if entry.readiness_rate.low < 0.0 || entry.readiness_rate.high > 1.0 {
            return Err(SchemaValidationError::SchemaViolation(
                "readiness_rate bounds must lie in [0.0, 1.0]".to_string(),
            ));
        }
    }
    Ok(inv)
}

pub fn validate_data_manifest_json(raw_json: &str) -> Result<DataManifest, SchemaValidationError> {
    let manifest: DataManifest = parse_and_validate_schema(raw_json, DATA_MANIFEST_SCHEMA_JSON)?;
    for entry in &manifest.datasets {
        verify_manifest_entry_gates(entry)?;
    }
    Ok(manifest)
}

pub fn validate_coalition_scenario_json(
    raw_json: &str,
) -> Result<CoalitionScenario, SchemaValidationError> {
    let scen: CoalitionScenario =
        parse_and_validate_schema(raw_json, COALITION_SCENARIO_SCHEMA_JSON)?;
    if scen.security_classification != "UNCLASSIFIED" {
        return Err(SchemaValidationError::SchemaViolation(
            "GWS-3 violation: coalition_scenario security_classification must be UNCLASSIFIED"
                .to_string(),
        ));
    }
    for entry in &scen.data_manifest.datasets {
        verify_manifest_entry_gates(entry)?;
    }
    for side in &scen.sides {
        verify_sourced_value_bounds(&side.interoperability_factor)?;
        verify_sourced_value_bounds(&side.will_to_fight_breakpoint)?;
    }
    Ok(scen)
}

/// Deterministic multi-source resolver (`D-023` / `GWS-8`) -- never silently averages competing sources.
pub fn resolve_competing_sourced_values(
    candidates: &[SourcedValue],
    rule: SelectionRuleKind,
) -> Result<SourcedValue, SchemaValidationError> {
    if candidates.is_empty() {
        return Err(SchemaValidationError::SchemaViolation(
            "GWS-5 violation: cannot resolve empty SourcedValue candidate slice".to_string(),
        ));
    }
    for c in candidates {
        verify_sourced_value_bounds(c)?;
    }
    let best = candidates
        .iter()
        .max_by(|a, b| {
            a.tier
                .precedence_rank()
                .cmp(&b.tier.precedence_rank())
                .then_with(|| a.as_of_year.unwrap_or(0).cmp(&b.as_of_year.unwrap_or(0)))
                .then_with(|| a.retrieved_on.cmp(&b.retrieved_on))
                .then_with(|| a.source_id.cmp(&b.source_id))
        })
        .expect("non-empty candidates");

    match rule {
        SelectionRuleKind::TierPrecedenceMostRecent => Ok(best.clone()),
        SelectionRuleKind::EnvelopeSpanningAllSources => {
            let mut min_low = best.low;
            let mut max_high = best.high;
            for c in candidates {
                if c.low < min_low {
                    min_low = c.low;
                }
                if c.high > max_high {
                    max_high = c.high;
                }
            }
            let mut out = best.clone();
            out.low = min_low;
            out.high = max_high;
            Ok(out)
        }
    }
}
