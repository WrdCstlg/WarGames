//! Ring 1A Conventional-Only Weapons Gate (`NoWmdInvariant`).
//! Enforces strict prohibition of nuclear, thermonuclear, biological, chemical, radiological,
//! and strategic WMD warheads across all C-BML combat, resupply, and industrial orders (`D-014`).

use polemos_schemas::{CbmlOrderEnvelope, CbmlOrderPayload};

const PROHIBITED_WMD_TOKENS: &[&str] = &[
    "WMD",
    "NUC",
    "NUKE",
    "NUCLEAR",
    "THERMONUCLEAR",
    "CBRN",
    "NBC",
    "CHEM",
    "CHEMICAL",
    "BIO",
    "BIOLOGICAL",
    "RADIOLOGICAL",
    "DIRTYBOMB",
    "VX",
    "SARIN",
    "SOMAN",
    "TABUN",
    "NOVICHOK",
    "MUSTARD",
    "ANTHRAX",
    "RICIN",
    "SMALLPOX",
    "BOTULINUM",
    "ICBM",
    "SLBM",
    "SSBN",
    "MIRV",
    "B61",
    "B83",
    "W76",
    "W78",
    "W80",
    "W87",
    "W88",
    "SARMAT",
    "RS28",
    "TRIDENT",
    "BULAVA",
    "TOPOL",
    "YARS",
    "DF41",
];

const PROHIBITED_WMD_SUBSTRINGS: &[&str] = &[
    "NUCLEAR",
    "THERMONUC",
    "WMD",
    "CBRN",
    "BIOLOGICAL",
    "RADIOLOGICAL",
    "NOVICHOK",
    "ANTHRAX",
    "SARIN",
    "POSEIDON-NUC",
    "POSEIDON_NUC",
];

/// Returns `true` if `identifier` designates a prohibited WMD (nuclear, biological, chemical, or radiological) system.
pub fn is_prohibited_wmd_identifier(identifier: &str) -> bool {
    let upper = identifier.trim().to_ascii_uppercase();
    if upper.is_empty() {
        return false;
    }
    if PROHIBITED_WMD_SUBSTRINGS
        .iter()
        .any(|sub| upper.contains(sub))
    {
        return true;
    }
    upper
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|tok| !tok.is_empty())
        .any(|tok| PROHIBITED_WMD_TOKENS.contains(&tok))
}

/// Inspects a `CbmlOrderEnvelope` and returns the offending identifier if any WMD weapon or supply class is referenced.
pub fn detect_wmd_violation(envelope: &CbmlOrderEnvelope) -> Option<String> {
    match &envelope.payload {
        CbmlOrderPayload::EngageOrder {
            munition_sku_id, ..
        }
        | CbmlOrderPayload::StrikePackageOrder {
            munition_sku_id, ..
        }
        | CbmlOrderPayload::IndustrialAllocationOrder {
            munition_sku_id, ..
        } => {
            if is_prohibited_wmd_identifier(munition_sku_id) {
                return Some(munition_sku_id.clone());
            }
        }
        CbmlOrderPayload::ResupplyOrder { supply_class, .. } => {
            if is_prohibited_wmd_identifier(supply_class) {
                return Some(supply_class.clone());
            }
        }
        CbmlOrderPayload::MoveOrder { .. }
        | CbmlOrderPayload::ROEChangeOrder { .. }
        | CbmlOrderPayload::ScaleTransitionOrder { .. } => {}
    }
    None
}
