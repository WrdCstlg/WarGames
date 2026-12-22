#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Ring 2 Command AI & C2 Adapter (`sim-ai-c2`).
//! Defines the `ConstrainedC2Agent` boundary behind `cbml_order.schema.json` and
//! `sim_invariants::OrderValidator` so candidate order JSON cannot mutate `sim-core` state directly.
//! Only deterministic HTN adapters exist today; no LLM adapter is implemented yet.

pub mod doctrine;
pub mod planner;
pub mod role_tactics;
mod role_tactics_maritime;
mod role_tactics_surface;
pub mod tactical_helpers;

pub use doctrine::{
    classify_operational_doctrine, compute_formation_power_index,
    compute_observed_contact_power_index, CampaignPhaseKind, ObservedEnemyContact,
    OperationalDoctrineContext, OperationalDoctrineKind, OwnFormationSnapshot,
};
pub use planner::{DoctrineDirective, HtnDoctrinePlanner, HtnTask};
pub use role_tactics::plan_doctrinal_faction_actions;
pub use tactical_helpers::PlannedUnitAction;

use polemos_schemas::CBML_ORDER_SCHEMA_JSON;
use serde::{Deserialize, Serialize};
use sim_invariants::{InvariantError, OrderValidator, ValidatedOrder};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum CommandAiError {
    #[error("AI-generated C-BML order rejected by invariant gate: {0}")]
    InvariantRejection(#[from] InvariantError),
}

/// Envelope metadata shared across C-BML orders synthesized by the HTN doctrine planner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoctrineOrderContext {
    pub order_id: String,
    pub issuer_id: String,
    pub faction_id: u16,
    pub target_unit_ids: Vec<u64>,
    pub issued_tick: u64,
    pub c2_channel: String,
}

/// Trait representing a grammar-constrained C2 command agent.
/// Implementations return raw JSON constrained by `CBML_ORDER_SCHEMA_JSON`, which is immediately
/// gated through `OrderValidator::validate_json` before reaching `sim-core`.
pub trait ConstrainedC2Agent {
    fn grammar_schema_json(&self) -> &'static str {
        CBML_ORDER_SCHEMA_JSON
    }

    fn decode_and_validate_order(
        &self,
        candidate_order_json: &str,
    ) -> Result<ValidatedOrder, CommandAiError> {
        let validated = OrderValidator::validate_json(candidate_order_json)?;
        Ok(validated)
    }
}

/// Deterministic stub C2 adapter enforcing the Ring 1A `ValidatedOrder` boundary.
#[derive(Debug, Default, Clone, Copy)]
pub struct DeterministicHtnAdapter;

impl ConstrainedC2Agent for DeterministicHtnAdapter {}
