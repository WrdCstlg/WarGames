#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Ring 1A Invariant Gate (`sim-invariants`).
//! Enforces physical kinematics, C-BML schema validity, and MORS conservation laws.
//! Only `OrderValidator` inside this crate can mint a `ValidatedOrder` capability token.

use polemos_schemas::{
    validate_cbml_order_json, CbmlGeoCoord, CbmlOrderEnvelope, CbmlOrderPayload,
    SchemaValidationError,
};
use serde::{Deserialize, Serialize};
use sim_geodesy::{GeodesyError, Wgs84Coord};
use thiserror::Error;

/// Private ZST sealing `ValidatedOrder` so external crates cannot forge the capability token.
#[derive(Debug, Clone, PartialEq, Eq)]
struct SealedCapabilityToken(());

/// Sealed capability token proving a command order has passed Ring 1A invariant validation.
/// `sim-core` requires `&ValidatedOrder` (or `ValidatedOrder`) to enqueue or apply state transitions.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedOrder {
    envelope: CbmlOrderEnvelope,
    _seal: SealedCapabilityToken,
}

impl ValidatedOrder {
    /// Read-only accessor to the validated C-BML order envelope.
    pub fn envelope(&self) -> &CbmlOrderEnvelope {
        &self.envelope
    }

    /// Consumes the token and returns the inner validated envelope.
    pub fn into_envelope(self) -> CbmlOrderEnvelope {
        self.envelope
    }
}

/// Errors returned when an order or scale transition violates physical or MORS invariants.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum InvariantError {
    #[error("schema validation failed: {0}")]
    Schema(#[from] SchemaValidationError),
    #[error("geodesy bounds violation: {0}")]
    Geodesy(#[from] GeodesyError),
    #[error("order_id and issuer_id must be non-empty")]
    EmptyIdentity,
    #[error("faction_id must be non-zero")]
    InvalidFactionId,
    #[error("target_unit_ids must be non-empty and contain only non-zero entity IDs")]
    InvalidTargetUnits,
    #[error("kinematic speed_limit_mps {0} must be finite and in (0.0, 10000.0]")]
    InvalidSpeedLimit(f32),
    #[error("move or strike order must contain at least one waypoint")]
    EmptyWaypoints,
    #[error("salvo_count must be > 0 for active engagement or strike orders")]
    ZeroSalvoCount,
    #[error("target_track_or_node_id must be non-zero")]
    InvalidTargetTrackId,
    #[error("munition_sku_id or factory_id must be non-empty")]
    EmptySkuOrFactory,
    #[error("resupply quantity_kg {0} must be finite and > 0.0")]
    InvalidSupplyQuantity(f32),
    #[error("production_qty must be > 0 and priority_rank in [1, 100]")]
    InvalidIndustrialAllocation,
    #[error(
        "MORS hull conservation violated: parent={parent_hulls}, sum_children={children_hulls}"
    )]
    HullConservationViolation {
        parent_hulls: u32,
        children_hulls: u32,
    },
    #[error("MORS munition conservation violated: parent={parent_rounds}, sum_children={children_rounds}")]
    MunitionConservationViolation {
        parent_rounds: u64,
        children_rounds: u64,
    },
    #[error("MORS fuel conservation violated: parent={parent_fuel_kg} kg, sum_children={children_fuel_kg} kg")]
    FuelConservationViolation {
        parent_fuel_kg: f64,
        children_fuel_kg: f64,
    },
    #[error("invalid parent formation entity_id (must be non-zero)")]
    InvalidParentEntityId,
    #[error("invalid disaggregation sub_count {sub_count} for parent_hulls {parent_hulls}")]
    InvalidSubElementCount { sub_count: usize, parent_hulls: u32 },
    #[error(
        "re-aggregation requires non-empty unique non-zero child entity IDs matching snapshots"
    )]
    InvalidReaggregationMembership,
}

fn validate_coords(coords: &[CbmlGeoCoord]) -> Result<(), InvariantError> {
    if coords.is_empty() {
        return Err(InvariantError::EmptyWaypoints);
    }
    for c in coords {
        Wgs84Coord::new(c.lat_deg, c.lon_deg, c.alt_m)?;
    }
    Ok(())
}

/// Deterministic order validator gating all AI and human C2 inputs before `sim-core`.
#[derive(Debug, Default, Clone, Copy)]
pub struct OrderValidator;

