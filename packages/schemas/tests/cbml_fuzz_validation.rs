use polemos_schemas::{
    encode_order_envelope_flatbuffer, validate_cbml_order_json, wire, CbmlGeoCoord,
    CbmlOrderEnvelope, CbmlOrderPayload,
};
use proptest::prelude::*;
use sim_invariants::OrderValidator;

#[test]
fn valid_cbml_order_roundtrips_json_flatbuffers_and_mints_sealed_validated_order() {
    let valid_json = r#"{
      "order_id": "ORD-2026-0001",
      "issuer_id": "BLUE-THEATER-AI",
      "faction_id": 1,
      "target_unit_ids": [101, 102],
      "issued_tick": 42,
      "c2_channel": "Satcom",
      "payload_type": "EngageOrder",
      "payload": {
        "kind": "EngageOrder",
        "target_track_or_node_id": 7001,
        "munition_sku_id": "MUN-ATACMS-BLK1A",
        "salvo_count": 4,
        "max_range_m": 300000.0
      }
    }"#;

    let validated = OrderValidator::validate_json(valid_json)
        .expect("valid C-BML JSON must mint sealed ValidatedOrder");
    assert_eq!(validated.envelope().order_id, "ORD-2026-0001");

    let fb_bytes = encode_order_envelope_flatbuffer(validated.envelope());
    let decoded =
        wire::root_as_order_envelope(&fb_bytes).expect("decode FlatBuffers OrderEnvelope");
    assert_eq!(decoded.order_id(), Some("ORD-2026-0001"));
    assert_eq!(decoded.faction_id(), 1);
    assert_eq!(decoded.payload_type(), wire::OrderPayload::EngageOrder);
    let engage = decoded
        .payload_as_engage_order()
        .expect("payload as EngageOrder");
    assert_eq!(engage.salvo_count(), 4);
    assert_eq!(engage.target_track_or_node_id(), 7001);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn fuzz_1000_adversarial_cbml_json_payloads_rejected_with_zero_panics(
        bad_lat in prop::sample::select(vec![-90.0001f64, 90.0001, -180.0, 999.9, f64::NAN]),
        bad_lon in prop::sample::select(vec![-180.0001f64, 180.0001, -720.0, 500.0]),
        bad_salvo in -10000i64..=0i64,
        extra_field_val in "[a-zA-Z0-9_]{1,16}",
        variant in 0u8..5u8,
    ) {
        let adversarial_json = match variant {
            0 => {
                // Out-of-bounds WGS-84 latitude/longitude in MoveOrder
                format!(
                    r#"{{
                      "order_id": "ADV-MOVE",
                      "issuer_id": "LLM-ADV",
                      "faction_id": 1,
                      "target_unit_ids": [101],
                      "issued_tick": 1,
                      "c2_channel": "Fiber",
                      "payload_type": "MoveOrder",
                      "payload": {{
                        "kind": "MoveOrder",
                        "waypoints": [{{ "lat_deg": {}, "lon_deg": {}, "alt_m": 10.0 }}],
                        "speed_limit_mps": 15.0,
                        "domain": "Land"
                      }}
                    }}"#,
                    if bad_lat.is_nan() { 95.0 } else { bad_lat },
                    bad_lon
                )
            }
            1 => {
                // Non-positive or negative salvo_count in EngageOrder
                format!(
                    r#"{{
                      "order_id": "ADV-SALVO",
                      "issuer_id": "LLM-ADV",
                      "faction_id": 1,
                      "target_unit_ids": [101],
                      "issued_tick": 1,
                      "c2_channel": "Satcom",
                      "payload_type": "EngageOrder",
                      "payload": {{
                        "kind": "EngageOrder",
                        "target_track_or_node_id": 500,
                        "munition_sku_id": "SKU-1",
                        "salvo_count": {bad_salvo},
                        "max_range_m": 1000.0
                      }}
                    }}"#
                )
            }
            2 => {
                // Unrecognized injected field (`additionalProperties: false` violation)
                format!(
                    r#"{{
                      "order_id": "ADV-INJECT",
                      "issuer_id": "LLM-ADV",
                      "faction_id": 1,
                      "target_unit_ids": [101],
                      "issued_tick": 1,
                      "c2_channel": "Satcom",
                      "hallucinated_supply_hack": "{extra_field_val}",
                      "payload_type": "EngageOrder",
                      "payload": {{
                        "kind": "EngageOrder",
                        "target_track_or_node_id": 500,
                        "munition_sku_id": "SKU-1",
                        "salvo_count": 4,
                        "max_range_m": 1000.0
                      }}
                    }}"#
                )
            }
            3 => {
                // Mismatched outer `payload_type` vs inner `payload.kind`
                r#"{
                  "order_id": "ADV-MISMATCH",
                  "issuer_id": "LLM-ADV",
                  "faction_id": 1,
                  "target_unit_ids": [101],
                  "issued_tick": 1,
                  "c2_channel": "Satcom",
                  "payload_type": "MoveOrder",
                  "payload": {
                    "kind": "EngageOrder",
                    "target_track_or_node_id": 500,
                    "munition_sku_id": "SKU-1",
                    "salvo_count": 4,
                    "max_range_m": 1000.0
                  }
                }"#.to_string()
            }
            _ => {
                // Negative production_qty or empty target_unit_ids
                format!(
                    r#"{{
                      "order_id": "ADV-IND",
                      "issuer_id": "LLM-ADV",
                      "faction_id": 1,
                      "target_unit_ids": [],
                      "issued_tick": 1,
                      "c2_channel": "Fiber",
                      "payload_type": "IndustrialAllocationOrder",
                      "payload": {{
                        "kind": "IndustrialAllocationOrder",
                        "factory_id": "FAC-1",
                        "munition_sku_id": "SKU-1",
                        "production_qty": {bad_salvo},
                        "priority_rank": 1
                      }}
                    }}"#
                )
            }
        };

        // Must deterministically return Err with zero panics
        let res = OrderValidator::validate_json(&adversarial_json);
        prop_assert!(
            res.is_err(),
            "adversarial payload variant {variant} must be rejected: {adversarial_json}"
        );

        // Also test direct struct invariant rejection for NaN/out-of-bounds coordinates
        let direct_bad_env = CbmlOrderEnvelope {
            order_id: "DIRECT-ADV".to_string(),
            issuer_id: "LLM".to_string(),
            faction_id: 1,
            target_unit_ids: vec![101],
            issued_tick: 1,
            c2_channel: "Fiber".to_string(),
            payload_type: "MoveOrder".to_string(),
            payload: CbmlOrderPayload::MoveOrder {
                waypoints: vec![CbmlGeoCoord {
                    lat_deg: bad_lat,
                    lon_deg: bad_lon,
                    alt_m: 0.0,
                }],
                speed_limit_mps: 25.0,
                domain: "Land".to_string(),
            },
        };
        prop_assert!(OrderValidator::validate(direct_bad_env).is_err());

        // Validate schema helper also never panics on arbitrary syntax
        let _ = validate_cbml_order_json(&extra_field_val);
    }
}
