#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Ring 0 Wire Contracts & Schema Validators (`polemos-schemas`).
//! Exports generated FlatBuffers modules and Draft 2020-12 JSON Schema validators for C-BML and SISO MSDL.

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[rustfmt::skip]
#[allow(
    unsafe_code,
    dead_code,
    unused_imports,
    clippy::all,
    non_camel_case_types,
    non_snake_case,
    missing_debug_implementations,
    mismatched_lifetime_syntaxes
)]
pub mod common_generated {
    include!("generated/common_generated.rs");
    pub use self::polemos::wire::*;
}

#[rustfmt::skip]
#[allow(
    unsafe_code,
    dead_code,
    unused_imports,
    clippy::all,
    non_camel_case_types,
    non_snake_case,
    missing_debug_implementations,
    mismatched_lifetime_syntaxes
)]
pub mod state_delta_generated {
    include!("generated/state_delta_generated.rs");
    pub use self::polemos::wire::*;
}

#[rustfmt::skip]
#[allow(
    unsafe_code,
    dead_code,
    unused_imports,
    clippy::all,
    non_camel_case_types,
    non_snake_case,
    missing_debug_implementations,
    mismatched_lifetime_syntaxes
)]
pub mod cbml_orders_generated {
    include!("generated/cbml_orders_generated.rs");
    pub use self::polemos::wire::*;
}

/// Unified wire module re-exporting all FlatBuffers types under `polemos_schemas::wire`.
pub mod wire {
    pub use crate::cbml_orders_generated::polemos::wire::*;
    pub use crate::common_generated::polemos::wire::*;
    pub use crate::state_delta_generated::polemos::wire::*;
}

/// Embedded Draft 2020-12 JSON Schema for C-BML `OrderEnvelope`.
pub const CBML_ORDER_SCHEMA_JSON: &str = include_str!("../json/cbml_order.schema.json");

/// Embedded Draft 2020-12 JSON Schema for SISO MSDL Scenario definitions.
pub const MSDL_SCENARIO_SCHEMA_JSON: &str = include_str!("../json/msdl_scenario.schema.json");

/// Errors produced during JSON Schema or FlatBuffers wire validation.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SchemaValidationError {
    #[error("malformed JSON syntax: {0}")]
    InvalidJsonSyntax(String),
    #[error("JSON schema contract violation: {0}")]
    SchemaViolation(String),
    #[error("payload_type `{expected}` does not match inner payload.kind `{actual}`")]
    PayloadKindMismatch { expected: String, actual: String },
    #[error("FlatBuffers wire verification failed: {0}")]
    FlatBuffersVerificationFailed(String),
}

/// Strongly typed WGS-84 coordinate for JSON C-BML serialization.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CbmlGeoCoord {
    pub lat_deg: f64,
    pub lon_deg: f64,
    pub alt_m: f64,
}

/// Strongly typed C-BML Order Payload variants matching `cbml_order.schema.json` and `cbml_orders.fbs`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum CbmlOrderPayload {
    MoveOrder {
        waypoints: Vec<CbmlGeoCoord>,
        speed_limit_mps: f32,
        domain: String,
    },
    EngageOrder {
        target_track_or_node_id: u64,
        munition_sku_id: String,
        salvo_count: u32,
        max_range_m: f32,
    },
    StrikePackageOrder {
        target_track_or_node_id: u64,
        munition_sku_id: String,
        salvo_count: u32,
        ingress_waypoints: Vec<CbmlGeoCoord>,
        egress_waypoints: Vec<CbmlGeoCoord>,
        time_on_target_tick: u64,
    },
    ResupplyOrder {
        source_node_id: u64,
        receiving_unit_id: u64,
        supply_class: String,
        quantity_kg: f32,
        speed_limit_mps: f32,
    },
    IndustrialAllocationOrder {
        factory_id: String,
        munition_sku_id: String,
        production_qty: u32,
        priority_rank: u16,
    },
    ROEChangeOrder {
        weapons_free: bool,
        max_collateral_tier: u8,
        auto_intercept_salvos: bool,
    },
    ScaleTransitionOrder {
        formation_entity_id: u64,
        target_scale: String,
        preserve_hull_count: u32,
        preserve_fuel_kg: f32,
        preserve_munition_rounds: u32,
    },
}

