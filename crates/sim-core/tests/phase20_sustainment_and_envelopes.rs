#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 20 (`RS-T04`, `OBS-16-9`, `OBS-16-10`) Ring 1B Sustainment, Envelope & Combined-Arms Audit.

use indexmap::IndexMap;
use polemos_schemas::{AggregateEquipmentClass, CbmlGeoCoord, CbmlOrderEnvelope, CbmlOrderPayload};
use sim_core::{
    capability_profile, clamp_maritime_coord_to_sea,
    combined_arms::evaluate_combined_arms_salvo_modifiers, compute_class_salvo_count,
    compute_range_pk_multiplier, compute_safe_substeps, effective_air_turnaround_s,
    is_continental_landmass_interior, recommend_adaptive_dt_s, DeterministicWorldEcs,
    SalvoWeaponProfile, UnitEcsComponent, UnitInitSpec, Wgs84Coord,
};
use sim_invariants::OrderValidator;

fn mk_unit(
    id: u64,
    fac: u16,
    eq: AggregateEquipmentClass,
    lat: f64,
    lon: f64,
    alt_m: f64,
    hulls: u32,
) -> UnitEcsComponent {
    let cp = capability_profile(eq);
    UnitEcsComponent::new(UnitInitSpec {
        entity_id: id,
        faction_id: fac,
        sidc_2525e: format!("1003{}", cp.sidc_suffix),
        position: Wgs84Coord::new(lat, lon, alt_m).expect("coord"),
        readiness_pct: 0.90,
        cohesion_pct: 0.92,
        fuel_kg: cp.fuel_per_hull_kg * (hulls as f32),
        hull_count: hulls,
        munition_rounds: cp.rounds_per_hull * hulls,
    })
    .with_equipment_class(eq)
    .with_fuel_burn_rate(cp.fuel_burn_kg_per_km_per_hull)
}

#[test]
fn verifies_substep_25pct_envelope_rule_and_auto_adaptive_dt_bands() {
    let mut world = DeterministicWorldEcs::new("p20-substep", 42);
    world.register_unit(mk_unit(
        1,
        1,
        AggregateEquipmentClass::MultiroleFighter,
        54.0,
        23.0,
        9000.0,
        8,
    ));
    world.register_unit(mk_unit(
        2,
        2,
        AggregateEquipmentClass::MainBattleTank,
        54.0,
        23.25,
        60.0,
        20,
    ));
    let env = CbmlOrderEnvelope {
        order_id: "MV-1".to_string(),
        issuer_id: "C2".to_string(),
        faction_id: 1,
        target_unit_ids: vec![1],
        issued_tick: 0,
        c2_channel: "Satcom".to_string(),
        payload_type: "MoveOrder".to_string(),
        payload: CbmlOrderPayload::MoveOrder {
            waypoints: vec![CbmlGeoCoord {
                lat_deg: 54.0,
                lon_deg: 25.0,
                alt_m: 9000.0,
            }],
            speed_limit_mps: 255.0,
            domain: "Air".to_string(),
        },
    };
    let mv = OrderValidator::validate_json(&serde_json::to_string(&env).expect("json"))
        .expect("valid move");
    world.apply_validated_order(&mv).expect("apply move");

    let mut units = IndexMap::new();
    for (&k, u) in world.iter_units() {
        units.insert(k, u.clone());
    }
    let (k_300, sub_dt_300) = compute_safe_substeps(&units, 300.0);
    assert!(
        k_300 >= 10,
        "fast fighter on 300s step must sub-step (got k={k_300})"
    );
    assert!(
        255.0 * sub_dt_300 <= 0.25 * 25_000.0 + 1.0,
        "sub-step travel ({:.1} m) must stay <= 25% of 25 km air envelope",
        255.0 * sub_dt_300
    );

    // Auto-Adaptive dt_s: close surface (<= 42 km) -> 30s; medium (<= 280 km) -> 300s; standoff -> 1800s
    let mut close_map = IndexMap::new();
    close_map.insert(
        1,
        mk_unit(
            1,
            1,
            AggregateEquipmentClass::MainBattleTank,
            54.0,
            23.0,
            60.0,
            12,
        ),
    );
    close_map.insert(
        2,
        mk_unit(
            2,
            2,
            AggregateEquipmentClass::MainBattleTank,
            54.0,
            23.2,
            60.0,
            12,
        ),
    );
    assert!((recommend_adaptive_dt_s(&close_map, false) - 30.0).abs() < 1e-6);

    let mut mid_map = IndexMap::new();
    mid_map.insert(
        1,
        mk_unit(
            1,
            1,
            AggregateEquipmentClass::MainBattleTank,
            54.0,
            23.0,
            60.0,
            12,
        ),
    );
    mid_map.insert(
        2,
        mk_unit(
            2,
            2,
            AggregateEquipmentClass::MainBattleTank,
            54.0,
            25.0,
            60.0,
            12,
        ),
    );
    assert!((recommend_adaptive_dt_s(&mid_map, false) - 300.0).abs() < 1e-6);

    let mut far_map = IndexMap::new();
    far_map.insert(
        1,
        mk_unit(
            1,
            1,
            AggregateEquipmentClass::MainBattleTank,
            54.0,
            20.0,
            60.0,
            12,
        ),
    );
    far_map.insert(
        2,
        mk_unit(
            2,
            2,
            AggregateEquipmentClass::MainBattleTank,
            54.0,
            28.0,
            60.0,
            12,
        ),
    );
    assert!((recommend_adaptive_dt_s(&far_map, false) - 1_800.0).abs() < 1e-6);
    assert!((recommend_adaptive_dt_s(&far_map, true) - 300.0).abs() < 1e-6);
}

