use sim_invariants::{
    is_prohibited_wmd_identifier, ConservedMassSnapshot, InvariantError, MorsConservationVerifier,
    OrderValidator,
};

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

#[test]
fn enforces_strict_conventional_only_no_wmd_policy_across_cbml_orders() {
    for conventional in [
        "SKU-AIM120D",
        "SKU-AGM158B-JASSM",
        "SKU-RGM184-NSM",
        "SKU-MK48-ADCAP",
        "SKU-M31-GMLRS",
        "SKU-155MM-EXCALIBUR",
        "SKU-120MM-APFSDS",
        "SKU-SM6-DUAL2",
    ] {
        assert!(
            !is_prohibited_wmd_identifier(conventional),
            "conventional SKU `{conventional}` must be permitted"
        );
        let raw = format!(
            r#"{{"order_id":"ORD-CONV-1","issuer_id":"Blue-C2","faction_id":1,"target_unit_ids":[101],"issued_tick":1,"c2_channel":"VhfTactical","payload_type":"EngageOrder","payload":{{"kind":"EngageOrder","target_track_or_node_id":7001,"munition_sku_id":"{conventional}","salvo_count":4,"max_range_m":80000.0}}}}"#
        );
        assert!(
            OrderValidator::validate_json(&raw).is_ok(),
            "valid conventional EngageOrder `{conventional}` must mint ValidatedOrder"
        );
    }

    for prohibited in [
        "SKU-B61-NUCLEAR",
        "POSEIDON-NUC",
        "SKU-W88-THERMONUCLEAR",
        "SKU-VX-CHEMICAL",
        "SKU-SARIN-CHEM",
        "SKU-ANTHRAX-BIO",
        "SKU-TRIDENT-SLBM",
        "SKU-SARMAT-ICBM",
        "SKU-CBRN-WARHEAD",
    ] {
        assert!(
            is_prohibited_wmd_identifier(prohibited),
            "WMD SKU `{prohibited}` must be detected"
        );
        let raw = format!(
            r#"{{"order_id":"ORD-WMD-1","issuer_id":"Blue-C2","faction_id":1,"target_unit_ids":[101],"issued_tick":1,"c2_channel":"Satcom","payload_type":"EngageOrder","payload":{{"kind":"EngageOrder","target_track_or_node_id":7001,"munition_sku_id":"{prohibited}","salvo_count":1,"max_range_m":500000.0}}}}"#
        );
        assert!(
            matches!(
                OrderValidator::validate_json(&raw),
                Err(InvariantError::ProhibitedWmdWeapon(ref s)) if s == prohibited
            ),
            "WMD order `{prohibited}` must be rejected before minting ValidatedOrder"
        );
    }
}
