//! Deterministic Hierarchical Task Network (HTN) C-BML Doctrine Planner (`Ring 2`).
//! Synthesizes canonical JSON conforming to `CBML_ORDER_SCHEMA_JSON` and immediately gates
//! every candidate order through `sim_invariants::OrderValidator::validate_json` to return
//! sealed `ValidatedOrder` capability tokens without mutating `sim-core` state directly.

pub use crate::DoctrineOrderContext;
use crate::{CommandAiError, ConstrainedC2Agent};
use polemos_schemas::{CbmlGeoCoord, CbmlOrderEnvelope, CbmlOrderPayload, SchemaValidationError};
use serde::{Deserialize, Serialize};
use sim_invariants::{InvariantError, ValidatedOrder};
use std::collections::BTreeMap;

/// Tactical and operational doctrine directives decomposed into C-BML order payloads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DoctrineDirective {
    /// Maneuver along validated WGS-84 ellipsoid waypoints within a domain speed ceiling.
    Maneuver {
        waypoints: Vec<CbmlGeoCoord>,
        speed_limit_mps: f32,
        domain: String,
    },
    /// Fires salvo engagement with bounded salvo count and canonical munition SKU.
    FiresSalvo {
        target_track_or_node_id: u64,
        munition_sku_id: String,
        salvo_count: u32,
        max_range_m: f32,
    },
    /// Logistics resupply dispatch from a sustainment node to a receiving combat unit.
    LogisticsResupply {
        source_node_id: u64,
        receiving_unit_id: u64,
        supply_class: String,
        quantity_kg: f32,
        speed_limit_mps: f32,
    },
    /// Defensive hold posture setting weapons-tight ROE and optional point-defense intercept.
    Hold {
        max_collateral_tier: u8,
        auto_intercept_salvos: bool,
    },
}

impl DoctrineDirective {
    fn to_cbml_payload(&self) -> CbmlOrderPayload {
        match self {
            Self::Maneuver {
                waypoints,
                speed_limit_mps,
                domain,
            } => CbmlOrderPayload::MoveOrder {
                waypoints: waypoints.clone(),
                speed_limit_mps: *speed_limit_mps,
                domain: domain.clone(),
            },
            Self::FiresSalvo {
                target_track_or_node_id,
                munition_sku_id,
                salvo_count,
                max_range_m,
            } => CbmlOrderPayload::EngageOrder {
                target_track_or_node_id: *target_track_or_node_id,
                munition_sku_id: munition_sku_id.clone(),
                salvo_count: *salvo_count,
                max_range_m: *max_range_m,
            },
            Self::LogisticsResupply {
                source_node_id,
                receiving_unit_id,
                supply_class,
                quantity_kg,
                speed_limit_mps,
            } => CbmlOrderPayload::ResupplyOrder {
                source_node_id: *source_node_id,
                receiving_unit_id: *receiving_unit_id,
                supply_class: supply_class.clone(),
                quantity_kg: *quantity_kg,
                speed_limit_mps: *speed_limit_mps,
            },
            Self::Hold {
                max_collateral_tier,
                auto_intercept_salvos,
            } => CbmlOrderPayload::ROEChangeOrder {
                weapons_free: false,
                max_collateral_tier: *max_collateral_tier,
                auto_intercept_salvos: *auto_intercept_salvos,
            },
        }
    }
}

/// Hierarchical Task Network (HTN) task node supporting primitive and compound objectives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum HtnTask {
    Primitive(DoctrineDirective),
    AdvanceAndEngage {
        waypoints: Vec<CbmlGeoCoord>,
        speed_limit_mps: f32,
        domain: String,
        target_track_or_node_id: u64,
        munition_sku_id: String,
        desired_salvo_count: u32,
        doctrine_salvo_cap: u32,
        available_magazine_rounds: u32,
        max_range_m: f32,
    },
    ResupplyAndHold {
        source_node_id: u64,
        receiving_unit_id: u64,
        supply_class: String,
        quantity_kg: f32,
        speed_limit_mps: f32,
        max_collateral_tier: u8,
        auto_intercept_salvos: bool,
    },
}

/// Deterministic HTN doctrine planner backed by ordered `BTreeMap` munition salvo ceilings.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct HtnDoctrinePlanner {
    sku_salvo_ceilings: BTreeMap<String, u32>,
}

impl ConstrainedC2Agent for HtnDoctrinePlanner {}

impl HtnDoctrinePlanner {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a deterministic per-SKU salvo ceiling enforced before C-BML validation.
    pub fn with_sku_salvo_ceiling(mut self, sku: impl Into<String>, ceiling: u32) -> Self {
        self.sku_salvo_ceilings.insert(sku.into(), ceiling);
        self
    }

    pub fn sku_salvo_ceilings(&self) -> &BTreeMap<String, u32> {
        &self.sku_salvo_ceilings
    }