#[test]
fn verifies_tanker_aew_ew_combined_arms_and_maritime_sea_clamp() {
    let base = SalvoWeaponProfile {
        munition_sku_id: "SKU-AIM120D".to_string(),
        max_range_m: 160_000.0,
        base_pk: 0.60,
        defender_intercept_pk: 0.30,
        defender_intercepts_per_hull: 1,
        suppression_per_leaker: 0.08,
    };

    // Baseline fighter without support
    let mut solo = IndexMap::new();
    solo.insert(
        1,
        mk_unit(
            1,
            1,
            AggregateEquipmentClass::MultiroleFighter,
            54.0,
            23.0,
            9000.0,
            4,
        ),
    );
    solo.insert(
        2,
        mk_unit(
            2,
            2,
            AggregateEquipmentClass::LongRangeSam,
            54.0,
            24.0,
            85.0,
            4,
        ),
    );
    let w_solo = evaluate_combined_arms_salvo_modifiers(&solo, 1, 2, &base);

    // With friendly Tanker + AEW + EW jamming opposing SAM
    let mut supported = solo.clone();
    supported.insert(
        3,
        mk_unit(
            3,
            1,
            AggregateEquipmentClass::TankerTransportAircraft,
            54.0,
            22.0,
            9200.0,
            2,
        ),
    );
    supported.insert(
        4,
        mk_unit(
            4,
            1,
            AggregateEquipmentClass::AewAndIsrAircraft,
            54.0,
            22.2,
            9800.0,
            2,
        ),
    );
    supported.insert(
        5,
        mk_unit(
            5,
            1,
            AggregateEquipmentClass::ConventionalTheaterMissileEw,
            54.0,
            23.2,
            80.0,
            2,
        ),
    );
    let w_sup = evaluate_combined_arms_salvo_modifiers(&supported, 1, 2, &base);
    assert!(
        w_sup.max_range_m > w_solo.max_range_m * 1.20,
        "tanker must extend range by 1.25x"
    );
    assert!(
        w_sup.base_pk > w_solo.base_pk * 1.20,
        "AEW+ISR must boost Pk"
    );
    assert!(
        w_sup.defender_intercept_pk < w_solo.defender_intercept_pk * 0.60,
        "EW must suppress opposing SAM intercept_pk by 50%"
    );

    // Opposing SAM firing while jammed by EW loses base_pk (0.62x)
    let w_sam_clean = evaluate_combined_arms_salvo_modifiers(&solo, 2, 1, &base);
    let w_sam_jammed = evaluate_combined_arms_salvo_modifiers(&supported, 2, 1, &base);
    assert!(
        w_sam_jammed.base_pk < w_sam_clean.base_pk * 0.70,
        "EW must degrade SAM base_pk"
    );

    // Tanker fuel-burn reduction in live step_tick_with_dt
    let run_burn = |with_tanker: bool| -> f64 {
        let mut w = DeterministicWorldEcs::new("tanker-burn", 7);
        w.register_unit(mk_unit(
            1,
            1,
            AggregateEquipmentClass::MultiroleFighter,
            54.0,
            23.0,
            9000.0,
            4,
        ));
        if with_tanker {
            w.register_unit(mk_unit(
                3,
                1,
                AggregateEquipmentClass::TankerTransportAircraft,
                54.0,
                22.5,
                9200.0,
                2,
            ));
        }
        let env = CbmlOrderEnvelope {
            order_id: "MV-T".to_string(),
            issuer_id: "C2".to_string(),
            faction_id: 1,
            target_unit_ids: vec![1],
            issued_tick: 0,
            c2_channel: "Satcom".to_string(),
            payload_type: "MoveOrder".to_string(),
            payload: CbmlOrderPayload::MoveOrder {
                waypoints: vec![CbmlGeoCoord {
                    lat_deg: 54.0,
                    lon_deg: 25.0,
                    alt_m: 9000.0,
                }],
                speed_limit_mps: 250.0,
                domain: "Air".to_string(),
            },
        };
        let mv =
            OrderValidator::validate_json(&serde_json::to_string(&env).expect("json")).expect("mv");
        w.apply_validated_order(&mv).expect("apply");
        w.step_tick_with_dt(120.0);
        w.total_fuel_burned_kg()
    };
    let burn_no_tanker = run_burn(false);
    let burn_with_tanker = run_burn(true);
    assert!(
        burn_with_tanker < burn_no_tanker * 0.65,
        "tanker must reduce fuel burn (~0.55x): with={burn_with_tanker:.1}, without={burn_no_tanker:.1}"
    );

    // Maritime sea-corridor clamp pushes inland coord out of continental landmass interior
    let inland = Wgs84Coord::new(52.0, 26.0, 0.0).expect("inland");
    assert!(is_continental_landmass_interior(
        inland.lat_deg,
        inland.lon_deg
    ));
    let clamped = clamp_maritime_coord_to_sea(inland, 1, 2);
    assert!(
        !is_continental_landmass_interior(clamped.lat_deg, clamped.lon_deg),
        "clamped coord must be at sea"
    );
}

