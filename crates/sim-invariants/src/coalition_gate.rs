//! Ring 1A Sealed Coalition Membership & Mutual-Exclusivity Gate (`GW-T02`).

pub use crate::force_package_gate::{AllocatedFrontForce, ValidatedForcePackage};
use crate::SealedCapabilityToken;
use polemos_schemas::{
    verify_sourced_value_bounds, CoalitionSideSpec, ForceInventory, SchemaValidationError,
};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum CoalitionInvariantError {
    #[error("provenance or schema bounds violation: {0}")]
    Schema(#[from] SchemaValidationError),
    #[error("coalition scenario requires at least 2 distinct sides (got {0})")]
    InsufficientSides(usize),
    #[error("invalid or duplicate side_id `{0}` or faction_id `{1}`")]
    InvalidSideIdentity(String, u16),
    #[error("side `{0}` has an empty member list")]
    EmptySideMembers(String),
    #[error("invalid or unknown ISO-3 country code `{0}`")]
    UnknownOrInvalidCountry(String),
    #[error("country `{iso3}` assigned to multiple roles (`{first}` and `{second}`)")]
    DuplicateCountryAssignment {
        iso3: String,
        first: String,
        second: String,
    },
    #[error("lead_nation `{lead}` is not a member of side `{side_id}`")]
    LeadNationNotMember { side_id: String, lead: String },
    #[error("side `{side_id}` interoperability or breakpoint outside valid range")]
    InvalidDoctrineBounds { side_id: String },
    #[error("prohibited strategic/WMD platform or class `{0}` rejected (`NoWmdInvariant`)")]
    ProhibitedWmdPlatform(String),
    #[error("unknown conventional equipment class `{0}`")]
    UnknownEquipmentClass(String),
    #[error("invalid commitment on `{iso3}` front `{front_id}`: share={share}")]
    InvalidCommitmentShare {
        iso3: String,
        front_id: String,
        share: f64,
    },
    #[error("country `{iso3}` in commitment is not a member of side `{side_id}`")]
    CommitmentMemberMismatch { side_id: String, iso3: String },
    #[error(
        "national inventory over-commitment for `{iso3}` `{class_name}`: sum_shares={total_share}"
    )]
    OverCommitmentViolation {
        iso3: String,
        class_name: String,
        total_share: f64,
    },
    #[error("missing national ForceInventory for `{iso3}` class `{class_name}`")]
    MissingForceInventory { iso3: String, class_name: String },
}

fn is_valid_iso3(code: &str) -> bool {
    code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase())
}

/// Sealed capability token proving a multi-country coalition layout satisfies mutual-exclusivity and roster invariants.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedCoalition {
    sides: Vec<CoalitionSideSpec>,
    neutrals: Vec<String>,
    member_to_side: BTreeMap<String, u16>,
    _seal: SealedCapabilityToken,
}

impl ValidatedCoalition {
    pub fn sides(&self) -> &[CoalitionSideSpec] {
        &self.sides
    }
    pub fn neutrals(&self) -> &[String] {
        &self.neutrals
    }
    pub fn faction_for_country(&self, iso3: &str) -> Option<u16> {
        self.member_to_side.get(iso3).copied()
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct CoalitionValidator;

impl CoalitionValidator {
    /// Validates sides and neutrals against `known_roster` and mints a sealed `ValidatedCoalition`.
    pub fn validate_coalition(
        sides: Vec<CoalitionSideSpec>,
        neutrals: Vec<String>,
        known_roster: &BTreeSet<String>,
    ) -> Result<ValidatedCoalition, CoalitionInvariantError> {
        if sides.len() < 2 {
            return Err(CoalitionInvariantError::InsufficientSides(sides.len()));
        }
        let mut seen_side_ids = BTreeSet::new();
        let mut seen_factions = BTreeSet::new();
        let mut assigned_role: BTreeMap<String, String> = BTreeMap::new();
        let mut member_to_side: BTreeMap<String, u16> = BTreeMap::new();

        for side in &sides {
            if side.side_id.trim().is_empty()
                || side.faction_id == 0
                || !seen_side_ids.insert(side.side_id.clone())
                || !seen_factions.insert(side.faction_id)
            {
                return Err(CoalitionInvariantError::InvalidSideIdentity(
                    side.side_id.clone(),
                    side.faction_id,
                ));
            }
            if side.members.is_empty() {
                return Err(CoalitionInvariantError::EmptySideMembers(
                    side.side_id.clone(),
                ));
            }
            verify_sourced_value_bounds(&side.interoperability_factor)?;
            verify_sourced_value_bounds(&side.will_to_fight_breakpoint)?;
            let interop = side.interoperability_factor.value;
            let brk = side.will_to_fight_breakpoint.value;
            if !(0.1..=1.0).contains(&interop) || !(0.05..=0.95).contains(&brk) {
                return Err(CoalitionInvariantError::InvalidDoctrineBounds {
                    side_id: side.side_id.clone(),
                });
            }
            for iso3 in &side.members {
                if !is_valid_iso3(iso3) || !known_roster.contains(iso3) {
                    return Err(CoalitionInvariantError::UnknownOrInvalidCountry(
                        iso3.clone(),
                    ));
                }
                if let Some(prev) = assigned_role.insert(iso3.clone(), side.side_id.clone()) {
                    return Err(CoalitionInvariantError::DuplicateCountryAssignment {
                        iso3: iso3.clone(),
                        first: prev,
                        second: side.side_id.clone(),
                    });
                }
                member_to_side.insert(iso3.clone(), side.faction_id);
            }
            if !side.members.contains(&side.lead_nation) {
                return Err(CoalitionInvariantError::LeadNationNotMember {
                    side_id: side.side_id.clone(),
                    lead: side.lead_nation.clone(),
                });
            }
        }
        for n_iso in &neutrals {
            if !is_valid_iso3(n_iso) || !known_roster.contains(n_iso) {
                return Err(CoalitionInvariantError::UnknownOrInvalidCountry(
                    n_iso.clone(),
                ));
            }
            if let Some(prev) = assigned_role.insert(n_iso.clone(), "NEUTRAL".to_string()) {
                return Err(CoalitionInvariantError::DuplicateCountryAssignment {
                    iso3: n_iso.clone(),
                    first: prev,
                    second: "NEUTRAL".to_string(),
                });
            }
        }
        Ok(ValidatedCoalition {
            sides,
            neutrals,
            member_to_side,
            _seal: SealedCapabilityToken(()),
        })
    }

    /// Validates inventories and multi-front shares, partitions via largest-remainder, and mints `ValidatedForcePackage`.
    pub fn validate_force_package(
        coalition: &ValidatedCoalition,
        inventories: &[ForceInventory],
    ) -> Result<ValidatedForcePackage, CoalitionInvariantError> {
        crate::force_package_gate::build_validated_force_package(coalition, inventories)
    }
}