impl OrderValidator {
    /// Validates raw JSON against `cbml_order.schema.json` and physical invariants, minting a `ValidatedOrder`.
    pub fn validate_json(raw_json: &str) -> Result<ValidatedOrder, InvariantError> {
        let envelope = validate_cbml_order_json(raw_json)?;
        Self::validate(envelope)
    }

    /// Validates a deserialized `CbmlOrderEnvelope` against physical invariants, minting a `ValidatedOrder`.
    pub fn validate(envelope: CbmlOrderEnvelope) -> Result<ValidatedOrder, InvariantError> {
        if envelope.order_id.trim().is_empty() || envelope.issuer_id.trim().is_empty() {
            return Err(InvariantError::EmptyIdentity);
        }
        if envelope.faction_id == 0 {
            return Err(InvariantError::InvalidFactionId);
        }
        if envelope.target_unit_ids.is_empty() || envelope.target_unit_ids.contains(&0) {
            return Err(InvariantError::InvalidTargetUnits);
        }
        if envelope.payload_type != envelope.payload.kind_name() {
            return Err(InvariantError::Schema(
                SchemaValidationError::PayloadKindMismatch {
                    expected: envelope.payload_type,
                    actual: envelope.payload.kind_name().to_string(),
                },
            ));
        }

        match &envelope.payload {
            CbmlOrderPayload::MoveOrder {
                waypoints,
                speed_limit_mps,
                ..
            } => {
                validate_coords(waypoints)?;
                if !speed_limit_mps.is_finite()
                    || *speed_limit_mps <= 0.0
                    || *speed_limit_mps > 10_000.0
                {
                    return Err(InvariantError::InvalidSpeedLimit(*speed_limit_mps));
                }
            }
            CbmlOrderPayload::EngageOrder {
                target_track_or_node_id,
                munition_sku_id,
                salvo_count,
                max_range_m,
            } => {
                if *target_track_or_node_id == 0 {
                    return Err(InvariantError::InvalidTargetTrackId);
                }
                if munition_sku_id.trim().is_empty() {
                    return Err(InvariantError::EmptySkuOrFactory);
                }
                if *salvo_count == 0 || *salvo_count > 10_000 {
                    return Err(InvariantError::ZeroSalvoCount);
                }
                if !max_range_m.is_finite() || *max_range_m <= 0.0 {
                    return Err(InvariantError::InvalidSpeedLimit(*max_range_m));
                }
            }
            CbmlOrderPayload::StrikePackageOrder {
                target_track_or_node_id,
                munition_sku_id,
                salvo_count,
                ingress_waypoints,
                egress_waypoints,
                ..
            } => {
                if *target_track_or_node_id == 0 {
                    return Err(InvariantError::InvalidTargetTrackId);
                }
                if munition_sku_id.trim().is_empty() {
                    return Err(InvariantError::EmptySkuOrFactory);
                }
                if *salvo_count == 0 || *salvo_count > 10_000 {
                    return Err(InvariantError::ZeroSalvoCount);
                }
                validate_coords(ingress_waypoints)?;
                validate_coords(egress_waypoints)?;
            }
            CbmlOrderPayload::ResupplyOrder {
                source_node_id,
                receiving_unit_id,
                quantity_kg,
                speed_limit_mps,
                ..
            } => {
                if *source_node_id == 0 || *receiving_unit_id == 0 {
                    return Err(InvariantError::InvalidTargetTrackId);
                }
                if !quantity_kg.is_finite() || *quantity_kg <= 0.0 {
                    return Err(InvariantError::InvalidSupplyQuantity(*quantity_kg));
                }
                if !speed_limit_mps.is_finite()
                    || *speed_limit_mps <= 0.0
                    || *speed_limit_mps > 10_000.0
                {
                    return Err(InvariantError::InvalidSpeedLimit(*speed_limit_mps));
                }
            }
            CbmlOrderPayload::IndustrialAllocationOrder {
                factory_id,
                munition_sku_id,
                production_qty,
                priority_rank,
            } => {
                if factory_id.trim().is_empty() || munition_sku_id.trim().is_empty() {
                    return Err(InvariantError::EmptySkuOrFactory);
                }
                if *production_qty == 0 || *priority_rank == 0 || *priority_rank > 100 {
                    return Err(InvariantError::InvalidIndustrialAllocation);
                }
            }
            CbmlOrderPayload::ROEChangeOrder {
                max_collateral_tier,
                ..
            } => {
                if *max_collateral_tier > 5 {
                    return Err(InvariantError::InvalidIndustrialAllocation);
                }
            }
            CbmlOrderPayload::ScaleTransitionOrder {
                formation_entity_id,
                preserve_hull_count,
                preserve_fuel_kg,
                ..
            } => {
                if *formation_entity_id == 0 || *preserve_hull_count == 0 {
                    return Err(InvariantError::InvalidTargetTrackId);
                }
                if !preserve_fuel_kg.is_finite() || *preserve_fuel_kg < 0.0 {
                    return Err(InvariantError::InvalidSupplyQuantity(*preserve_fuel_kg));
                }
            }
        }

        Ok(ValidatedOrder {
            envelope,
            _seal: SealedCapabilityToken(()),
        })
    }
}

