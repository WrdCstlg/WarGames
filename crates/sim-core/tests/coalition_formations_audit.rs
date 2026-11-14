#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

use polemos_schemas::{
    AggregateEquipmentClass, CoalitionSideSpec, DataSourceTier, ForceInventory,
    ForceInventoryEntry, FrontClassCommitment, SourceConfidence, SourcedValue,
};
use sim_core::{
    instantiate_validated_force_package, sample_sourced_value_chacha8, DeterministicWorldEcs,
    SimulationScaleTier, SUBSYSTEM_COALITION_UNCERTAINTY,
};
use sim_invariants::CoalitionValidator;
use std::collections::{BTreeMap, BTreeSet};

fn mk_sv(low: f64, value: f64, high: f64) -> SourcedValue {
    SourcedValue {
        value,
        low,
        high,
        source_id: "SRC-TEST-GW10".to_string(),
        locator: "table-1".to_string(),
        retrieved_on: "2026-11-13".to_string(),
        confidence: SourceConfidence::High,
        tier: DataSourceTier::Bundled,
        as_of_year: Some(2025),
        notes: None,
    }
}

#[test]
fn chacha8_coalition_uncertainty_stream_stays_bounded_and_bit_deterministic() {
    assert_eq!(SUBSYSTEM_COALITION_UNCERTAINTY, 6);
    let sv = mk_sv(180.0, 240.0, 310.0);
    let mut distinct = BTreeSet::new();
    for trial in 0..256_u64 {
        let a = sample_sourced_value_chacha8(20261113, trial, 1, &sv);
        let b = sample_sourced_value_chacha8(20261113, trial, 1, &sv);
        assert_eq!(a.to_bits(), b.to_bits(), "bit-identical ChaCha8 draw");
        assert!(
            (180.0..=310.0).contains(&a),
            "draw {a} must stay inside [low, high]"
        );
        distinct.insert(a.to_bits());
    }
    assert!(
        distinct.len() > 240,
        "stream must vary across trial_index without degenerating to a constant"
    );

    let degenerate = mk_sv(42.0, 42.0, 42.0);
    assert_eq!(
        sample_sourced_value_chacha8(99, 0, 7, &degenerate).to_bits(),
        42.0_f64.to_bits()
    );
}

#[test]
fn validated_force_package_instantiates_conserved_operational_and_strategic_formations() {
    let roster: BTreeSet<String> = ["IND", "PAK", "NPL"]
        .into_iter()
        .map(str::to_string)
        .collect();
    let sides = vec![
        CoalitionSideSpec {
            side_id: "side_a".to_string(),
            name: "Side A".to_string(),
            faction_id: 1,
            lead_nation: "IND".to_string(),
            members: vec!["IND".to_string()],
            commitments: vec![FrontClassCommitment {
                iso3: "IND".to_string(),
                front_id: "dyad:ind_pak".to_string(),
                equipment_class: "MultiroleFighter".to_string(),
                committed_share: 0.5,
            }],
            interoperability_factor: mk_sv(0.80, 0.88, 0.95),
            will_to_fight_breakpoint: mk_sv(0.30, 0.40, 0.50),
        },
        CoalitionSideSpec {
            side_id: "side_b".to_string(),
            name: "Side B".to_string(),
            faction_id: 2,
            lead_nation: "PAK".to_string(),
            members: vec!["PAK".to_string()],
            commitments: vec![FrontClassCommitment {
                iso3: "PAK".to_string(),
                front_id: "dyad:ind_pak".to_string(),
                equipment_class: "MainBattleTank".to_string(),
                committed_share: 0.4,
            }],
            interoperability_factor: mk_sv(0.78, 0.85, 0.92),
            will_to_fight_breakpoint: mk_sv(0.30, 0.40, 0.50),
        },
    ];
    let coalition = CoalitionValidator::validate_coalition(sides, vec!["NPL".to_string()], &roster)
        .expect("valid coalition");
    let inventories = vec![
        ForceInventory {
            iso3: "IND".to_string(),
            as_of_year: 2025,
            entries: vec![ForceInventoryEntry {
                equipment_class: AggregateEquipmentClass::MultiroleFighter,
                platform_label: "Su-30MKI / Rafale Wing".to_string(),
                inventory_count: mk_sv(260.0, 300.0, 340.0),
                readiness_rate: mk_sv(0.70, 0.80, 0.90),
            }],
        },
        ForceInventory {
            iso3: "PAK".to_string(),
            as_of_year: 2025,
            entries: vec![ForceInventoryEntry {
                equipment_class: AggregateEquipmentClass::MainBattleTank,
                platform_label: "Al-Khalid / VT-4 Brigade".to_string(),
                inventory_count: mk_sv(450.0, 500.0, 550.0),
                readiness_rate: mk_sv(0.70, 0.80, 0.90),
            }],
        },
    ];
    let pkg = CoalitionValidator::validate_force_package(&coalition, &inventories)
        .expect("valid sealed force package");

    let mut anchors = BTreeMap::new();
    anchors.insert(1_u16, (28.61, 77.21));
    anchors.insert(2_u16, (33.68, 73.05));
    let mut lsg = BTreeMap::new();
    lsg.insert("IND".to_string(), 0.92);
    lsg.insert("PAK".to_string(), 0.94);

    let mut w1 = DeterministicWorldEcs::new("gw10-audit", 777);
    let doc1 = instantiate_validated_force_package(
        &mut w1,
        &pkg,
        &anchors,
        (31.15, 75.13),
        coalition.neutrals(),
        &lsg,
    );
    let mut w2 = DeterministicWorldEcs::new("gw10-audit", 777);
    let doc2 = instantiate_validated_force_package(
        &mut w2,
        &pkg,
        &anchors,
        (31.15, 75.13),
        coalition.neutrals(),
        &lsg,
    );

    assert_eq!(doc1, doc2);
    assert_eq!(w1.compute_state_sha256(), w2.compute_state_sha256());
    assert_eq!(doc1.len(), 3, "2 combat formations + 1 neutral observer");

    let ind_unit = w1.get_unit(3_001).expect("IND Operational formation");
    assert_eq!(ind_unit.scale_tier(), SimulationScaleTier::Operational);
    assert_eq!(ind_unit.hull_count(), 120); // 300 * 0.80 * 0.50 = 120

    let pak_unit = w1.get_unit(3_002).expect("PAK Operational formation");
    assert_eq!(pak_unit.scale_tier(), SimulationScaleTier::Operational);
    assert_eq!(pak_unit.hull_count(), 160); // 500 * 0.80 * 0.40 = 160

    let npl_obs = w1.get_unit(9_001).expect("NPL Strategic observer");
    assert_eq!(npl_obs.scale_tier(), SimulationScaleTier::Strategic);
    assert_eq!(npl_obs.faction_id(), 3);
}
