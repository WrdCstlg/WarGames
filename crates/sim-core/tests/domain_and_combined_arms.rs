#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Ring 1B Target-Domain Eligibility & Combined-Arms Invariant Suite (`D-027` / `D-035`).

use polemos_schemas::AggregateEquipmentClass;
use sim_core::{
    capability_profile, is_engagement_domain_eligible, DeterministicWorldEcs, SalvoWeaponProfile,
    SimCoreError, SimulationScaleTier, UnitEcsComponent, UnitInitSpec,
};
use sim_geodesy::Wgs84Coord;
use sim_invariants::OrderValidator;

fn mk_unit(
    id: u64,
    fac: u16,
    eq: AggregateEquipmentClass,
    sidc: &str,
    (lat, lon, alt_m): (f64, f64, f64),
    hulls: u32,
) -> UnitEcsComponent {
    UnitEcsComponent::new(UnitInitSpec {
        entity_id: id,
        faction_id: fac,
        sidc_2525e: sidc.to_string(),
        position: Wgs84Coord::new(lat, lon, alt_m).expect("valid coord"),
        readiness_pct: 0.94,
        cohesion_pct: 0.94,
        fuel_kg: 12_000.0,
        hull_count: hulls,
        munition_rounds: 160,
    })
    .with_scale_tier(SimulationScaleTier::Operational)
    .with_equipment_class(eq)
}

fn build_engage_json(
    order_id: &str,
    fac: u16,
    shooter_id: u64,
    target_id: u64,
    sku: &str,
    salvo: u32,
    range_m: f32,
) -> String {
    format!(
        r#"{{"order_id":"{order_id}","issuer_id":"TEST-HQ","faction_id":{fac},"target_unit_ids":[{shooter_id}],"issued_tick":0,"c2_channel":"Satcom","payload_type":"EngageOrder","payload":{{"kind":"EngageOrder","target_track_or_node_id":{target_id},"munition_sku_id":"{sku}","salvo_count":{salvo},"max_range_m":{range_m}}}}}"#
    )
}