impl CbmlOrderPayload {
    pub fn kind_name(&self) -> &'static str {
        match self {
            Self::MoveOrder { .. } => "MoveOrder",
            Self::EngageOrder { .. } => "EngageOrder",
            Self::StrikePackageOrder { .. } => "StrikePackageOrder",
            Self::ResupplyOrder { .. } => "ResupplyOrder",
            Self::IndustrialAllocationOrder { .. } => "IndustrialAllocationOrder",
            Self::ROEChangeOrder { .. } => "ROEChangeOrder",
            Self::ScaleTransitionOrder { .. } => "ScaleTransitionOrder",
        }
    }
}

/// Canonical JSON representation of a C-BML `OrderEnvelope`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CbmlOrderEnvelope {
    pub order_id: String,
    pub issuer_id: String,
    pub faction_id: u16,
    pub target_unit_ids: Vec<u64>,
    pub issued_tick: u64,
    pub c2_channel: String,
    pub payload_type: String,
    pub payload: CbmlOrderPayload,
}

/// Validates a raw JSON string against `cbml_order.schema.json` and deserializes a `CbmlOrderEnvelope`.
pub fn validate_cbml_order_json(
    raw_json: &str,
) -> Result<CbmlOrderEnvelope, SchemaValidationError> {
    let instance: serde_json::Value = serde_json::from_str(raw_json)
        .map_err(|e| SchemaValidationError::InvalidJsonSyntax(e.to_string()))?;

    #[cfg(not(target_arch = "wasm32"))]
    {
        let schema_val: serde_json::Value =
            serde_json::from_str(CBML_ORDER_SCHEMA_JSON).expect("valid embedded cbml schema");
        let validator = jsonschema::validator_for(&schema_val)
            .expect("compile cbml_order.schema.json validator");
        let mut errors = validator.iter_errors(&instance);
        if let Some(first_err) = errors.next() {
            return Err(SchemaValidationError::SchemaViolation(
                first_err.to_string(),
            ));
        }
    }

    let envelope: CbmlOrderEnvelope = serde_json::from_value(instance)
        .map_err(|e| SchemaValidationError::SchemaViolation(e.to_string()))?;

    if envelope.payload_type != envelope.payload.kind_name() {
        return Err(SchemaValidationError::PayloadKindMismatch {
            expected: envelope.payload_type,
            actual: envelope.payload.kind_name().to_string(),
        });
    }

    Ok(envelope)
}

/// Validates a raw SISO MSDL JSON string against `msdl_scenario.schema.json`.
pub fn validate_msdl_scenario_json(
    raw_json: &str,
) -> Result<serde_json::Value, SchemaValidationError> {
    let instance: serde_json::Value = serde_json::from_str(raw_json)
        .map_err(|e| SchemaValidationError::InvalidJsonSyntax(e.to_string()))?;

    #[cfg(not(target_arch = "wasm32"))]
    {
        let schema_val: serde_json::Value =
            serde_json::from_str(MSDL_SCENARIO_SCHEMA_JSON).expect("valid embedded msdl schema");
        let validator = jsonschema::validator_for(&schema_val)
            .expect("compile msdl_scenario.schema.json validator");
        let mut errors = validator.iter_errors(&instance);
        if let Some(first_err) = errors.next() {
            return Err(SchemaValidationError::SchemaViolation(
                first_err.to_string(),
            ));
        }
    }

    Ok(instance)
}