/// Snapshot of a unit or formation's conserved combat mass for MORS disaggregation/re-aggregation checks.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ConservedMassSnapshot {
    pub hull_count: u32,
    pub total_munition_rounds: u64,
    pub total_fuel_kg: f64,
}

/// MORS conservation gate verifying that disaggregation and re-aggregation neither create nor destroy combat mass.
pub trait ConservationGate {
    fn verify_scale_transition_conservation(
        &self,
        aggregate: ConservedMassSnapshot,
        sub_elements: &[ConservedMassSnapshot],
    ) -> Result<(), InvariantError>;
}

/// Default deterministic MORS conservation verifier.
#[derive(Debug, Default, Clone, Copy)]
pub struct MorsConservationVerifier;

impl ConservationGate for MorsConservationVerifier {
    fn verify_scale_transition_conservation(
        &self,
        aggregate: ConservedMassSnapshot,
        sub_elements: &[ConservedMassSnapshot],
    ) -> Result<(), InvariantError> {
        let sum_hulls: u32 = sub_elements.iter().map(|s| s.hull_count).sum();
        if sum_hulls != aggregate.hull_count {
            return Err(InvariantError::HullConservationViolation {
                parent_hulls: aggregate.hull_count,
                children_hulls: sum_hulls,
            });
        }

        let sum_rounds: u64 = sub_elements.iter().map(|s| s.total_munition_rounds).sum();
        if sum_rounds != aggregate.total_munition_rounds {
            return Err(InvariantError::MunitionConservationViolation {
                parent_rounds: aggregate.total_munition_rounds,
                children_rounds: sum_rounds,
            });
        }

        let sum_fuel: f64 = sub_elements.iter().map(|s| s.total_fuel_kg).sum();
        if (sum_fuel - aggregate.total_fuel_kg).abs() > 1e-4 {
            return Err(InvariantError::FuelConservationViolation {
                parent_fuel_kg: aggregate.total_fuel_kg,
                children_fuel_kg: sum_fuel,
            });
        }

        Ok(())
    }
}

/// Sealed capability token proving a formation disaggregation plan conserves hulls, munitions, and fuel.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedDisaggregation {
    parent_entity_id: u64,
    parent_snapshot: ConservedMassSnapshot,
    sub_snapshots: Vec<ConservedMassSnapshot>,
    _seal: SealedCapabilityToken,
}

impl ValidatedDisaggregation {
    pub const fn parent_entity_id(&self) -> u64 {
        self.parent_entity_id
    }

    pub const fn parent_snapshot(&self) -> ConservedMassSnapshot {
        self.parent_snapshot
    }

    pub fn sub_snapshots(&self) -> &[ConservedMassSnapshot] {
        &self.sub_snapshots
    }
}

/// Sealed capability token proving a formation re-aggregation plan conserves surviving hulls, munitions, and fuel.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedReaggregation {
    parent_entity_id: u64,
    sub_entity_ids: Vec<u64>,
    sub_snapshots: Vec<ConservedMassSnapshot>,
    reconstituted_parent: ConservedMassSnapshot,
    _seal: SealedCapabilityToken,
}

impl ValidatedReaggregation {
    pub const fn parent_entity_id(&self) -> u64 {
        self.parent_entity_id
    }

    pub fn sub_entity_ids(&self) -> &[u64] {
        &self.sub_entity_ids
    }

    pub fn sub_snapshots(&self) -> &[ConservedMassSnapshot] {
        &self.sub_snapshots
    }

    pub const fn reconstituted_parent(&self) -> ConservedMassSnapshot {
        self.reconstituted_parent
    }
}

