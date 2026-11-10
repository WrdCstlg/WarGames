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
    #[error("MORS hull conservation violated: parent={parent_hulls}, sum_children={children_hulls}")]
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
        if envelope.target_unit_ids.is_empty()
            || envelope.target_unit_ids.iter().any(|&id| id == 0)
        {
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