/// Serializes a validated `CbmlOrderEnvelope` into a FlatBuffers `OrderEnvelope` binary buffer.
pub fn encode_order_envelope_flatbuffer(order: &CbmlOrderEnvelope) -> Vec<u8> {
    let mut fbb = flatbuffers::FlatBufferBuilder::with_capacity(512);
    let order_id_off = fbb.create_string(&order.order_id);
    let issuer_id_off = fbb.create_string(&order.issuer_id);
    let targets_off = fbb.create_vector(&order.target_unit_ids);

    let c2_channel = match order.c2_channel.as_str() {
        "Fiber" => wire::C2Channel::Fiber,
        "Satcom" => wire::C2Channel::Satcom,
        "VhfTactical" => wire::C2Channel::VhfTactical,
        "HfBeyondLos" => wire::C2Channel::HfBeyondLos,
        "AcousticSub" => wire::C2Channel::AcousticSub,
        _ => wire::C2Channel::Fiber,
    };

    let (payload_type, payload_off) = match &order.payload {
        CbmlOrderPayload::MoveOrder {
            waypoints,
            speed_limit_mps,
            domain,
        } => {
            let wp_structs: Vec<wire::GeoCoordWgs84> = waypoints
                .iter()
                .map(|w| wire::GeoCoordWgs84::new(w.lat_deg, w.lon_deg, w.alt_m))
                .collect();
            let wp_off = fbb.create_vector(&wp_structs);
            let dom = match domain.as_str() {
                "Air" => wire::Domain::Air,
                "MaritimeSurface" => wire::Domain::MaritimeSurface,
                "Subsurface" => wire::Domain::Subsurface,
                "Space" => wire::Domain::Space,
                "Cyber" => wire::Domain::Cyber,
                _ => wire::Domain::Land,
            };
            let move_order = wire::MoveOrder::create(
                &mut fbb,
                &wire::MoveOrderArgs {
                    waypoints: Some(wp_off),
                    speed_limit_mps: *speed_limit_mps,
                    domain: dom,
                },
            );
            (wire::OrderPayload::MoveOrder, move_order.as_union_value())
        }
        CbmlOrderPayload::EngageOrder {
            target_track_or_node_id,
            munition_sku_id,
            salvo_count,
            max_range_m,
        } => {
            let sku_off = fbb.create_string(munition_sku_id);
            let engage = wire::EngageOrder::create(
                &mut fbb,
                &wire::EngageOrderArgs {
                    target_track_or_node_id: *target_track_or_node_id,
                    munition_sku_id: Some(sku_off),
                    salvo_count: *salvo_count,
                    max_range_m: *max_range_m,
                },
            );
            (wire::OrderPayload::EngageOrder, engage.as_union_value())
        }
        CbmlOrderPayload::StrikePackageOrder {
            target_track_or_node_id,
            munition_sku_id,
            salvo_count,
            ingress_waypoints,
            egress_waypoints,
            time_on_target_tick,
        } => {
            let sku_off = fbb.create_string(munition_sku_id);
            let in_structs: Vec<wire::GeoCoordWgs84> = ingress_waypoints
                .iter()
                .map(|w| wire::GeoCoordWgs84::new(w.lat_deg, w.lon_deg, w.alt_m))
                .collect();
            let eg_structs: Vec<wire::GeoCoordWgs84> = egress_waypoints
                .iter()
                .map(|w| wire::GeoCoordWgs84::new(w.lat_deg, w.lon_deg, w.alt_m))
                .collect();
            let in_off = fbb.create_vector(&in_structs);
            let eg_off = fbb.create_vector(&eg_structs);
            let strike = wire::StrikePackageOrder::create(
                &mut fbb,
                &wire::StrikePackageOrderArgs {
                    target_track_or_node_id: *target_track_or_node_id,
                    munition_sku_id: Some(sku_off),
                    salvo_count: *salvo_count,
                    ingress_waypoints: Some(in_off),
                    egress_waypoints: Some(eg_off),
                    time_on_target_tick: *time_on_target_tick,
                },
            );
            (
                wire::OrderPayload::StrikePackageOrder,
                strike.as_union_value(),
            )
        }
        CbmlOrderPayload::ResupplyOrder {
            source_node_id,
            receiving_unit_id,
            supply_class,
            quantity_kg,
            speed_limit_mps,
        } => {
            let sc = match supply_class.as_str() {
                "ClassIII_POL" => wire::SupplyClass::ClassIII_POL,
                "ClassV_Munitions" => wire::SupplyClass::ClassV_Munitions,
                "ClassVIII_Medical" => wire::SupplyClass::ClassVIII_Medical,
                "ClassIX_Spares" => wire::SupplyClass::ClassIX_Spares,
                _ => wire::SupplyClass::ClassI_Subsistence,
            };
            let resupply = wire::ResupplyOrder::create(
                &mut fbb,
                &wire::ResupplyOrderArgs {
                    source_node_id: *source_node_id,
                    receiving_unit_id: *receiving_unit_id,
                    supply_class: sc,
                    quantity_kg: *quantity_kg,
                    speed_limit_mps: *speed_limit_mps,
                },
            );
            (wire::OrderPayload::ResupplyOrder, resupply.as_union_value())
        }
        CbmlOrderPayload::IndustrialAllocationOrder {
            factory_id,
            munition_sku_id,
            production_qty,
            priority_rank,
        } => {
            let fac_off = fbb.create_string(factory_id);
            let sku_off = fbb.create_string(munition_sku_id);
            let ind = wire::IndustrialAllocationOrder::create(
                &mut fbb,
                &wire::IndustrialAllocationOrderArgs {
                    factory_id: Some(fac_off),
                    munition_sku_id: Some(sku_off),
                    production_qty: *production_qty,
                    priority_rank: *priority_rank,
                },
            );
            (
                wire::OrderPayload::IndustrialAllocationOrder,
                ind.as_union_value(),
            )
        }
        CbmlOrderPayload::ROEChangeOrder {
            weapons_free,
            max_collateral_tier,
            auto_intercept_salvos,
        } => {
            let roe = wire::ROEChangeOrder::create(
                &mut fbb,
                &wire::ROEChangeOrderArgs {
                    weapons_free: *weapons_free,
                    max_collateral_tier: *max_collateral_tier,
                    auto_intercept_salvos: *auto_intercept_salvos,
                },
            );
            (wire::OrderPayload::ROEChangeOrder, roe.as_union_value())
        }
        CbmlOrderPayload::ScaleTransitionOrder {
            formation_entity_id,
            target_scale,
            preserve_hull_count,
            preserve_fuel_kg,
            preserve_munition_rounds,
        } => {
            let st = match target_scale.as_str() {
                "Operational" => wire::ScaleTier::Operational,
                "Strategic" => wire::ScaleTier::Strategic,
                _ => wire::ScaleTier::Tactical,
            };
            let trans = wire::ScaleTransitionOrder::create(
                &mut fbb,
                &wire::ScaleTransitionOrderArgs {
                    formation_entity_id: *formation_entity_id,
                    target_scale: st,
                    preserve_hull_count: *preserve_hull_count,
                    preserve_fuel_kg: *preserve_fuel_kg,
                    preserve_munition_rounds: *preserve_munition_rounds,
                },
            );
            (
                wire::OrderPayload::ScaleTransitionOrder,
                trans.as_union_value(),
            )
        }
    };

    let env_off = wire::OrderEnvelope::create(
        &mut fbb,
        &wire::OrderEnvelopeArgs {
            order_id: Some(order_id_off),
            issuer_id: Some(issuer_id_off),
            faction_id: order.faction_id,
            target_unit_ids: Some(targets_off),
            issued_tick: order.issued_tick,
            c2_channel,
            payload_type,
            payload: Some(payload_off),
        },
    );

    wire::finish_order_envelope_buffer(&mut fbb, env_off);
    fbb.finished_data().to_vec()
}
