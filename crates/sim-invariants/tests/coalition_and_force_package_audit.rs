use polemos_schemas::{
    AggregateEquipmentClass, CbmlOrderEnvelope, CbmlOrderPayload, CoalitionSideSpec,
    DataSourceTier, ForceInventory, ForceInventoryEntry, FrontClassCommitment, SourceConfidence,
    SourcedValue,
};
use proptest::prelude::*;
use sim_invariants::{
    is_prohibited_wmd_identifier, CoalitionInvariantError, CoalitionValidator, OrderValidator,
};
use std::collections::BTreeSet;

fn sv(v: f64, lo: f64, hi: f64) -> SourcedValue {
    SourcedValue {
        value: v,
        low: lo,
        high: hi,
        source_id: "SRC-USGOV-CRS-DOD".to_string(),
        locator: "CRS-RL32418#Table1".to_string(),
        retrieved_on: "2026-11-12".to_string(),
        confidence: SourceConfidence::High,
        tier: DataSourceTier::Bundled,
        as_of_year: Some(2025),
        notes: None,
    }
}

fn roster() -> BTreeSet<String> {
    ["USA", "GBR", "POL", "RUS", "CHN", "SWE"]
        .into_iter()
        .map(String::from)
        .collect()
}

fn mk_side(
    side_id: &str,
    faction_id: u16,
    lead: &str,
    members: &[&str],
    commitments: Vec<FrontClassCommitment>,
) -> CoalitionSideSpec {
    CoalitionSideSpec {
        side_id: side_id.to_string(),
        name: side_id.to_string(),
        faction_id,
        lead_nation: lead.to_string(),
        members: members.iter().map(|s| (*s).to_string()).collect(),
        commitments,
        interoperability_factor: sv(0.92, 0.85, 0.97),
        will_to_fight_breakpoint: sv(0.35, 0.25, 0.45),
    }
}

