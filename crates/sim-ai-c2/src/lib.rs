#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Ring 2 Command AI & C2 Adapter (`sim-ai-c2`).
//! Isolates HTN planners and local/cloud LLM agents behind `cbml_order.schema.json` and
//! `sim_invariants::OrderValidator` so AI agents can never mutate `sim-core` state directly.

use polemos_schemas::CBML_ORDER_SCHEMA_JSON;
use sim_invariants::{InvariantError, OrderValidator, ValidatedOrder};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum CommandAiError {
    #[error("AI-generated C-BML order rejected by invariant gate: {0}")]
    InvariantRejection(#[from] InvariantError),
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
