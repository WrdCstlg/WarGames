#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Ring 1B Deterministic ECS Core (`sim-core`).
//! Enforces private ECS component state mutated exclusively via `sim_invariants::ValidatedOrder`,
//! deterministic `IndexMap` entity storage, and hierarchical `ChaCha8Rng` stream derivation.

use indexmap::IndexMap;
use polemos_schemas::CbmlOrderPayload;
use rand_chacha::ChaCha8Rng;
use rand_core::{RngCore, SeedableRng};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sim_geodesy::{EcefVec3, Wgs84Coord};
use sim_invariants::ValidatedOrder;
use thiserror::Error;

/// Subsystem tags used in the deterministic `(master_seed, tick_index, subsystem_tag, entity_id)` PRNG hierarchy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u32)]
pub enum SubsystemRngTag {
    Kinematics = 1,
    SensorDetection = 2,
    SalvoAdjudication = 3,
    LogisticsAttrition = 4,
    ScaleDisaggregation = 5,
}

/// Deterministic PRNG stream hierarchy derived strictly from `(master_seed, tick_index, subsystem_tag, entity_id)`.
/// Zero OS entropy is ever invoked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeterministicRngHierarchy {
    master_seed: u64,
}

impl DeterministicRngHierarchy {
    pub const fn new(master_seed: u64) -> Self {
        Self { master_seed }
    }

    pub const fn master_seed(&self) -> u64 {
        self.master_seed
    }

    /// Derives an isolated 256-bit seed and constructs a `ChaCha8Rng` for `(master_seed, tick_index, subsystem_tag, entity_id)`.
    pub fn stream_for(
        &self,
        tick_index: u64,
        subsystem_tag: u32,
        entity_id: u64,
    ) -> ChaCha8Rng {
        let mut seed_bytes = [0u8; 32];
        seed_bytes[0..8].copy_from_slice(&self.master_seed.to_le_bytes());
        seed_bytes[8..16].copy_from_slice(&tick_index.to_le_bytes());
        seed_bytes[16..20].copy_from_slice(&subsystem_tag.to_le_bytes());
        seed_bytes[20..28].copy_from_slice(&entity_id.to_le_bytes());
        // Domain separation constant ("PLMS" in ASCII)
        seed_bytes[28..32].copy_from_slice(&0x534D_4C50u32.to_le_bytes());
        ChaCha8Rng::from_seed(seed_bytes)
    }

    /// Draws a deterministic uniform `u64` sample for the given tuple.
    pub fn sample_u64(
        &self,
        tick_index: u64,
        subsystem_tag: u32,
        entity_id: u64,
    ) -> u64 {
        let mut rng = self.stream_for(tick_index, subsystem_tag, entity_id);
        rng.next_u64()
    }
}

/// Private-field ECS component representing a simulated combat unit.
/// External crates cannot mutate fields directly; all mutations require a `ValidatedOrder`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnitEcsComponent {
    entity_id: u64,
    faction_id: u16,
    sidc_2525e: String,
    position: Wgs84Coord,
    velocity_ecef: EcefVec3,
    readiness_pct: f32,
    cohesion_pct: f32,
    fuel_kg: f32,
    hull_count: u32,
    munition_rounds: u32,
    ordered_speed_mps: f32,
}

/// Initialization parameters used to register a `UnitEcsComponent` without exposing internal mutable fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnitInitSpec {
    pub entity_id: u64,
    pub faction_id: u16,
    pub sidc_2525e: String,
    pub position: Wgs84Coord,
    pub readiness_pct: f32,
    pub cohesion_pct: f32,
    pub fuel_kg: f32,
    pub hull_count: u32,
    pub munition_rounds: u32,
}

impl UnitEcsComponent {
    pub fn new(spec: UnitInitSpec) -> Self {
        Self {
            entity_id: spec.entity_id,
            faction_id: spec.faction_id,
            sidc_2525e: spec.sidc_2525e,
            position: spec.position,
            velocity_ecef: EcefVec3::ZERO,
            readiness_pct: spec.readiness_pct,
            cohesion_pct: spec.cohesion_pct,
            fuel_kg: spec.fuel_kg,
            hull_count: spec.hull_count,
            munition_rounds: spec.munition_rounds,
            ordered_speed_mps: 0.0,
        }
    }

    pub fn entity_id(&self) -> u64 {
        self.entity_id
    }

    pub fn faction_id(&self) -> u16 {
        self.faction_id
    }

    pub fn sidc_2525e(&self) -> &str {
        &self.sidc_2525e
    }

    pub fn position(&self) -> Wgs84Coord {
        self.position
    }

    pub fn velocity_ecef(&self) -> EcefVec3 {
        self.velocity_ecef
    }

    pub fn readiness_pct(&self) -> f32 {
        self.readiness_pct
    }

    pub fn cohesion_pct(&self) -> f32 {
        self.cohesion_pct
    }

    pub fn fuel_kg(&self) -> f32 {
        self.fuel_kg
    }