impl MorsConservationVerifier {
    /// Partitions a parent formation's conserved mass across `sub_count` sub-elements using
    /// deterministic canonical remainder distribution and mints a sealed `ValidatedDisaggregation`.
    pub fn plan_equal_disaggregation(
        &self,
        parent_entity_id: u64,
        parent: ConservedMassSnapshot,
        sub_count: usize,
    ) -> Result<ValidatedDisaggregation, InvariantError> {
        if parent_entity_id == 0 {
            return Err(InvariantError::InvalidParentEntityId);
        }
        if sub_count == 0
            || sub_count > 64
            || parent.hull_count < sub_count as u32
            || !parent.total_fuel_kg.is_finite()
            || parent.total_fuel_kg < 0.0
        {
            return Err(InvariantError::InvalidSubElementCount {
                sub_count,
                parent_hulls: parent.hull_count,
            });
        }

        let n_u32 = sub_count as u32;
        let base_hulls = parent.hull_count / n_u32;
        let rem_hulls = (parent.hull_count % n_u32) as usize;

        let mut hulls_vec = Vec::with_capacity(sub_count);
        for idx in 0..sub_count {
            let h = base_hulls + u32::from(idx < rem_hulls);
            hulls_vec.push(h);
        }

        let mut rounds_vec = Vec::with_capacity(sub_count);
        let parent_hulls_u128 = u128::from(parent.hull_count);
        let parent_rounds_u128 = u128::from(parent.total_munition_rounds);
        let mut allocated_rounds = 0u64;
        for &hulls_i in &hulls_vec {
            let floor_share =
                ((parent_rounds_u128 * u128::from(hulls_i)) / parent_hulls_u128) as u64;
            allocated_rounds = allocated_rounds.saturating_add(floor_share);
            rounds_vec.push(floor_share);
        }
        let rem_rounds = parent
            .total_munition_rounds
            .saturating_sub(allocated_rounds) as usize;
        for rounds_slot in rounds_vec.iter_mut().take(rem_rounds) {
            *rounds_slot += 1;
        }

        let mut sub_snapshots = Vec::with_capacity(sub_count);
        let mut allocated_fuel = 0.0f64;
        for (idx, (&hulls_i, &rounds_i)) in hulls_vec.iter().zip(rounds_vec.iter()).enumerate() {
            let fuel_i = if idx + 1 == sub_count {
                (parent.total_fuel_kg - allocated_fuel).max(0.0)
            } else {
                let share =
                    parent.total_fuel_kg * (f64::from(hulls_i) / f64::from(parent.hull_count));
                allocated_fuel += share;
                share
            };
            sub_snapshots.push(ConservedMassSnapshot {
                hull_count: hulls_i,
                total_munition_rounds: rounds_i,
                total_fuel_kg: fuel_i,
            });
        }

        self.verify_scale_transition_conservation(parent, &sub_snapshots)?;
        Ok(ValidatedDisaggregation {
            parent_entity_id,
            parent_snapshot: parent,
            sub_snapshots,
            _seal: SealedCapabilityToken(()),
        })
    }

    /// Validates a caller-supplied custom disaggregation vector and mints a sealed `ValidatedDisaggregation`.
    pub fn validate_custom_disaggregation(
        &self,
        parent_entity_id: u64,
        parent: ConservedMassSnapshot,
        sub_snapshots: Vec<ConservedMassSnapshot>,
    ) -> Result<ValidatedDisaggregation, InvariantError> {
        if parent_entity_id == 0 {
            return Err(InvariantError::InvalidParentEntityId);
        }
        if sub_snapshots.is_empty()
            || sub_snapshots
                .iter()
                .any(|s| s.hull_count == 0 || !s.total_fuel_kg.is_finite() || s.total_fuel_kg < 0.0)
        {
            return Err(InvariantError::InvalidSubElementCount {
                sub_count: sub_snapshots.len(),
                parent_hulls: parent.hull_count,
            });
        }
        self.verify_scale_transition_conservation(parent, &sub_snapshots)?;
        Ok(ValidatedDisaggregation {
            parent_entity_id,
            parent_snapshot: parent,
            sub_snapshots,
            _seal: SealedCapabilityToken(()),
        })
    }

