#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 19 (`D-042`) Verification Suite for `OBS-16-4` & `OBS-16-6`.
//! Proves ISR/artillery combined-arms screening reduces incoming MBT vulnerability, exact `+48%`
//! unscreened armor penalty holds, and all entrenchment/shoot-and-scoot modifiers flow strictly
//! from sealed `ValidatedOrder` state without any unvalidated task setter.

use indexmap::IndexMap;
use polemos_schemas::AggregateEquipmentClass;
use sim_core::{
    combined_arms::evaluate_combined_arms_salvo_modifiers, DeterministicWorldEcs,
    SalvoWeaponProfile, SimulationScaleTier, UnitEcsComponent, UnitInitSpec,
};
use sim_geodesy::Wgs84Coord;
use sim_invariants::OrderValidator;

fn mk_unit(
    id: u64,
    fac: u16,
    eq: AggregateEquipmentClass,
    lat: f64,
    lon: f64,
    hulls: u32,
) -> UnitEcsComponent {
    UnitEcsComponent::new(UnitInitSpec {
        entity_id: id,
        faction_id: fac,
        sidc_2525e: "10031000161205000000".to_string(),
        position: Wgs84Coord::new(lat, lon, 65.0).expect("coord"),
        readiness_pct: 0.94,
        cohesion_pct: 0.94,
        fuel_kg: 12_000.0,
        hull_count: hulls,
        munition_rounds: 160,
    })
    .with_scale_tier(SimulationScaleTier::Operational)
    .with_equipment_class(eq)
}

fn base_atgm() -> SalvoWeaponProfile {
    SalvoWeaponProfile {
        munition_sku_id: "SKU-FGM148-JAVELIN".to_string(),
        max_range_m: 12_000.0,
        base_pk: 0.50,
        defender_intercept_pk: 0.10,
        defender_intercepts_per_hull: 1,
        suppression_per_leaker: 0.06,
    }
}

#[test]
fn test_obs16_4_isr_and_artillery_screen_reduces_incoming_mbt_vulnerability_and_exact_148_penalty()
{
    use AggregateEquipmentClass as E;
    let wpn = base_atgm();

    // 1. Isolated unscreened MBT suffers exact +48% incoming Pk penalty (`0.50 * 1.48 = 0.74`)
    let mut iso = IndexMap::new();
    iso.insert(101, mk_unit(101, 1, E::MainBattleTank, 54.00, 22.00, 24));
    iso.insert(
        201,
        mk_unit(201, 2, E::SelfPropelledArtillery, 54.18, 22.00, 18),
    );
    let mod_iso = evaluate_combined_arms_salvo_modifiers(&iso, 201, 101, &wpn);
    assert!(
        (mod_iso.base_pk - 0.74).abs() < 1e-4,
        "isolated unscreened MBT must incur exact +48% penalty (0.74), got {}",
        mod_iso.base_pk
    );
    assert!(
        mod_iso.defender_intercept_pk.abs() < 1e-6,
        "isolated unscreened MBT loses defensive point-intercept bonus"
    );

    // 2. Adding friendly SP-ARTY (`<= 45 km`) or UCAV-ISR (`<= 120 km`) alone reduces incoming MBT vulnerability
    let mut with_arty = iso.clone();
    with_arty.insert(
        102,
        mk_unit(102, 1, E::SelfPropelledArtillery, 53.80, 22.00, 12),
    );
    let mod_arty = evaluate_combined_arms_salvo_modifiers(&with_arty, 201, 101, &wpn);
    assert!(
        mod_arty.base_pk < wpn.base_pk && mod_arty.base_pk < mod_iso.base_pk,
        "friendly supporting artillery must reduce incoming MBT vulnerability (got {} vs base {} / iso {})",
        mod_arty.base_pk,
        wpn.base_pk,
        mod_iso.base_pk
    );

    let mut with_isr = iso.clone();
    with_isr.insert(103, mk_unit(103, 1, E::ArmedUcavDroneWing, 53.50, 22.00, 6));
    let mod_isr = evaluate_combined_arms_salvo_modifiers(&with_isr, 201, 101, &wpn);
    assert!(
        mod_isr.base_pk < wpn.base_pk,
        "friendly UCAV-ISR support must reduce incoming MBT vulnerability (got {})",
        mod_isr.base_pk
    );

    // 3. Full infantry + SHORAD + ISR/artillery screen achieves strictly lower incoming Pk than infantry + SHORAD alone
    let mut inf_ad = iso.clone();
    inf_ad.insert(
        104,
        mk_unit(104, 1, E::InfantryFightingVehicleApc, 54.01, 22.01, 24),
    );
    inf_ad.insert(
        105,
        mk_unit(105, 1, E::ShortMediumRangeSam, 53.95, 22.00, 8),
    );
    let mod_inf_ad = evaluate_combined_arms_salvo_modifiers(&inf_ad, 201, 101, &wpn);
    let mut full_screen = inf_ad.clone();
    full_screen.insert(
        106,
        mk_unit(106, 1, E::SelfPropelledArtillery, 53.82, 22.00, 12),
    );
    let mod_full = evaluate_combined_arms_salvo_modifiers(&full_screen, 201, 101, &wpn);
    assert!(
        mod_full.base_pk < mod_inf_ad.base_pk,
        "full infantry + SHORAD + fires/ISR screen ({}) must outperform infantry + SHORAD alone ({})",
        mod_full.base_pk,
        mod_inf_ad.base_pk
    );
}