#[test]
fn test_domain_eligibility_rejects_ground_mbt_vs_high_air() {
    use AggregateEquipmentClass as E;

    // 1. Pure domain-eligibility matrix checks (`D-027`)
    assert!(!is_engagement_domain_eligible(
        Some(E::MainBattleTank),
        "10031000161205000000",
        85.0,
        Some(E::MultiroleFighter),
        "10060100001101000000",
        8_500.0,
        "SKU-120MM-APFSDS",
    ));
    assert!(!is_engagement_domain_eligible(
        Some(E::MainBattleTank),
        "10031000161205000000",
        85.0,
        Some(E::AewAndIsrAircraft),
        "10060100001104000000",
        9_500.0,
        "SKU-FGM148-JAVELIN",
    ));
    assert!(!is_engagement_domain_eligible(
        Some(E::InfantryFightingVehicleApc),
        "10031000161211000000",
        85.0,
        Some(E::TankerTransportAircraft),
        "10060100001105000000",
        9_000.0,
        "SKU-120MM-APFSDS",
    ));
    assert!(!is_engagement_domain_eligible(
        Some(E::SelfPropelledArtillery),
        "10031000161303000000",
        85.0,
        Some(E::MultiroleFighter),
        "10060100001101000000",
        8_500.0,
        "SKU-155MM-EXCALIBUR",
    ));
    assert!(is_engagement_domain_eligible(
        Some(E::ShortMediumRangeSam),
        "10031000161401000000",
        90.0,
        Some(E::MultiroleFighter),
        "10060100001101000000",
        8_500.0,
        "SKU-PAC3-MSE",
    ));
    assert!(is_engagement_domain_eligible(
        Some(E::MultiroleFighter),
        "10030100001101000000",
        8_500.0,
        Some(E::AewAndIsrAircraft),
        "10060100001104000000",
        9_500.0,
        "SKU-AIM120D-AMRAAM",
    ));
    assert!(is_engagement_domain_eligible(
        Some(E::CruiserDestroyer),
        "10033000001202020000",
        0.0,
        Some(E::MultiroleFighter),
        "10060100001101000000",
        8_500.0,
        "SKU-RIM174-SM6",
    ));

    // 2. Live ECS execution: MBT (`120mm APFSDS + Javelin ATGM`) rejected vs airborne Fighter & AEW-ISR
    let mut world = DeterministicWorldEcs::new("domain-gate-test", 2026_1114);
    world.register_weapon_profile(SalvoWeaponProfile {
        munition_sku_id: "SKU-120MM-APFSDS".to_string(),
        max_range_m: 18_000.0,
        base_pk: 0.72,
        defender_intercept_pk: 0.05,
        defender_intercepts_per_hull: 1,
        suppression_per_leaker: 0.08,
    });
    world.register_weapon_profile(SalvoWeaponProfile {
        munition_sku_id: "SKU-PAC3-MSE".to_string(),
        max_range_m: 160_000.0,
        base_pk: 0.82,
        defender_intercept_pk: 0.12,
        defender_intercepts_per_hull: 1,
        suppression_per_leaker: 0.09,
    });
    world.register_weapon_profile(SalvoWeaponProfile {
        munition_sku_id: "SKU-AIM120D-AMRAAM".to_string(),
        max_range_m: 160_000.0,
        base_pk: 0.78,
        defender_intercept_pk: 0.15,
        defender_intercepts_per_hull: 1,
        suppression_per_leaker: 0.08,
    });

    world.register_unit(mk_unit(
        101,
        1,
        E::MainBattleTank,
        "10031000161205000000",
        (43.10, -76.20, 90.0),
        24,
    ));
    world.register_unit(mk_unit(
        102,
        1,
        E::ShortMediumRangeSam,
        "10031000161401000000",
        (43.08, -76.22, 90.0),
        12,
    ));
    world.register_unit(mk_unit(
        103,
        1,
        E::MultiroleFighter,
        "10030100001101000000",
        (43.05, -76.25, 8_500.0),
        16,
    ));
    world.register_unit(mk_unit(
        201,
        2,
        E::MultiroleFighter,
        "10060100001101000000",
        (43.12, -76.19, 8_500.0),
        18,
    ));
    world.register_unit(mk_unit(
        202,
        2,
        E::AewAndIsrAircraft,
        "10060100001104000000",
        (43.18, -76.15, 9_500.0),
        6,
    ));

    // Negative: MBT attempting to engage airborne Fighter or AEW-ISR is rejected with 0 attrition
    for (oid, tgt_id, sku) in [
        ("BAD-MBT-FTR", 201_u64, "SKU-120MM-APFSDS"),
        ("BAD-MBT-AEW", 202_u64, "SKU-FGM148-JAVELIN"),
    ] {
        let vo = OrderValidator::validate_json(&build_engage_json(
            oid, 1, 101, tgt_id, sku, 8, 18_000.0,
        ))
        .expect("syntactically valid CBML");
        let res = world.apply_validated_order(&vo);
        assert!(
            matches!(res, Err(SimCoreError::IneligibleTargetDomain { .. })),
            "expected IneligibleTargetDomain for {oid}, got {res:?}"
        );
    }
    world.step_tick_with_dt(30.0);
    assert_eq!(world.get_unit(201).expect("ftr").hull_count(), 18);
    assert_eq!(world.get_unit(202).expect("aew").hull_count(), 6);
    assert_eq!(world.total_hulls_destroyed(), 0);

    // Positive: SHORAD-MRSAM and FIGHTER validly engage airborne Fighter & AEW-ISR
    let sam_vo = OrderValidator::validate_json(&build_engage_json(
        "OK-SAM-FTR",
        1,
        102,
        201,
        "SKU-PAC3-MSE",
        10,
        capability_profile(E::ShortMediumRangeSam).max_range_m as f32,
    ))
    .expect("valid SAM CBML");
    world
        .apply_validated_order(&sam_vo)
        .expect("SHORAD-MRSAM engages Fighter");

    let ftr_vo = OrderValidator::validate_json(&build_engage_json(
        "OK-FTR-AEW",
        1,
        103,
        202,
        "SKU-AIM120D-AMRAAM",
        8,
        capability_profile(E::MultiroleFighter).max_range_m as f32,
    ))
    .expect("valid Fighter CBML");
    world
        .apply_validated_order(&ftr_vo)
        .expect("Fighter engages AEW-ISR");

    world.step_tick_with_dt(30.0);
    let engs = world.drain_engagement_telemetry();
    assert_eq!(engs.len(), 2, "both eligible air engagements adjudicated");
    assert!(
        world.get_unit(201).expect("ftr").hull_count() < 18
            && world.get_unit(202).expect("aew").hull_count() < 6,
        "SHORAD-MRSAM and FIGHTER must inflict attrition on airborne targets"
    );
}