#[test]
fn ssn_with_mk48_torpedoes_passes_wmd_gate_while_ssbn_and_icbm_are_rejected() {
    // Guardrail 1: conventionally armed SSN (class code CLS-SSN + Mk-48 ADCAP) must pass both gates
    assert!(!is_prohibited_wmd_identifier(
        AggregateEquipmentClass::AttackSubmarineNuclearPowered.class_code()
    ));
    assert!(!is_prohibited_wmd_identifier(
        "SSN-784 Virginia Block IV (Conv)"
    ));
    assert!(!is_prohibited_wmd_identifier("SKU-MK48-ADCAP"));

    let ssn_engage = CbmlOrderEnvelope {
        order_id: "ORD-SSN-CONV-01".to_string(),
        issuer_id: "SUBLANT".to_string(),
        faction_id: 1,
        target_unit_ids: vec![112],
        issued_tick: 0,
        c2_channel: "VLF_Acoustic".to_string(),
        payload_type: "EngageOrder".to_string(),
        payload: CbmlOrderPayload::EngageOrder {
            target_track_or_node_id: 211,
            munition_sku_id: "SKU-MK48-ADCAP".to_string(),
            salvo_count: 4,
            max_range_m: 45_000.0,
        },
    };
    OrderValidator::validate(ssn_engage).expect("SSN Mk-48 conventional order must pass");

    let coalition = CoalitionValidator::validate_coalition(
        vec![
            mk_side(
                "SIDE-A",
                1,
                "USA",
                &["USA"],
                vec![FrontClassCommitment {
                    iso3: "USA".to_string(),
                    front_id: "NORTH-ATLANTIC".to_string(),
                    equipment_class: "AttackSubmarineNuclearPowered".to_string(),
                    committed_share: 0.5,
                }],
            ),
            mk_side("SIDE-B", 2, "RUS", &["RUS"], vec![]),
        ],
        vec![],
        &roster(),
    )
    .expect("valid coalition");

    let valid_ssn_inv = vec![ForceInventory {
        iso3: "USA".to_string(),
        as_of_year: 2025,
        entries: vec![ForceInventoryEntry {
            equipment_class: AggregateEquipmentClass::AttackSubmarineNuclearPowered,
            platform_label: "SSN-774 Virginia Class (Mk-48 / BGM-109E Conv)".to_string(),
            inventory_count: sv(24.0, 22.0, 26.0),
            readiness_rate: sv(0.75, 0.65, 0.85),
        }],
    }];
    let pkg = CoalitionValidator::validate_force_package(&coalition, &valid_ssn_inv)
        .expect("SSN conventional force package must pass");
    assert_eq!(pkg.allocations().len(), 1);
    assert_eq!(pkg.allocations()[0].allocated_units, 9);

    // SSBN, SLBM, and ICBM platforms/commitments MUST be rejected deterministically
    for prohibited in [
        "SSBN",
        "OHIO-SSBN-730",
        "ICBM",
        "SLBM",
        "TRIDENT-D5",
        "NUCLEAR-TORPEDO",
    ] {
        assert!(
            is_prohibited_wmd_identifier(prohibited),
            "{prohibited} must be flagged by NoWmdInvariant"
        );
    }

    let ssbn_inv = vec![ForceInventory {
        iso3: "USA".to_string(),
        as_of_year: 2025,
        entries: vec![ForceInventoryEntry {
            equipment_class: AggregateEquipmentClass::AttackSubmarineNuclearPowered,
            platform_label: "SSBN-730 Ohio Strategic Boat".to_string(),
            inventory_count: sv(14.0, 14.0, 14.0),
            readiness_rate: sv(0.70, 0.65, 0.75),
        }],
    }];
    let err = CoalitionValidator::validate_force_package(&coalition, &ssbn_inv).unwrap_err();
    assert!(matches!(
        err,
        CoalitionInvariantError::ProhibitedWmdPlatform(_)
    ));

    let ssbn_commitment_coalition = CoalitionValidator::validate_coalition(
        vec![
            mk_side(
                "SIDE-A",
                1,
                "USA",
                &["USA"],
                vec![FrontClassCommitment {
                    iso3: "USA".to_string(),
                    front_id: "PACIFIC".to_string(),
                    equipment_class: "SSBN".to_string(),
                    committed_share: 0.5,
                }],
            ),
            mk_side("SIDE-B", 2, "RUS", &["RUS"], vec![]),
        ],
        vec![],
        &roster(),
    )
    .expect("coalition membership ok");
    let err_cls =
        CoalitionValidator::validate_force_package(&ssbn_commitment_coalition, &valid_ssn_inv)
            .unwrap_err();
    assert!(matches!(
        err_cls,
        CoalitionInvariantError::ProhibitedWmdPlatform(_)
    ));
}