#[test]
fn test_obs16_6_entrenchment_and_shoot_and_scoot_governed_strictly_by_sealed_validated_orders() {
    use AggregateEquipmentClass as E;

    let build_move = |oid: &str, fac: u16, uid: u64, spd: f32| {
        let raw = format!(
            r#"{{"order_id":"{oid}","issuer_id":"HQ","faction_id":{fac},"target_unit_ids":[{uid}],"issued_tick":0,"c2_channel":"Satcom","payload_type":"MoveOrder","payload":{{"kind":"MoveOrder","waypoints":[{{"lat_deg":54.20,"lon_deg":22.05,"alt_m":65.0}}],"speed_limit_mps":{spd},"domain":"Land"}}}}"#
        );
        OrderValidator::validate_json(&raw).expect("valid MoveOrder")
    };

    // 1. Infantry holding via sealed MoveOrder (`1.0 m/s`) vs advancing (`12.0 m/s`)
    let mut world = DeterministicWorldEcs::new("sealed-posture", 19_001);
    world.register_unit(mk_unit(101, 1, E::MotorizedLightInfantry, 54.00, 22.00, 24));
    world.register_unit(mk_unit(201, 2, E::MainBattleTank, 54.03, 22.00, 24));
    world
        .apply_validated_order(&build_move("INF-HOLD", 1, 101, 1.0))
        .expect("hold move");
    let hold_map: IndexMap<u64, UnitEcsComponent> =
        world.iter_units().map(|(&id, u)| (id, u.clone())).collect();
    let wpn = base_atgm();
    let entrenched_in = evaluate_combined_arms_salvo_modifiers(&hold_map, 201, 101, &wpn);
    let entrenched_out = evaluate_combined_arms_salvo_modifiers(&hold_map, 101, 201, &wpn);

    world
        .apply_validated_order(&build_move("INF-ADV", 1, 101, 12.0))
        .expect("advance move");
    let move_map: IndexMap<u64, UnitEcsComponent> =
        world.iter_units().map(|(&id, u)| (id, u.clone())).collect();
    let advancing_in = evaluate_combined_arms_salvo_modifiers(&move_map, 201, 101, &wpn);
    let advancing_out = evaluate_combined_arms_salvo_modifiers(&move_map, 101, 201, &wpn);
    assert!(
        entrenched_in.base_pk < advancing_in.base_pk,
        "sealed holding infantry ({}) must take lower incoming Pk than advancing infantry ({})",
        entrenched_in.base_pk,
        advancing_in.base_pk
    );
    assert!(
        entrenched_out.base_pk > advancing_out.base_pk,
        "sealed holding infantry ambush ({}) must exceed advancing infantry ({}) vs armor",
        entrenched_out.base_pk,
        advancing_out.base_pk
    );

    // 2. SP-ARTY stationary (`1.0 m/s`) vs displacing shoot-and-scoot (`8.5 m/s`) via sealed MoveOrder
    world.register_unit(mk_unit(102, 1, E::SelfPropelledArtillery, 53.82, 22.00, 18));
    world.register_unit(mk_unit(202, 2, E::SelfPropelledArtillery, 54.05, 22.00, 18));
    world
        .apply_validated_order(&build_move("ARTY-HOLD", 1, 102, 1.0))
        .expect("arty hold");
    let stat_map: IndexMap<u64, UnitEcsComponent> =
        world.iter_units().map(|(&id, u)| (id, u.clone())).collect();
    let stationary_cb = evaluate_combined_arms_salvo_modifiers(&stat_map, 202, 102, &wpn);

    world
        .apply_validated_order(&build_move("ARTY-SCOOT", 1, 102, 8.5))
        .expect("arty scoot");
    let scoot_map: IndexMap<u64, UnitEcsComponent> =
        world.iter_units().map(|(&id, u)| (id, u.clone())).collect();
    let scooting_cb = evaluate_combined_arms_salvo_modifiers(&scoot_map, 202, 102, &wpn);
    assert!(
        scooting_cb.base_pk < stationary_cb.base_pk,
        "sealed displacing SP-ARTY ({}) must take lower counter-battery Pk than stationary SP-ARTY ({})",
        scooting_cb.base_pk,
        stationary_cb.base_pk
    );
}