    /// Decomposes an `HtnTask` into an ordered sequence of primitive `DoctrineDirective` steps.
    pub fn decompose_task(&self, task: &HtnTask) -> Vec<DoctrineDirective> {
        match task {
            HtnTask::Primitive(d) => vec![d.clone()],
            HtnTask::AdvanceAndEngage {
                waypoints,
                speed_limit_mps,
                domain,
                target_track_or_node_id,
                munition_sku_id,
                desired_salvo_count,
                doctrine_salvo_cap,
                available_magazine_rounds,
                max_range_m,
            } => {
                let mut salvo_count = (*desired_salvo_count)
                    .min(*doctrine_salvo_cap)
                    .min(*available_magazine_rounds);
                if let Some(&cap) = self.sku_salvo_ceilings.get(munition_sku_id) {
                    salvo_count = salvo_count.min(cap);
                }
                vec![
                    DoctrineDirective::Maneuver {
                        waypoints: waypoints.clone(),
                        speed_limit_mps: *speed_limit_mps,
                        domain: domain.clone(),
                    },
                    DoctrineDirective::FiresSalvo {
                        target_track_or_node_id: *target_track_or_node_id,
                        munition_sku_id: munition_sku_id.clone(),
                        salvo_count,
                        max_range_m: *max_range_m,
                    },
                ]
            }
            HtnTask::ResupplyAndHold {
                source_node_id,
                receiving_unit_id,
                supply_class,
                quantity_kg,
                speed_limit_mps,
                max_collateral_tier,
                auto_intercept_salvos,
            } => vec![
                DoctrineDirective::LogisticsResupply {
                    source_node_id: *source_node_id,
                    receiving_unit_id: *receiving_unit_id,
                    supply_class: supply_class.clone(),
                    quantity_kg: *quantity_kg,
                    speed_limit_mps: *speed_limit_mps,
                },
                DoctrineDirective::Hold {
                    max_collateral_tier: *max_collateral_tier,
                    auto_intercept_salvos: *auto_intercept_salvos,
                },
            ],
        }
    }

    /// Synthesizes canonical C-BML JSON conforming to `CBML_ORDER_SCHEMA_JSON` field layout.
    pub fn synthesize_cbml_json(
        &self,
        ctx: &DoctrineOrderContext,
        directive: &DoctrineDirective,
    ) -> Result<String, CommandAiError> {
        if let DoctrineDirective::FiresSalvo {
            munition_sku_id,
            salvo_count,
            ..
        } = directive
        {
            if let Some(&ceiling) = self.sku_salvo_ceilings.get(munition_sku_id) {
                if *salvo_count > ceiling {
                    let msg = format!("salvo_count {salvo_count} exceeds SKU ceiling {ceiling}");
                    return Err(CommandAiError::InvariantRejection(InvariantError::Schema(
                        SchemaValidationError::SchemaViolation(msg),
                    )));
                }
            }
        }
        let payload = directive.to_cbml_payload();
        let envelope = CbmlOrderEnvelope {
            order_id: ctx.order_id.clone(),
            issuer_id: ctx.issuer_id.clone(),
            faction_id: ctx.faction_id,
            target_unit_ids: ctx.target_unit_ids.clone(),
            issued_tick: ctx.issued_tick,
            c2_channel: ctx.c2_channel.clone(),
            payload_type: payload.kind_name().to_string(),
            payload,
        };
        serde_json::to_string(&envelope).map_err(|e| {
            CommandAiError::InvariantRejection(InvariantError::Schema(
                SchemaValidationError::InvalidJsonSyntax(e.to_string()),
            ))
        })
    }

    /// Synthesizes canonical JSON for `directive` and gates it through `OrderValidator::validate_json`.
    pub fn plan_directive(
        &self,
        ctx: &DoctrineOrderContext,
        directive: &DoctrineDirective,
    ) -> Result<ValidatedOrder, CommandAiError> {
        let raw_json = self.synthesize_cbml_json(ctx, directive)?;
        self.decode_and_validate_order(&raw_json)
    }

    /// Decomposes an ordered HTN task network and validates every primitive step fail-closed.
    pub fn plan_task_network(
        &self,
        base_ctx: &DoctrineOrderContext,
        tasks: &[HtnTask],
    ) -> Result<Vec<ValidatedOrder>, CommandAiError> {
        if tasks.is_empty() {
            return Err(CommandAiError::InvariantRejection(InvariantError::Schema(
                SchemaValidationError::SchemaViolation("empty HTN task network".to_string()),
            )));
        }
        let primitives: Vec<DoctrineDirective> =
            tasks.iter().flat_map(|t| self.decompose_task(t)).collect();
        let single = primitives.len() == 1;
        let mut validated = Vec::with_capacity(primitives.len());
        for (idx, directive) in primitives.iter().enumerate() {
            let order_id = if single || base_ctx.order_id.trim().is_empty() {
                base_ctx.order_id.clone()
            } else {
                format!("{}-S{:02}", base_ctx.order_id, idx + 1)
            };
            let step_ctx = DoctrineOrderContext {
                order_id,
                ..base_ctx.clone()
            };
            validated.push(self.plan_directive(&step_ctx, directive)?);
        }
        Ok(validated)
    }

    /// Synthesizes a complete doctrinal C2 turn of `ValidatedOrder` actions for one faction (`D-035`).
    pub fn plan_faction_turn(
        &self,
        own_units: &[crate::OwnFormationSnapshot],
        enemy_contacts: &[crate::ObservedEnemyContact],
        ctx: &crate::OperationalDoctrineContext,
        issued_tick: u64,
    ) -> (
        crate::OperationalDoctrineKind,
        crate::CampaignPhaseKind,
        Vec<crate::PlannedUnitAction>,
    ) {
        crate::role_tactics::plan_doctrinal_faction_actions(
            self,
            own_units,
            enemy_contacts,
            ctx,
            issued_tick,
        )
    }
}