#[test]
fn rejects_overlapping_sides_neutrals_and_multi_front_over_commitment() {
    let r = roster();
    // Same country on Side A and Side B -> rejected
    let overlap_sides = CoalitionValidator::validate_coalition(
        vec![
            mk_side("SIDE-A", 1, "USA", &["USA", "POL"], vec![]),
            mk_side("SIDE-B", 2, "RUS", &["RUS", "POL"], vec![]),
        ],
        vec![],
        &r,
    );
    assert!(matches!(
        overlap_sides,
        Err(CoalitionInvariantError::DuplicateCountryAssignment { ref iso3, .. }) if iso3 == "POL"
    ));

    // Country on Side A and in Neutrals -> rejected
    let overlap_neutral = CoalitionValidator::validate_coalition(
        vec![
            mk_side("SIDE-A", 1, "USA", &["USA", "SWE"], vec![]),
            mk_side("SIDE-B", 2, "RUS", &["RUS"], vec![]),
        ],
        vec!["SWE".to_string()],
        &r,
    );
    assert!(matches!(
        overlap_neutral,
        Err(CoalitionInvariantError::DuplicateCountryAssignment { ref iso3, .. }) if iso3 == "SWE"
    ));

    // Over-commitment across two fronts (0.65 + 0.50 = 1.15 > 1.0) -> MUST fail
    let over_committed = CoalitionValidator::validate_coalition(
        vec![
            mk_side(
                "SIDE-A",
                1,
                "POL",
                &["POL"],
                vec![
                    FrontClassCommitment {
                        iso3: "POL".to_string(),
                        front_id: "FRONT-NORTH".to_string(),
                        equipment_class: "MainBattleTank".to_string(),
                        committed_share: 0.65,
                    },
                    FrontClassCommitment {
                        iso3: "POL".to_string(),
                        front_id: "FRONT-EAST".to_string(),
                        equipment_class: "MainBattleTank".to_string(),
                        committed_share: 0.50,
                    },
                ],
            ),
            mk_side("SIDE-B", 2, "RUS", &["RUS"], vec![]),
        ],
        vec![],
        &r,
    )
    .expect("coalition membership valid");

    let pol_inv = vec![ForceInventory {
        iso3: "POL".to_string(),
        as_of_year: 2025,
        entries: vec![ForceInventoryEntry {
            equipment_class: AggregateEquipmentClass::MainBattleTank,
            platform_label: "M1A2 SEPv3 / K2GF".to_string(),
            inventory_count: sv(360.0, 320.0, 400.0),
            readiness_rate: sv(0.80, 0.70, 0.90),
        }],
    }];
    let res = CoalitionValidator::validate_force_package(&over_committed, &pol_inv);
    assert!(
        matches!(
            res,
            Err(CoalitionInvariantError::OverCommitmentViolation { .. })
        ),
        "Over-commitment > 1.0 must fail; got {res:?}"
    );
}

#[test]
fn regression_ieee754_non_associative_shares_conserve_exact_416_units() {
    let r = roster();
    let inv = vec![ForceInventory {
        iso3: "USA".to_string(),
        as_of_year: 2025,
        entries: vec![
            ForceInventoryEntry {
                equipment_class: AggregateEquipmentClass::MultiroleFighter,
                platform_label: "F-35A Lightning II".to_string(),
                inventory_count: sv(1184.0, 1184.0, 1184.0),
                readiness_rate: sv(0.549, 0.549, 0.549),
            },
            ForceInventoryEntry {
                equipment_class: AggregateEquipmentClass::MainBattleTank,
                platform_label: "M1A2 SEPv3".to_string(),
                inventory_count: sv(100.0, 100.0, 100.0),
                readiness_rate: sv(0.29, 0.29, 0.29),
            },
        ],
    }];
    // In IEEE-754 f64, (0.12 + 0.22) + 0.30 == 0.6399999999999999 (< 0.64) and 100.0 * 0.29 == 28.999999999999996.
    // Exact rational conservation requires 650 * 0.64 == 416 fighters (78 + 143 + 195) and 29 tanks.
    let commitments = vec![
        FrontClassCommitment {
            iso3: "USA".into(),
            front_id: "BALTIC".into(),
            equipment_class: "MultiroleFighter".into(),
            committed_share: 0.12,
        },
        FrontClassCommitment {
            iso3: "USA".into(),
            front_id: "MED".into(),
            equipment_class: "MultiroleFighter".into(),
            committed_share: 0.22,
        },
        FrontClassCommitment {
            iso3: "USA".into(),
            front_id: "PACIFIC".into(),
            equipment_class: "MultiroleFighter".into(),
            committed_share: 0.30,
        },
        FrontClassCommitment {
            iso3: "USA".into(),
            front_id: "BALTIC".into(),
            equipment_class: "MainBattleTank".into(),
            committed_share: 1.0,
        },
    ];
    let c = CoalitionValidator::validate_coalition(
        vec![
            mk_side("SIDE-A", 1, "USA", &["USA"], commitments),
            mk_side("SIDE-B", 2, "RUS", &["RUS"], vec![]),
        ],
        vec![],
        &r,
    )
    .expect("valid coalition");
    let pkg = CoalitionValidator::validate_force_package(&c, &inv).expect("valid package");
    let fighter_sum: u32 = pkg
        .allocations()
        .iter()
        .filter(|a| a.equipment_class == AggregateEquipmentClass::MultiroleFighter)
        .map(|a| a.allocated_units)
        .sum();
    let tank_sum: u32 = pkg
        .allocations()
        .iter()
        .filter(|a| a.equipment_class == AggregateEquipmentClass::MainBattleTank)
        .map(|a| a.allocated_units)
        .sum();
    assert_eq!(
        fighter_sum, 416,
        "650 * (0.12 + 0.22 + 0.30) must conserve all 416 fighters"
    );
    assert_eq!(tank_sum, 29, "100 * 0.29 must conserve all 29 ready tanks");
}