    pub fn hull_count(&self) -> u32 {
        self.hull_count
    }

    pub fn munition_rounds(&self) -> u32 {
        self.munition_rounds
    }

    pub fn ordered_speed_mps(&self) -> f32 {
        self.ordered_speed_mps
    }
}

/// Errors occurring during ECS command execution or repository port operations.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SimCoreError {
    #[error("unit entity_id {0} not found in deterministic ECS store")]
    EntityNotFound(u64),
    #[error("order faction_id {order_faction} not authorized to command unit {entity_id} (faction {unit_faction})")]
    UnauthorizedFactionCommand {
        entity_id: u64,
        order_faction: u16,
        unit_faction: u16,
    },
    #[error("insufficient munition magazine on unit {entity_id}: requested {requested}, available {available}")]
    InsufficientMunitions {
        entity_id: u64,
        requested: u32,
        available: u32,
    },
    #[error("persistence port failure: {0}")]
    PersistenceError(String),
}

/// Deterministic ECS world state backed by `IndexMap` to guarantee canonical iteration order.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeterministicWorldEcs {
    run_id: String,
    tick_index: u64,
    rng_hierarchy: DeterministicRngHierarchy,
    units: IndexMap<u64, UnitEcsComponent>,
    applied_order_ids: Vec<String>,
}

impl DeterministicWorldEcs {
    pub fn new(run_id: impl Into<String>, master_seed: u64) -> Self {
        Self {
            run_id: run_id.into(),
            tick_index: 0,
            rng_hierarchy: DeterministicRngHierarchy::new(master_seed),
            units: IndexMap::new(),
            applied_order_ids: Vec::new(),
        }
    }

    pub fn run_id(&self) -> &str {
        &self.run_id
    }

    pub fn tick_index(&self) -> u64 {
        self.tick_index
    }

    pub fn rng_hierarchy(&self) -> &DeterministicRngHierarchy {
        &self.rng_hierarchy
    }

    pub fn register_unit(&mut self, unit: UnitEcsComponent) {
        self.units.insert(unit.entity_id, unit);
    }

    pub fn get_unit(&self, entity_id: u64) -> Option<&UnitEcsComponent> {
        self.units.get(&entity_id)
    }

    pub fn iter_units(&self) -> impl Iterator<Item = (&u64, &UnitEcsComponent)> {
        self.units.iter()
    }

    pub fn applied_order_ids(&self) -> &[String] {
        &self.applied_order_ids
    }

    /// Applies a sealed `ValidatedOrder` capability token to the ECS world state.
    /// External callers cannot bypass `sim-invariants` because `ValidatedOrder` cannot be constructed outside Ring 1A.
    pub fn apply_validated_order(&mut self, order: &ValidatedOrder) -> Result<(), SimCoreError> {
        let env = order.envelope();
        for &target_id in &env.target_unit_ids {
            let unit = self
                .units
                .get(&target_id)
                .ok_or(SimCoreError::EntityNotFound(target_id))?;
            if unit.faction_id != env.faction_id {
                return Err(SimCoreError::UnauthorizedFactionCommand {
                    entity_id: target_id,
                    order_faction: env.faction_id,
                    unit_faction: unit.faction_id,
                });
            }
        }

        for &target_id in &env.target_unit_ids {
            let unit = self
                .units
                .get_mut(&target_id)
                .expect("verified target_id presence");
            match &env.payload {
                CbmlOrderPayload::MoveOrder {
                    waypoints,
                    speed_limit_mps,
                    ..
                } => {
                    if let Some(first_wp) = waypoints.first() {
                        if let Ok(coord) =
                            Wgs84Coord::new(first_wp.lat_deg, first_wp.lon_deg, first_wp.alt_m)
                        {
                            unit.position = coord;
                        }
                    }
                    unit.ordered_speed_mps = *speed_limit_mps;
                }
                CbmlOrderPayload::EngageOrder { salvo_count, .. }
                | CbmlOrderPayload::StrikePackageOrder { salvo_count, .. } => {
                    if unit.munition_rounds < *salvo_count {
                        return Err(SimCoreError::InsufficientMunitions {
                            entity_id: target_id,
                            requested: *salvo_count,
                            available: unit.munition_rounds,
                        });
                    }
                    unit.munition_rounds -= *salvo_count;
                }
                CbmlOrderPayload::ResupplyOrder { quantity_kg, .. } => {
                    unit.fuel_kg += *quantity_kg;
                }
                CbmlOrderPayload::ScaleTransitionOrder {
                    preserve_hull_count,
                    preserve_fuel_kg,
                    preserve_munition_rounds,
                    ..
                } => {
                    unit.hull_count = *preserve_hull_count;
                    unit.fuel_kg = *preserve_fuel_kg;
                    unit.munition_rounds = *preserve_munition_rounds;
                }
                CbmlOrderPayload::IndustrialAllocationOrder { .. }
                | CbmlOrderPayload::ROEChangeOrder { .. } => {}
            }
        }

        self.applied_order_ids.push(env.order_id.clone());
        Ok(())
    }

