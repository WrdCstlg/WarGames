#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Ring 1B Deterministic ECS Core (`sim-core`).
//! Enforces private ECS component state mutated exclusively via `sim_invariants` capability tokens
//! (`ValidatedOrder`, `ValidatedDisaggregation`, `ValidatedReaggregation`), deterministic `IndexMap`
//! entity storage, WGS-84 ellipsoid waypoint kinematics, Hughes salvo / RK4 Lanchester combat
//! adjudication, and hierarchical `ChaCha8Rng` stream derivation.

pub mod combat;
pub mod kinematics;
pub mod scale;

pub use combat::{
    lanchester_square_invariant, resolve_tactical_salvo, solve_lanchester_rk4,
    LanchesterEngagementInput, LanchesterEngagementResult, LanchesterLaw, SalvoEngagementContext,
    SalvoResolutionOutcome, SalvoWeaponProfile,
};
pub use kinematics::{
    advance_geodesic_waypoints, KinematicsStepOutcome, KinematicsStepParams, SimulationScaleTier,
};
pub use scale::{disaggregate_positions_around_centroid, hull_weighted_wgs84_centroid};

use indexmap::IndexMap;
use polemos_schemas::CbmlOrderPayload;
use rand_chacha::ChaCha8Rng;
use rand_core::{RngCore, SeedableRng};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sim_geodesy::{EcefVec3, GeodesicSolver, Wgs84Coord, Wgs84GeodesicSolver};
use sim_invariants::{
    ConservationGate, ConservedMassSnapshot, MorsConservationVerifier, ValidatedDisaggregation,
    ValidatedOrder, ValidatedReaggregation,
};
use std::collections::VecDeque;
use thiserror::Error;

#[inline]
fn canonical_f64_bits(val: f64) -> [u8; 8] {
    (val + 0.0).to_bits().to_le_bytes()
}

#[inline]
fn canonical_f32_bits(val: f32) -> [u8; 4] {
    (val + 0.0).to_bits().to_le_bytes()
}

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
    pub fn stream_for(&self, tick_index: u64, subsystem_tag: u32, entity_id: u64) -> ChaCha8Rng {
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
    pub fn sample_u64(&self, tick_index: u64, subsystem_tag: u32, entity_id: u64) -> u64 {
        let mut rng = self.stream_for(tick_index, subsystem_tag, entity_id);
        rng.next_u64()
    }
}

