//! Ring 1A Sealed Unit Spawn Gate (`RM-T02` / `OBS-20-8`).
//! Ensures dynamic mid-game unit deployments pass `NoWmdInvariant`, coordinate bounds, and finite mass bounds.

use crate::{is_prohibited_wmd_identifier, InvariantError, SealedCapabilityToken};
use serde::{Deserialize, Serialize};
use sim_geodesy::Wgs84Coord;

/// Raw dynamic unit spawn specification submitted for Ring 1A invariant validation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnitSpawnSpec {
    pub entity_id: u64,
    pub faction_id: u16,
    pub sidc_2525e: String,
    pub label: String,
    pub lat_deg: f64,
    pub lon_deg: f64,
    pub alt_m: f64,
    pub readiness_pct: f32,
    pub cohesion_pct: f32,
    pub fuel_kg: f32,
    pub hull_count: u32,
    pub munition_rounds: u32,
}

/// Sealed capability token proving a unit spawn passed Ring 1A `NoWmdInvariant` and mass bounds (`P-2` #3).
#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedUnitSpawn {
    spec: UnitSpawnSpec,
    coord: Wgs84Coord,
    _seal: SealedCapabilityToken,
}

impl ValidatedUnitSpawn {
    pub fn spec(&self) -> &UnitSpawnSpec {
        &self.spec
    }
    pub fn coord(&self) -> Wgs84Coord {
        self.coord
    }
}

/// Ring 1A validator minting sealed `ValidatedUnitSpawn` capability tokens.
#[derive(Debug, Default, Clone, Copy)]
pub struct UnitSpawnValidator;

impl UnitSpawnValidator {
    pub fn validate(spec: UnitSpawnSpec) -> Result<ValidatedUnitSpawn, InvariantError> {
        if spec.entity_id == 0 {
            return Err(InvariantError::InvalidTargetUnits);
        }
        if spec.faction_id == 0 || spec.faction_id > 3 {
            return Err(InvariantError::InvalidFactionId);
        }
        if spec.sidc_2525e.trim().len() != 20 || spec.label.trim().is_empty() {
            return Err(InvariantError::EmptyIdentity);
        }
        if is_prohibited_wmd_identifier(&spec.sidc_2525e)
            || is_prohibited_wmd_identifier(&spec.label)
        {
            return Err(InvariantError::ProhibitedWmdWeapon(spec.label));
        }
        let coord = Wgs84Coord::new(spec.lat_deg, spec.lon_deg, spec.alt_m)?;
        if spec.hull_count == 0 || spec.hull_count > 10_000 {
            return Err(InvariantError::ZeroSalvoCount);
        }
        if spec.munition_rounds > 1_000_000 {
            return Err(InvariantError::InvalidIndustrialAllocation);
        }
        if !spec.fuel_kg.is_finite() || spec.fuel_kg < 0.0 || spec.fuel_kg > 10_000_000.0 {
            return Err(InvariantError::InvalidSupplyQuantity(spec.fuel_kg));
        }
        if !spec.readiness_pct.is_finite()
            || !(0.0..=1.0).contains(&spec.readiness_pct)
            || !spec.cohesion_pct.is_finite()
            || !(0.0..=1.0).contains(&spec.cohesion_pct)
        {
            return Err(InvariantError::InvalidIndustrialAllocation);
        }
        Ok(ValidatedUnitSpawn {
            spec,
            coord,
            _seal: SealedCapabilityToken(()),
        })
    }
}