    /// Advances the simulation clock by one deterministic tick and returns the SHA-256 state digest.
    pub fn step_tick(&mut self) -> [u8; 32] {
        self.tick_index = self.tick_index.saturating_add(1);
        self.compute_state_sha256()
    }

    /// Computes a canonical SHA-256 digest over the ordered `IndexMap` unit table and tick index.
    pub fn compute_state_sha256(&self) -> [u8; 32] {
        let mut hasher = Sha256::new();
        hasher.update(self.run_id.as_bytes());
        hasher.update(self.tick_index.to_le_bytes());
        for (entity_id, unit) in &self.units {
            hasher.update(entity_id.to_le_bytes());
            hasher.update(unit.faction_id.to_le_bytes());
            hasher.update(unit.sidc_2525e.as_bytes());
            hasher.update(unit.position.lat_deg.to_bits().to_le_bytes());
            hasher.update(unit.position.lon_deg.to_bits().to_le_bytes());
            hasher.update(unit.position.alt_m.to_bits().to_le_bytes());
            hasher.update(unit.readiness_pct.to_bits().to_le_bytes());
            hasher.update(unit.cohesion_pct.to_bits().to_le_bytes());
            hasher.update(unit.fuel_kg.to_bits().to_le_bytes());
            hasher.update(unit.hull_count.to_le_bytes());
            hasher.update(unit.munition_rounds.to_le_bytes());
        }
        let digest = hasher.finalize();
        let mut out = [0u8; 32];
        out.copy_from_slice(&digest);
        out
    }
}

/// Canonical dataset provenance record for licensing hygiene (`PUBLIC_DOMAIN`, `ODbL`, `CC_BY`, `NON_COMMERCIAL_RESTRICTED`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetProvenanceRecord {
    pub provenance_id: String,
    pub source_name: String,
    pub source_version: String,
    pub license_tier: String,
    pub commercial_build_allowed: bool,
}

/// Canonical scenario unit record shared across PostgreSQL/PostGIS and SQLite/R-Tree stores.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioUnitRecord {
    pub unit_id: u64,
    pub scenario_id: String,
    pub faction_id: u16,
    pub sidc_2525e: String,
    pub position: Wgs84Coord,
    pub readiness_pct: f32,
    pub cohesion_pct: f32,
}

/// Canonical Monte Carlo engagement telemetry record for DuckDB OLAP storage.
/// Stores precomputed WGS-84 ellipsoid `geodesic_range_m` rather than planar geometry distance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngagementTelemetryRecord {
    pub run_id: String,
    pub tick_index: u64,
    pub shooter_entity_id: u64,
    pub target_entity_id: u64,
    pub munition_sku_id: String,
    pub geodesic_range_m: f64,
    pub hit_probability: f32,
    pub kills_inflicted: u32,
}

/// Ring 1 Repository Port Trait for operational scenario and ORBAT persistence (implemented by Postgres and SQLite in Ring 2).
pub trait PortfolioStore {
    fn register_provenance(
        &mut self,
        record: &DatasetProvenanceRecord,
    ) -> Result<(), SimCoreError>;

    fn upsert_scenario_unit(&mut self, unit: &ScenarioUnitRecord) -> Result<(), SimCoreError>;

    fn query_units_in_bbox(
        &self,
        min_lat: f64,
        max_lat: f64,
        min_lon: f64,
        max_lon: f64,
    ) -> Result<Vec<ScenarioUnitRecord>, SimCoreError>;
}

/// Ring 1 Repository Port Trait for analytical Monte Carlo telemetry persistence (implemented by DuckDB in Ring 2).
pub trait TelemetryStore {
    fn append_engagement_telemetry(
        &mut self,
        records: &[EngagementTelemetryRecord],
    ) -> Result<usize, SimCoreError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chacha8_rng_hierarchy_is_bit_identical_across_1000_tuples() {
        let h1 = DeterministicRngHierarchy::new(0xCAFE_BABE_DEAD_BEEF);
        let h2 = DeterministicRngHierarchy::new(0xCAFE_BABE_DEAD_BEEF);

        for i in 0..1_000u64 {
            let tick = i * 3 + 1;
            let sub = ((i % 5) + 1) as u32;
            let entity = 10_000 + i;
            let s1 = h1.sample_u64(tick, sub, entity);
            let s2 = h2.sample_u64(tick, sub, entity);
            assert_eq!(s1, s2, "RNG divergence at tuple index {i}");

            // Perturbing any coordinate in the tuple must yield an independent stream
            let s_diff_tick = h1.sample_u64(tick + 1, sub, entity);
            let s_diff_entity = h1.sample_u64(tick, sub, entity + 1);
            assert_ne!(s1, s_diff_tick);
            assert_ne!(s1, s_diff_entity);
        }
    }
}