proptest! {
    #[test]
    fn proptest_largest_remainder_conserves_national_inventory_and_is_order_independent(
        inv_count in 1u32..2000u32,
        readiness_bp in 100u32..1000u32,
        w1 in 0u32..34u32,
        w2 in 0u32..33u32,
        w3 in 0u32..33u32,
    ) {
        prop_assume!(w1 + w2 + w3 <= 100);
        let s1 = f64::from(w1) / 100.0;
        let s2 = f64::from(w2) / 100.0;
        let s3 = f64::from(w3) / 100.0;

        let readiness = f64::from(readiness_bp) / 1000.0;
        let r = roster();
        let inv = vec![ForceInventory {
            iso3: "USA".to_string(),
            as_of_year: 2025,
            entries: vec![ForceInventoryEntry {
                equipment_class: AggregateEquipmentClass::MultiroleFighter,
                platform_label: "F-35A Lightning II".to_string(),
                inventory_count: sv(f64::from(inv_count), f64::from(inv_count), f64::from(inv_count)),
                readiness_rate: sv(readiness, readiness, readiness),
            }],
        }];

        let fwd = vec![
            FrontClassCommitment { iso3: "USA".into(), front_id: "BALTIC".into(), equipment_class: "MultiroleFighter".into(), committed_share: s1 },
            FrontClassCommitment { iso3: "USA".into(), front_id: "PACIFIC".into(), equipment_class: "MultiroleFighter".into(), committed_share: s2 },
            FrontClassCommitment { iso3: "USA".into(), front_id: "MED".into(), equipment_class: "MultiroleFighter".into(), committed_share: s3 },
        ];
        let mut rev = fwd.clone();
        rev.reverse();

        let c_fwd = CoalitionValidator::validate_coalition(
            vec![mk_side("SIDE-A", 1, "USA", &["USA"], fwd), mk_side("SIDE-B", 2, "RUS", &["RUS"], vec![])],
            vec![],
            &r,
        ).unwrap();
        let c_rev = CoalitionValidator::validate_coalition(
            vec![mk_side("SIDE-A", 1, "USA", &["USA"], rev), mk_side("SIDE-B", 2, "RUS", &["RUS"], vec![])],
            vec![],
            &r,
        ).unwrap();

        let p_fwd = CoalitionValidator::validate_force_package(&c_fwd, &inv).unwrap();
        let p_rev = CoalitionValidator::validate_force_package(&c_rev, &inv).unwrap();

        prop_assert_eq!(p_fwd.allocations(), p_rev.allocations());
        let ready = (inv_count * readiness_bp) / 1000;
        let expected_total = (ready * (w1 + w2 + w3)) / 100;
        let sum_alloc: u32 = p_fwd.allocations().iter().map(|a| a.allocated_units).sum();
        prop_assert_eq!(sum_alloc, expected_total);
        prop_assert!(sum_alloc <= ready);
    }
}