#[test]
fn verifies_range_pk_rolloff_salvo_per_hull_and_operational_sustainment() {
    let cp = capability_profile(AggregateEquipmentClass::SelfPropelledArtillery);
    let m_near = compute_range_pk_multiplier(
        cp.effective_range_m * 0.8,
        cp.effective_range_m,
        cp.max_range_m,
    );
    let m_mid = compute_range_pk_multiplier(
        0.5 * (cp.effective_range_m + cp.max_range_m),
        cp.effective_range_m,
        cp.max_range_m,
    );
    let m_max = compute_range_pk_multiplier(cp.max_range_m, cp.effective_range_m, cp.max_range_m);
    assert!((m_near - 1.0).abs() < 1e-6);
    assert!(m_mid < m_near && m_max < m_mid && (m_max - 0.55).abs() < 1e-4);

    assert_eq!(
        compute_class_salvo_count(Some(AggregateEquipmentClass::CruiserDestroyer), 2, 12),
        12
    );
    assert_eq!(
        compute_class_salvo_count(Some(AggregateEquipmentClass::MainBattleTank), 2, 12),
        4
    );

    // Air sortie turnaround extends under sustained multi-hour tempo
    let cd_h1 =
        effective_air_turnaround_s(AggregateEquipmentClass::MultiroleFighter, 3_600.0, 0.90);
    let cd_h18 = effective_air_turnaround_s(
        AggregateEquipmentClass::MultiroleFighter,
        18.0 * 3_600.0,
        0.50,
    );
    assert!(
        cd_h18 > cd_h1 * 1.4,
        "sustained tempo + low readiness must lengthen sortie turnaround"
    );

    // Multi-hour resting unit receives bounded baseline theater sustainment up to its initial allocation
    let mut world = DeterministicWorldEcs::new("p20-sustainment", 99);
    let cp_mbt = capability_profile(AggregateEquipmentClass::MainBattleTank);
    let mbt = UnitEcsComponent::new(UnitInitSpec {
        entity_id: 1,
        faction_id: 1,
        sidc_2525e: format!("1003{}", cp_mbt.sidc_suffix),
        position: Wgs84Coord::new(54.0, 23.0, 60.0).expect("coord"),
        readiness_pct: 0.92,
        cohesion_pct: 0.90,
        fuel_kg: cp_mbt.fuel_per_hull_kg * 10.0,
        hull_count: 10,
        munition_rounds: cp_mbt.rounds_per_hull * 10,
    })
    .with_equipment_class(AggregateEquipmentClass::MainBattleTank);
    world.register_unit(mbt);
    world.register_unit(UnitEcsComponent::new(UnitInitSpec {
        entity_id: 2,
        faction_id: 2,
        sidc_2525e: format!("1006{}", cp_mbt.sidc_suffix),
        position: Wgs84Coord::new(54.35, 23.0, 60.0).expect("coord"),
        readiness_pct: 0.90,
        cohesion_pct: 0.90,
        fuel_kg: 15_000.0,
        hull_count: 10,
        munition_rounds: 200,
    }));
    let mv = OrderValidator::validate_json(
        r#"{"order_id":"M-BURN","issuer_id":"HQ","faction_id":1,"target_unit_ids":[1],"issued_tick":0,"c2_channel":"Satcom","payload_type":"MoveOrder","payload":{"kind":"MoveOrder","domain":"Land","waypoints":[{"lat_deg":54.30,"lon_deg":23.0,"alt_m":60.0}],"speed_limit_mps":14.0}}"#,
    )
    .expect("move");
    let eng = OrderValidator::validate_json(
        r#"{"order_id":"E-BURN","issuer_id":"HQ","faction_id":1,"target_unit_ids":[1],"issued_tick":0,"c2_channel":"Satcom","payload_type":"EngageOrder","payload":{"kind":"EngageOrder","target_track_or_node_id":2,"munition_sku_id":"SKU-120MM-APFSDS","salvo_count":120,"max_range_m":6000.0}}"#,
    )
    .expect("eng");
    world.apply_validated_order(&mv).expect("apply mv");
    world.apply_validated_order(&eng).expect("apply eng");
    world.step_tick_with_dt(3_600.0);
    let halt = OrderValidator::validate_json(
        r#"{"order_id":"M-HALT","issuer_id":"HQ","faction_id":1,"target_unit_ids":[1],"issued_tick":1,"c2_channel":"Satcom","payload_type":"MoveOrder","payload":{"kind":"MoveOrder","domain":"Land","waypoints":[{"lat_deg":54.30,"lon_deg":23.0,"alt_m":60.0}],"speed_limit_mps":0.5}}"#,
    )
    .expect("halt");
    world.apply_validated_order(&halt).expect("apply halt");
    let mid = world.get_unit(1).expect("unit 1 mid");
    let mid_fuel = mid.fuel_kg_exact();
    let mid_ammo = mid.munition_rounds();
    for _ in 0..4 {
        world.step_tick_with_dt(1_800.0);
    }
    let after = world.get_unit(1).expect("unit 1");
    assert!(
        after.fuel_kg_exact() > mid_fuel,
        "resting unit must receive bounded fuel sustainment after H+1h"
    );
    assert!(
        after.munition_rounds() > mid_ammo,
        "resting unit must receive bounded ammo sustainment after H+1h"
    );
    assert!(world.total_fuel_resupplied_kg() > 0.0);
    assert!(world.total_munitions_resupplied() > 0);
}