    /// Sums surviving sub-elements back into their parent formation and mints a sealed `ValidatedReaggregation`.
    pub fn plan_reaggregation(
        &self,
        parent_entity_id: u64,
        sub_entity_ids: Vec<u64>,
        sub_snapshots: Vec<ConservedMassSnapshot>,
    ) -> Result<ValidatedReaggregation, InvariantError> {
        if parent_entity_id == 0 {
            return Err(InvariantError::InvalidParentEntityId);
        }
        if sub_entity_ids.is_empty()
            || sub_entity_ids.len() != sub_snapshots.len()
            || sub_entity_ids.contains(&0)
        {
            return Err(InvariantError::InvalidReaggregationMembership);
        }
        for i in 0..sub_entity_ids.len() {
            for j in (i + 1)..sub_entity_ids.len() {
                if sub_entity_ids[i] == sub_entity_ids[j] {
                    return Err(InvariantError::InvalidReaggregationMembership);
                }
            }
        }
        if sub_snapshots
            .iter()
            .any(|s| !s.total_fuel_kg.is_finite() || s.total_fuel_kg < 0.0)
        {
            return Err(InvariantError::InvalidReaggregationMembership);
        }

        let mut total_hulls = 0u32;
        let mut total_rounds = 0u64;
        let mut total_fuel = 0.0f64;
        for snap in &sub_snapshots {
            total_hulls = total_hulls.saturating_add(snap.hull_count);
            total_rounds = total_rounds.saturating_add(snap.total_munition_rounds);
            total_fuel += snap.total_fuel_kg;
        }

        let reconstituted_parent = ConservedMassSnapshot {
            hull_count: total_hulls,
            total_munition_rounds: total_rounds,
            total_fuel_kg: total_fuel,
        };
        self.verify_scale_transition_conservation(reconstituted_parent, &sub_snapshots)?;

        Ok(ValidatedReaggregation {
            parent_entity_id,
            sub_entity_ids,
            sub_snapshots,
            reconstituted_parent,
            _seal: SealedCapabilityToken(()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odd_munition_and_hull_counts_partition_and_reaggregate_with_zero_mass_loss() {
        let verifier = MorsConservationVerifier;
        let battalion = ConservedMassSnapshot {
            hull_count: 45,
            total_munition_rounds: 1_765,
            total_fuel_kg: 55_123.75,
        };

        let disagg = verifier
            .plan_equal_disaggregation(500, battalion, 4)
            .expect("exact remainder-preserving disaggregation");
        assert_eq!(disagg.sub_snapshots().len(), 4);
        assert_eq!(
            disagg
                .sub_snapshots()
                .iter()
                .map(|s| s.hull_count)
                .collect::<Vec<_>>(),
            vec![12, 11, 11, 11]
        );
        assert_eq!(
            disagg
                .sub_snapshots()
                .iter()
                .map(|s| s.total_munition_rounds)
                .sum::<u64>(),
            1_765
        );

        let reagg = verifier
            .plan_reaggregation(
                500,
                vec![5001, 5002, 5003, 5004],
                disagg.sub_snapshots().to_vec(),
            )
            .expect("exact re-aggregation");
        assert_eq!(reagg.reconstituted_parent().hull_count, 45);
        assert_eq!(reagg.reconstituted_parent().total_munition_rounds, 1_765);
        assert!((reagg.reconstituted_parent().total_fuel_kg - 55_123.75).abs() < 1e-9);
    }

    #[test]
    fn rejects_invalid_or_duplicate_reaggregation_and_forged_mass_leak() {
        let verifier = MorsConservationVerifier;
        let parent = ConservedMassSnapshot {
            hull_count: 12,
            total_munition_rounds: 300,
            total_fuel_kg: 4_000.0,
        };

        // Custom disaggregation that drops 1 hull must fail
        let leaked = vec![
            ConservedMassSnapshot {
                hull_count: 6,
                total_munition_rounds: 150,
                total_fuel_kg: 2_000.0,
            },
            ConservedMassSnapshot {
                hull_count: 5,
                total_munition_rounds: 150,
                total_fuel_kg: 2_000.0,
            },
        ];
        assert!(matches!(
            verifier.validate_custom_disaggregation(10, parent, leaked),
            Err(InvariantError::HullConservationViolation {
                parent_hulls: 12,
                children_hulls: 11
            })
        ));

        // Duplicate child IDs in reaggregation must fail
        let valid_children = vec![
            ConservedMassSnapshot {
                hull_count: 6,
                total_munition_rounds: 150,
                total_fuel_kg: 2_000.0,
            },
            ConservedMassSnapshot {
                hull_count: 6,
                total_munition_rounds: 150,
                total_fuel_kg: 2_000.0,
            },
        ];
        assert!(matches!(
            verifier.plan_reaggregation(10, vec![101, 101], valid_children),
            Err(InvariantError::InvalidReaggregationMembership)
        ));
    }
}