/// Private-field ECS component representing a simulated combat unit or formation.
/// External crates cannot mutate fields directly; all mutations require a `sim-invariants` capability token.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnitEcsComponent {
    entity_id: u64,
    faction_id: u16,
    sidc_2525e: String,
    scale_tier: SimulationScaleTier,
    position: Wgs84Coord,
    velocity_ecef: EcefVec3,
    readiness_pct: f32,
    cohesion_pct: f32,
    suppression_pct: f32,
    fuel_kg_exact: f64,
    hull_count: u32,
    munition_rounds: u32,
    ordered_speed_mps: f32,
    fuel_burn_kg_per_km_per_hull: f32,
    parent_formation_id: u64,
    is_disaggregated_container: bool,
    waypoints: VecDeque<Wgs84Coord>,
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
            scale_tier: SimulationScaleTier::Tactical,
            position: spec.position,
            velocity_ecef: EcefVec3::ZERO,
            readiness_pct: spec.readiness_pct,
            cohesion_pct: spec.cohesion_pct,
            suppression_pct: 0.0,
            fuel_kg_exact: f64::from(spec.fuel_kg),
            hull_count: spec.hull_count,
            munition_rounds: spec.munition_rounds,
            ordered_speed_mps: 0.0,
            fuel_burn_kg_per_km_per_hull: 3.5,
            parent_formation_id: 0,
            is_disaggregated_container: false,
            waypoints: VecDeque::new(),
        }
    }

    /// Configures initial multi-scale resolution tier prior to registration in `DeterministicWorldEcs`.
    pub fn with_scale_tier(mut self, tier: SimulationScaleTier) -> Self {
        self.scale_tier = tier;
        self
    }

    /// Configures platform fuel burn rate (`kg` per `km` per hull) prior to registration.
    pub fn with_fuel_burn_rate(mut self, kg_per_km_per_hull: f32) -> Self {
        self.fuel_burn_kg_per_km_per_hull = kg_per_km_per_hull.max(0.0);
        self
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

    pub fn scale_tier(&self) -> SimulationScaleTier {
        self.scale_tier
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

    pub fn suppression_pct(&self) -> f32 {
        self.suppression_pct
    }

    pub fn fuel_kg(&self) -> f32 {
        self.fuel_kg_exact as f32
    }

    pub fn fuel_kg_exact(&self) -> f64 {
        self.fuel_kg_exact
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

    pub fn fuel_burn_kg_per_km_per_hull(&self) -> f32 {
        self.fuel_burn_kg_per_km_per_hull
    }

    pub fn parent_formation_id(&self) -> u64 {
        self.parent_formation_id
    }

    pub fn is_disaggregated_container(&self) -> bool {
        self.is_disaggregated_container
    }

    pub fn pending_waypoint_count(&self) -> usize {
        self.waypoints.len()
    }

    /// Returns active MORS conserved combat mass (`0` when disaggregated into active child sub-elements).
    pub fn conserved_mass_snapshot(&self) -> ConservedMassSnapshot {
        if self.is_disaggregated_container {
            ConservedMassSnapshot {
                hull_count: 0,
                total_munition_rounds: 0,
                total_fuel_kg: 0.0,
            }
        } else {
            ConservedMassSnapshot {
                hull_count: self.hull_count,
                total_munition_rounds: u64::from(self.munition_rounds),
                total_fuel_kg: self.fuel_kg_exact,
            }
        }
    }
}

/// Errors occurring during ECS command execution, scale transitions, or repository port operations.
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
    #[error("unit {0} is currently disaggregated into sub-elements and cannot execute direct tactical orders")]
    InactiveDisaggregatedContainer(u64),
    #[error("formation {0} is already disaggregated")]
    AlreadyDisaggregated(u64),
    #[error("child entity_id {0} already exists in deterministic ECS store")]
    EntityIdCollision(u64),
    #[error("live ECS conserved mass for entity {0} does not match the sealed conservation token")]
    ScaleConservationMismatch(u64),
    #[error("formation {0} cannot be re-aggregated because container state or child membership is invalid")]
    InvalidReaggregationState(u64),
    #[error("force-on-force engagement requires opposing factions ({blue_id} vs {red_id})")]
    SameFactionEngagement { blue_id: u64, red_id: u64 },
    #[error("geodesic computation failed: {0}")]
    GeodesyFailure(String),
    #[error("persistence port failure: {0}")]
    PersistenceError(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct PendingSalvoEvent {
    shooter_entity_id: u64,
    shooter_faction_id: u16,
    target_entity_id: u64,
    munition_sku_id: String,
    salvo_count: u32,
    max_range_m: f64,
}

/// Deterministic ECS world state backed by `IndexMap` to guarantee canonical iteration order.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeterministicWorldEcs {
    run_id: String,
    tick_index: u64,
    rng_hierarchy: DeterministicRngHierarchy,
    units: IndexMap<u64, UnitEcsComponent>,
    weapon_profiles: IndexMap<String, SalvoWeaponProfile>,
    pending_salvos: Vec<PendingSalvoEvent>,
    telemetry_buffer: Vec<EngagementTelemetryRecord>,
    applied_order_ids: Vec<String>,
    total_hulls_destroyed: u32,
    total_munitions_expended: u64,
    total_fuel_burned_kg: f64,
    total_fuel_resupplied_kg: f64,
}

impl DeterministicWorldEcs {
    pub fn new(run_id: impl Into<String>, master_seed: u64) -> Self {
        Self {
            run_id: run_id.into(),
            tick_index: 0,
            rng_hierarchy: DeterministicRngHierarchy::new(master_seed),
            units: IndexMap::new(),
            weapon_profiles: IndexMap::new(),
            pending_salvos: Vec::new(),
            telemetry_buffer: Vec::new(),
            applied_order_ids: Vec::new(),
            total_hulls_destroyed: 0,
            total_munitions_expended: 0,
            total_fuel_burned_kg: 0.0,
            total_fuel_resupplied_kg: 0.0,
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

    pub fn register_weapon_profile(&mut self, profile: SalvoWeaponProfile) {
        self.weapon_profiles
            .insert(profile.munition_sku_id.clone(), profile);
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

    pub fn total_hulls_destroyed(&self) -> u32 {
        self.total_hulls_destroyed
    }

    pub fn total_munitions_expended(&self) -> u64 {
        self.total_munitions_expended
    }

    pub fn total_fuel_burned_kg(&self) -> f64 {
        self.total_fuel_burned_kg
    }

    pub fn total_fuel_resupplied_kg(&self) -> f64 {
        self.total_fuel_resupplied_kg
    }

    /// Computes total active conserved combat mass across all non-container units in the world.
    pub fn total_active_conserved_mass(&self) -> ConservedMassSnapshot {
        let mut hulls = 0u32;
        let mut rounds = 0u64;
        let mut fuel = 0.0f64;
        for unit in self.units.values() {
            let snap = unit.conserved_mass_snapshot();
            hulls = hulls.saturating_add(snap.hull_count);
            rounds = rounds.saturating_add(snap.total_munition_rounds);
            fuel += snap.total_fuel_kg;
        }
        ConservedMassSnapshot {
            hull_count: hulls,
            total_munition_rounds: rounds,
            total_fuel_kg: fuel,
        }
    }

    /// Drains accumulated `EngagementTelemetryRecord` entries ready for DuckDB OLAP ingestion.
    pub fn drain_engagement_telemetry(&mut self) -> Vec<EngagementTelemetryRecord> {
        std::mem::take(&mut self.telemetry_buffer)
    }

    /// Applies a sealed `ValidatedOrder` capability token to the ECS world state.
    /// External callers cannot bypass `sim-invariants` because `ValidatedOrder` cannot be constructed outside Ring 1A.
    pub fn apply_validated_order(&mut self, order: &ValidatedOrder) -> Result<(), SimCoreError> {
        let env = order.envelope();
        let verifier = MorsConservationVerifier;

        // Pass 1: Pre-flight authorization, container state, and magazine checks before mutating any entity.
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
            if unit.is_disaggregated_container {
                return Err(SimCoreError::InactiveDisaggregatedContainer(target_id));
            }
            match &env.payload {
                CbmlOrderPayload::EngageOrder { salvo_count, .. }
                | CbmlOrderPayload::StrikePackageOrder { salvo_count, .. } => {
                    if unit.munition_rounds < *salvo_count {
                        return Err(SimCoreError::InsufficientMunitions {
                            entity_id: target_id,
                            requested: *salvo_count,
                            available: unit.munition_rounds,
                        });
                    }
                }
                CbmlOrderPayload::ScaleTransitionOrder {
                    preserve_hull_count,
                    preserve_fuel_kg,
                    preserve_munition_rounds,
                    ..
                } => {
                    let candidate = ConservedMassSnapshot {
                        hull_count: *preserve_hull_count,
                        total_munition_rounds: u64::from(*preserve_munition_rounds),
                        total_fuel_kg: f64::from(*preserve_fuel_kg),
                    };
                    if verifier
                        .verify_scale_transition_conservation(
                            unit.conserved_mass_snapshot(),
                            &[candidate],
                        )
                        .is_err()
                    {
                        return Err(SimCoreError::ScaleConservationMismatch(target_id));
                    }
                }
                _ => {}
            }
        }

        // Pass 2: Atomic state transition across all validated target entities.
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
                    unit.waypoints.clear();
                    for wp in waypoints {
                        if let Ok(coord) = Wgs84Coord::new(wp.lat_deg, wp.lon_deg, wp.alt_m) {
                            unit.waypoints.push_back(coord);
                        }
                    }
                    unit.ordered_speed_mps = *speed_limit_mps;
                }
                CbmlOrderPayload::EngageOrder {
                    target_track_or_node_id,
                    munition_sku_id,
                    salvo_count,
                    max_range_m,
                } => {
                    unit.munition_rounds -= *salvo_count;
                    self.total_munitions_expended = self
                        .total_munitions_expended
                        .saturating_add(u64::from(*salvo_count));
                    self.pending_salvos.push(PendingSalvoEvent {
                        shooter_entity_id: target_id,
                        shooter_faction_id: unit.faction_id,
                        target_entity_id: *target_track_or_node_id,
                        munition_sku_id: munition_sku_id.clone(),
                        salvo_count: *salvo_count,
                        max_range_m: f64::from(*max_range_m),
                    });
                }
                CbmlOrderPayload::StrikePackageOrder {
                    target_track_or_node_id,
                    munition_sku_id,
                    salvo_count,
                    ingress_waypoints,
                    egress_waypoints,
                    ..
                } => {
                    unit.munition_rounds -= *salvo_count;
                    self.total_munitions_expended = self
                        .total_munitions_expended
                        .saturating_add(u64::from(*salvo_count));
                    unit.waypoints.clear();
                    for wp in ingress_waypoints.iter().chain(egress_waypoints.iter()) {
                        if let Ok(coord) = Wgs84Coord::new(wp.lat_deg, wp.lon_deg, wp.alt_m) {
                            unit.waypoints.push_back(coord);
                        }
                    }
                    if unit.ordered_speed_mps <= 0.0 {
                        unit.ordered_speed_mps = 250.0;
                    }
                    self.pending_salvos.push(PendingSalvoEvent {
                        shooter_entity_id: target_id,
                        shooter_faction_id: unit.faction_id,
                        target_entity_id: *target_track_or_node_id,
                        munition_sku_id: munition_sku_id.clone(),
                        salvo_count: *salvo_count,
                        max_range_m: 1_500_000.0,
                    });
                }
                CbmlOrderPayload::ResupplyOrder { quantity_kg, .. } => {
                    let added_kg = f64::from(*quantity_kg);
                    unit.fuel_kg_exact += added_kg;
                    self.total_fuel_resupplied_kg += added_kg;
                }
                CbmlOrderPayload::ScaleTransitionOrder { target_scale, .. } => {
                    unit.scale_tier = match target_scale.as_str() {
                        "Operational" => SimulationScaleTier::Operational,
                        "Strategic" => SimulationScaleTier::Strategic,
                        _ => SimulationScaleTier::Tactical,
                    };
                }
                CbmlOrderPayload::IndustrialAllocationOrder { .. }
                | CbmlOrderPayload::ROEChangeOrder { .. } => {}
            }
        }

        self.applied_order_ids.push(env.order_id.clone());
        Ok(())
    }

    /// Disaggregates a parent formation into dispersed sub-elements gated by a sealed `ValidatedDisaggregation` token.
    pub fn disaggregate_formation(
        &mut self,
        child_base_entity_id: u64,
        dispersion_radius_m: f64,
        plan: &ValidatedDisaggregation,
    ) -> Result<Vec<u64>, SimCoreError> {
        let parent_id = plan.parent_entity_id();
        let verifier = MorsConservationVerifier;

        let (
            faction_id,
            sidc_2525e,
            parent_tier,
            parent_pos,
            readiness_pct,
            cohesion_pct,
            suppression_pct,
            burn_rate,
            live_parent_snap,
            already_container,
        ) = {
            let parent = self
                .units
                .get(&parent_id)
                .ok_or(SimCoreError::EntityNotFound(parent_id))?;
            (
                parent.faction_id,
                parent.sidc_2525e.clone(),
                parent.scale_tier,
                parent.position,
                parent.readiness_pct,
                parent.cohesion_pct,
                parent.suppression_pct,
                parent.fuel_burn_kg_per_km_per_hull,
                parent.conserved_mass_snapshot(),
                parent.is_disaggregated_container,
            )
        };

        if already_container {
            return Err(SimCoreError::AlreadyDisaggregated(parent_id));
        }

        if verifier
            .verify_scale_transition_conservation(live_parent_snap, &[plan.parent_snapshot()])
            .is_err()
        {
            return Err(SimCoreError::ScaleConservationMismatch(parent_id));
        }

        let sub_snapshots = plan.sub_snapshots();
        if child_base_entity_id == 0 {
            return Err(SimCoreError::EntityIdCollision(0));
        }
        let mut child_ids = Vec::with_capacity(sub_snapshots.len());
        for idx in 0..sub_snapshots.len() {
            let cid = child_base_entity_id.saturating_add(idx as u64);
            if self.units.contains_key(&cid) {
                return Err(SimCoreError::EntityIdCollision(cid));
            }
            child_ids.push(cid);
        }

        let mut rng = self.rng_hierarchy.stream_for(
            self.tick_index,
            SubsystemRngTag::ScaleDisaggregation as u32,
            parent_id,
        );
        let solver = Wgs84GeodesicSolver;
        let child_positions = disaggregate_positions_around_centroid(
            &solver,
            &mut rng,
            parent_pos,
            sub_snapshots.len(),
            dispersion_radius_m,
        )
        .map_err(|e| SimCoreError::GeodesyFailure(e.to_string()))?;

        let child_tier = match parent_tier {
            SimulationScaleTier::Strategic => SimulationScaleTier::Operational,
            SimulationScaleTier::Operational | SimulationScaleTier::Tactical => {
                SimulationScaleTier::Tactical
            }
        };

        {
            let parent_mut = self
                .units
                .get_mut(&parent_id)
                .expect("verified parent presence");
            parent_mut.is_disaggregated_container = true;
            parent_mut.ordered_speed_mps = 0.0;
            parent_mut.velocity_ecef = EcefVec3::ZERO;
            parent_mut.waypoints.clear();
        }

        for ((&cid, snap), pos) in child_ids
            .iter()
            .zip(sub_snapshots.iter())
            .zip(child_positions)
        {
            let child = UnitEcsComponent {
                entity_id: cid,
                faction_id,
                sidc_2525e: sidc_2525e.clone(),
                scale_tier: child_tier,
                position: pos,
                velocity_ecef: EcefVec3::ZERO,
                readiness_pct,
                cohesion_pct,
                suppression_pct,
                fuel_kg_exact: snap.total_fuel_kg,
                hull_count: snap.hull_count,
                munition_rounds: u32::try_from(snap.total_munition_rounds).unwrap_or(u32::MAX),
                ordered_speed_mps: 0.0,
                fuel_burn_kg_per_km_per_hull: burn_rate,
                parent_formation_id: parent_id,
                is_disaggregated_container: false,
                waypoints: VecDeque::new(),
            };
            self.units.insert(cid, child);
        }

        Ok(child_ids)
    }

    /// Re-aggregates surviving tactical sub-elements back into their parent formation gated by `ValidatedReaggregation`.
    pub fn reaggregate_formation(
        &mut self,
        plan: &ValidatedReaggregation,
    ) -> Result<(), SimCoreError> {
        let parent_id = plan.parent_entity_id();
        let verifier = MorsConservationVerifier;

        let parent_fallback_pos = {
            let parent = self
                .units
                .get(&parent_id)
                .ok_or(SimCoreError::EntityNotFound(parent_id))?;
            if !parent.is_disaggregated_container {
                return Err(SimCoreError::InvalidReaggregationState(parent_id));
            }
            parent.position
        };

        // Ensure every live child belonging to `parent_id` is accounted for in `plan.sub_entity_ids()`.
        let live_children_for_parent: Vec<u64> = self
            .units
            .values()
            .filter(|u| u.parent_formation_id == parent_id)
            .map(|u| u.entity_id)
            .collect();
        if live_children_for_parent.len() != plan.sub_entity_ids().len()
            || !live_children_for_parent
                .iter()
                .all(|cid| plan.sub_entity_ids().contains(cid))
        {
            return Err(SimCoreError::InvalidReaggregationState(parent_id));
        }

        let mut pos_hulls = Vec::with_capacity(plan.sub_entity_ids().len());
        let mut weighted_readiness = 0.0f64;
        let mut weighted_cohesion = 0.0f64;
        let mut weighted_suppression = 0.0f64;
        let mut weight_sum = 0.0f64;

        for (&cid, expected_snap) in plan
            .sub_entity_ids()
            .iter()
            .zip(plan.sub_snapshots().iter())
        {
            let child = self
                .units
                .get(&cid)
                .ok_or(SimCoreError::EntityNotFound(cid))?;
            if child.parent_formation_id != parent_id || child.is_disaggregated_container {
                return Err(SimCoreError::InvalidReaggregationState(parent_id));
            }
            if verifier
                .verify_scale_transition_conservation(
                    child.conserved_mass_snapshot(),
                    &[*expected_snap],
                )
                .is_err()
            {
                return Err(SimCoreError::ScaleConservationMismatch(cid));
            }

            pos_hulls.push((child.position, child.hull_count));
            let w = if plan.reconstituted_parent().hull_count > 0 {
                f64::from(child.hull_count)
            } else {
                1.0
            };
            weighted_readiness += w * f64::from(child.readiness_pct);
            weighted_cohesion += w * f64::from(child.cohesion_pct);
            weighted_suppression += w * f64::from(child.suppression_pct);
            weight_sum += w;
        }

        let new_centroid = hull_weighted_wgs84_centroid(&pos_hulls, parent_fallback_pos)
            .map_err(|e| SimCoreError::GeodesyFailure(e.to_string()))?;

        for &cid in plan.sub_entity_ids() {
            self.units.shift_remove(&cid);
        }

        let reconstituted = plan.reconstituted_parent();
        let parent_mut = self
            .units
            .get_mut(&parent_id)
            .expect("verified parent container presence");
        parent_mut.is_disaggregated_container = false;
        parent_mut.position = new_centroid;
        parent_mut.velocity_ecef = EcefVec3::ZERO;
        parent_mut.ordered_speed_mps = 0.0;
        parent_mut.waypoints.clear();
        parent_mut.hull_count = reconstituted.hull_count;
        parent_mut.munition_rounds =
            u32::try_from(reconstituted.total_munition_rounds).unwrap_or(u32::MAX);
        parent_mut.fuel_kg_exact = reconstituted.total_fuel_kg;
        if weight_sum > 0.0 {
            parent_mut.readiness_pct = ((weighted_readiness / weight_sum) as f32).clamp(0.0, 1.0);
            parent_mut.cohesion_pct = ((weighted_cohesion / weight_sum) as f32).clamp(0.0, 1.0);
            parent_mut.suppression_pct =
                ((weighted_suppression / weight_sum) as f32).clamp(0.0, 1.0);
        }

        Ok(())
    }

    /// Adjudicates an operational-scale force-on-force engagement via deterministic RK4 Lanchester integration.
    pub fn adjudicate_lanchester_engagement(
        &mut self,
        blue_entity_id: u64,
        red_entity_id: u64,
        law: LanchesterLaw,
        blue_attrition_coeff_per_s: f64,
        red_attrition_coeff_per_s: f64,
        duration_s: f64,
    ) -> Result<LanchesterEngagementResult, SimCoreError> {
        let (blue_faction, blue_hulls, blue_cohesion, blue_pos, blue_container) = {
            let b = self
                .units
                .get(&blue_entity_id)
                .ok_or(SimCoreError::EntityNotFound(blue_entity_id))?;
            (
                b.faction_id,
                b.hull_count,
                b.cohesion_pct,
                b.position,
                b.is_disaggregated_container,
            )
        };
        let (red_faction, red_hulls, red_cohesion, red_pos, red_container) = {
            let r = self
                .units
                .get(&red_entity_id)
                .ok_or(SimCoreError::EntityNotFound(red_entity_id))?;
            (
                r.faction_id,
                r.hull_count,
                r.cohesion_pct,
                r.position,
                r.is_disaggregated_container,
            )
        };

        if blue_container {
            return Err(SimCoreError::InactiveDisaggregatedContainer(blue_entity_id));
        }
        if red_container {
            return Err(SimCoreError::InactiveDisaggregatedContainer(red_entity_id));
        }
        if blue_entity_id == red_entity_id || blue_faction == red_faction {
            return Err(SimCoreError::SameFactionEngagement {
                blue_id: blue_entity_id,
                red_id: red_entity_id,
            });
        }

        let result = solve_lanchester_rk4(LanchesterEngagementInput {
            law,
            blue_initial_hulls: blue_hulls,
            red_initial_hulls: red_hulls,
            blue_attrition_coeff_per_s,
            red_attrition_coeff_per_s,
            blue_cohesion_pct: blue_cohesion,
            red_cohesion_pct: red_cohesion,
            duration_s,
        });

        {
            let b_mut = self.units.get_mut(&blue_entity_id).unwrap();
            b_mut.hull_count = result.blue_surviving_hulls;
        }
        {
            let r_mut = self.units.get_mut(&red_entity_id).unwrap();
            r_mut.hull_count = result.red_surviving_hulls;
        }

        self.total_hulls_destroyed = self
            .total_hulls_destroyed
            .saturating_add(result.blue_hulls_lost)
            .saturating_add(result.red_hulls_lost);

        let range_m = Wgs84GeodesicSolver.inverse_geodesic_distance_m(blue_pos, red_pos);
        let law_sku = match law {
            LanchesterLaw::AimedSquare => "LANCHESTER-AIMED-SQUARE",
            LanchesterLaw::AreaLinear => "LANCHESTER-AREA-LINEAR",
        };
        self.telemetry_buffer.push(EngagementTelemetryRecord {
            run_id: self.run_id.clone(),
            tick_index: self.tick_index,
            shooter_entity_id: blue_entity_id,
            target_entity_id: red_entity_id,
            munition_sku_id: law_sku.to_string(),
            geodesic_range_m: range_m,
            hit_probability: if red_hulls > 0 {
                (result.red_hulls_lost as f32) / (red_hulls as f32)
            } else {
                0.0
            },
            kills_inflicted: result.red_hulls_lost,
        });
        self.telemetry_buffer.push(EngagementTelemetryRecord {
            run_id: self.run_id.clone(),
            tick_index: self.tick_index,
            shooter_entity_id: red_entity_id,
            target_entity_id: blue_entity_id,
            munition_sku_id: law_sku.to_string(),
            geodesic_range_m: range_m,
            hit_probability: if blue_hulls > 0 {
                (result.blue_hulls_lost as f32) / (blue_hulls as f32)
            } else {
                0.0
            },
            kills_inflicted: result.blue_hulls_lost,
        });

        Ok(result)
    }

    /// Advances the simulation clock by one canonical tactical tick (`1.0 s`) and returns the SHA-256 state digest.
    pub fn step_tick(&mut self) -> [u8; 32] {
        self.step_tick_with_dt(1.0)
    }

    /// Advances the simulation clock by `dt_seconds`, integrating WGS-84 waypoint kinematics, fuel burn,
    /// and queued Hughes tactical salvos in canonical `IndexMap` / FIFO order.
    pub fn step_tick_with_dt(&mut self, dt_seconds: f64) -> [u8; 32] {
        self.tick_index = self.tick_index.saturating_add(1);
        let safe_dt = if dt_seconds.is_finite() && dt_seconds > 0.0 {
            dt_seconds
        } else {
            1.0
        };
        let solver = Wgs84GeodesicSolver;

        // 1. Geodesic waypoint kinematics + fuel burn integration across active units.
        for unit in self.units.values_mut() {
            if unit.is_disaggregated_container {
                continue;
            }

            let step = advance_geodesic_waypoints(
                &solver,
                KinematicsStepParams {
                    current_pos: unit.position,
                    ordered_speed_mps: unit.ordered_speed_mps,
                    dt_seconds: safe_dt,
                    hull_count: unit.hull_count,
                    available_fuel_kg: unit.fuel_kg(),
                    fuel_burn_kg_per_km_per_hull: unit.fuel_burn_kg_per_km_per_hull,
                },
                &mut unit.waypoints,
            );

            unit.position = step.new_position;
            unit.velocity_ecef = step.velocity_ecef;
            let burned_kg = f64::from(step.fuel_burned_kg).min(unit.fuel_kg_exact);
            unit.fuel_kg_exact -= burned_kg;
            self.total_fuel_burned_kg += burned_kg;

            let recovery = (0.02 * (safe_dt as f32)).clamp(0.0, 1.0);
            unit.suppression_pct = (unit.suppression_pct - recovery).clamp(0.0, 1.0);
        }

        // 2. Deterministic Hughes salvo adjudication for queued fire missions.
        let queued = std::mem::take(&mut self.pending_salvos);
        for salvo in queued {
            let Some((shooter_pos, shooter_readiness, shooter_container)) = self
                .units
                .get(&salvo.shooter_entity_id)
                .map(|u| (u.position, u.readiness_pct, u.is_disaggregated_container))
            else {
                continue;
            };
            let Some((
                target_faction,
                target_pos,
                target_hulls,
                target_suppression,
                target_container,
            )) = self.units.get(&salvo.target_entity_id).map(|u| {
                (
                    u.faction_id,
                    u.position,
                    u.hull_count,
                    u.suppression_pct,
                    u.is_disaggregated_container,
                )
            })
            else {
                continue;
            };

            if shooter_container || target_container || salvo.shooter_faction_id == target_faction {
                continue;
            }

            let mut weapon = self
                .weapon_profiles
                .get(&salvo.munition_sku_id)
                .cloned()
                .unwrap_or_else(|| SalvoWeaponProfile {
                    munition_sku_id: salvo.munition_sku_id.clone(),
                    max_range_m: salvo.max_range_m,
                    ..SalvoWeaponProfile::default()
                });
            weapon.max_range_m = weapon.max_range_m.min(salvo.max_range_m);

            let mut rng = self.rng_hierarchy.stream_for(
                self.tick_index,
                SubsystemRngTag::SalvoAdjudication as u32,
                salvo.shooter_entity_id,
            );
            let outcome = resolve_tactical_salvo(
                &solver,
                &mut rng,
                SalvoEngagementContext {
                    shooter_pos,
                    shooter_readiness_pct: shooter_readiness,
                    target_pos,
                    target_hulls,
                    target_suppression_pct: target_suppression,
                    salvo_fired: salvo.salvo_count,
                },
                &weapon,
            );

            let kills = outcome.kills_inflicted.min(target_hulls);
            if let Some(target_mut) = self.units.get_mut(&salvo.target_entity_id) {
                target_mut.hull_count -= kills;
                target_mut.suppression_pct =
                    (target_mut.suppression_pct + outcome.suppression_delta).clamp(0.0, 1.0);
                if target_hulls > 0 && kills > 0 {
                    let loss_ratio = (kills as f32) / (target_hulls as f32);
                    target_mut.cohesion_pct =
                        (target_mut.cohesion_pct * (1.0 - 0.5 * loss_ratio)).clamp(0.05, 1.0);
                }
            }
            self.total_hulls_destroyed = self.total_hulls_destroyed.saturating_add(kills);

            self.telemetry_buffer.push(EngagementTelemetryRecord {
                run_id: self.run_id.clone(),
                tick_index: self.tick_index,
                shooter_entity_id: salvo.shooter_entity_id,
                target_entity_id: salvo.target_entity_id,
                munition_sku_id: salvo.munition_sku_id,
                geodesic_range_m: outcome.geodesic_range_m,
                hit_probability: outcome.effective_hit_probability,
                kills_inflicted: kills,
            });
        }

        self.compute_state_sha256()
    }

    /// Computes a canonical SHA-256 digest over the ordered `IndexMap` unit table and tick index.
    pub fn compute_state_sha256(&self) -> [u8; 32] {
        let mut hasher = Sha256::new();
        hasher.update(self.run_id.as_bytes());
        hasher.update(self.tick_index.to_le_bytes());
        for (entity_id, unit) in &self.units {
            let tier_byte: u8 = match unit.scale_tier {
                SimulationScaleTier::Tactical => 0,
                SimulationScaleTier::Operational => 1,
                SimulationScaleTier::Strategic => 2,
            };
            hasher.update(entity_id.to_le_bytes());
            hasher.update(unit.faction_id.to_le_bytes());
            hasher.update(unit.sidc_2525e.as_bytes());
            hasher.update([tier_byte, u8::from(unit.is_disaggregated_container)]);
            hasher.update(unit.parent_formation_id.to_le_bytes());
            hasher.update(canonical_f64_bits(unit.position.lat_deg));
            hasher.update(canonical_f64_bits(unit.position.lon_deg));
            hasher.update(canonical_f64_bits(unit.position.alt_m));
            hasher.update(canonical_f64_bits(unit.velocity_ecef.x_m));
            hasher.update(canonical_f64_bits(unit.velocity_ecef.y_m));
            hasher.update(canonical_f64_bits(unit.velocity_ecef.z_m));
            hasher.update(canonical_f32_bits(unit.readiness_pct));
            hasher.update(canonical_f32_bits(unit.cohesion_pct));
            hasher.update(canonical_f32_bits(unit.suppression_pct));
            hasher.update(canonical_f64_bits(unit.fuel_kg_exact));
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
    fn register_provenance(&mut self, record: &DatasetProvenanceRecord)
        -> Result<(), SimCoreError>;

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
