#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! RAND Qualitative Face-Validity & `D-019` Deterrence Verification Suite (`GW-T08`):
//! 1. `RAND RR-1253-A` (Shlapak & Johnson 2016) & `RAND RR-2402` (Boston et al. 2018):
//!    Unreinforced Baltic forward defense vs NATO heavy armor/air reinforcement directional shift,
//!    plus the `D-019` existential deterrence standoff (a model assumption) when nuclear-backed forces face severe loss.
//! 2. `RAND MG-888-SRF` (Shlapak et al. 2009):
//!    Taiwan Strait solo defense vs `TWN + USA + JPN` air/maritime coalition directional loss reduction.

use cloud_gateway::{
    coalition_engine::execute_coalition_campaign, coalition_types::LaunchCoalitionScenarioReq,
    GatewayAppState,
};
use data_ingest::FrozenForceSnapshot;
use polemos_schemas::{
    AggregateEquipmentClass, CoalitionSideSpec, DataSourceTier, FrontClassCommitment,
    SessionPurposeKind, SourceConfidence, SourcedValue,
};

fn sv(val: f64, lo: f64, hi: f64, locator: &str) -> SourcedValue {
    SourcedValue {
        value: val,
        low: lo,
        high: hi,
        source_id: "SRC-POLEMOS-CAT".to_string(),
        locator: locator.to_string(),
        retrieved_on: "2026-11-12".to_string(),
        confidence: SourceConfidence::Likely,
        tier: DataSourceTier::AnalystAuthored,
        as_of_year: Some(2025),
        notes: None,
    }
}

fn build_side_from_snapshot(
    snap: &FrozenForceSnapshot,
    id: &str,
    faction_id: u16,
    members: &[&str],
    front: &str,
    allowed_classes: &[AggregateEquipmentClass],
    share: f64,
) -> CoalitionSideSpec {
    let mut commitments = Vec::new();
    for m in members {
        if let Some(inv) = snap.inventories.get(*m) {
            for entry in &inv.entries {
                if allowed_classes.contains(&entry.equipment_class) {
                    commitments.push(FrontClassCommitment {
                        iso3: (*m).to_string(),
                        front_id: front.to_string(),
                        equipment_class: format!("{:?}", entry.equipment_class),
                        committed_share: share,
                    });
                }
            }
        }
    }
    CoalitionSideSpec {
        side_id: id.to_string(),
        name: id.to_string(),
        faction_id,
        lead_nation: members[0].to_string(),
        members: members.iter().map(|s| (*s).to_string()).collect(),
        commitments,
        interoperability_factor: sv(0.88, 0.78, 0.95, "RAND face-validity coalition C2"),
        will_to_fight_breakpoint: sv(0.38, 0.28, 0.50, "Conventional operational breakpoint"),
    }
}

#[tokio::test]
async fn rand_baltic_rr1253_rr2402_and_taiwan_mg888_directional_face_validity_and_d019_shadow() {
    let state = GatewayAppState::default();
    let snap = {
        let store = state.coalition.read().await;
        store.snapshots.get(&2025).expect("2025 snapshot").clone()
    };

    let land_air = [
        AggregateEquipmentClass::MainBattleTank,
        AggregateEquipmentClass::InfantryFightingVehicleApc,
        AggregateEquipmentClass::SelfPropelledArtillery,
        AggregateEquipmentClass::MultipleLaunchRocketSystem,
        AggregateEquipmentClass::ShortMediumRangeSam,
        AggregateEquipmentClass::LongRangeSam,
        AggregateEquipmentClass::MultiroleFighter,
    ];

    // Case 1A (RR-1253-A): Unreinforced Baltic light forward forces vs heavy Eastern operational group.
    let baltic_unreinforced = execute_coalition_campaign(
        &state,
        LaunchCoalitionScenarioReq {
            scenario_id: "rand_rr1253_unreinforced".to_string(),
            name: "RR-1253 Unreinforced Baltic Forward Defense".to_string(),
            session_purpose: SessionPurposeKind::Evaluation,
            theater_ref: "suwalki_baltic".to_string(),
            as_of_year: Some(2025),
            is_backcast: Some(false),
            historical_comparison_note: None,
            master_seed: 125301,
            campaign_ticks: Some(6),
            campaign_horizon_hours: None,
            mc_runs: Some(120),
            enable_extended_umbrella: Some(false),
            sides: vec![
                build_side_from_snapshot(
                    &snap,
                    "side_a",
                    1,
                    &["EST", "LVA", "LTU"],
                    "suwalki_baltic",
                    &land_air,
                    0.80,
                ),
                build_side_from_snapshot(
                    &snap,
                    "side_b",
                    2,
                    &["RUS"],
                    "suwalki_baltic",
                    &land_air,
                    0.45,
                ),
            ],
            neutrals: vec![],
            tier_a_inventories_json: vec![],
        },
        "WhiteCellAdjudicator",
    )
    .await
    .expect("execute RR-1253 unreinforced");

    // Case 1B (RR-2402 + D-019 model assumption): Reinforced NATO heavy armor & 5th-gen air coalition.
    let baltic_reinforced = execute_coalition_campaign(
        &state,
        LaunchCoalitionScenarioReq {
            scenario_id: "rand_rr2402_reinforced".to_string(),
            name: "RR-2402 NATO Heavy Armor & Air Reinforcement".to_string(),
            session_purpose: SessionPurposeKind::Evaluation,
            theater_ref: "suwalki_baltic".to_string(),
            as_of_year: Some(2025),
            is_backcast: Some(false),
            historical_comparison_note: None,
            master_seed: 125301,
            campaign_ticks: Some(6),
            campaign_horizon_hours: None,
            mc_runs: Some(120),
            enable_extended_umbrella: Some(true),
            sides: vec![
                build_side_from_snapshot(
                    &snap,
                    "side_a",
                    1,
                    &["USA", "POL", "DEU", "GBR", "EST", "LVA", "LTU"],
                    "suwalki_baltic",
                    &land_air,
                    0.45,
                ),
                build_side_from_snapshot(
                    &snap,
                    "side_b",
                    2,
                    &["RUS"],
                    "suwalki_baltic",
                    &land_air,
                    0.45,
                ),
            ],
            neutrals: vec!["FIN".to_string()],
            tier_a_inventories_json: vec![],
        },
        "WhiteCellAdjudicator",
    )
    .await
    .expect("execute RR-2402 reinforced");

    let p50_loss_unreinf = baltic_unreinforced
        .sweep_report
        .side_a_loss_ratio_p10_p50_p90[1];
    let p50_loss_reinf = baltic_reinforced.sweep_report.side_a_loss_ratio_p10_p50_p90[1];
    assert!(
        p50_loss_unreinf > 0.50 && p50_loss_reinf < p50_loss_unreinf,
        "RR-1253/RR-2402 directional check failed: unreinforced P50 loss ({p50_loss_unreinf}) must exceed reinforced ({p50_loss_reinf})"
    );
    assert!(
        baltic_reinforced
            .sweep_report
            .deterrence_summary
            .side_b_nuclear_backed
            && baltic_reinforced
                .sweep_report
                .deterrence_summary
                .p90_escalation_shadow_index
                > 0.25,
        "D-019 check failed: nuclear-backed adversary under heavy NATO counter-power must register nonzero escalation shadow"
    );

    // Case 2 (MG-888-SRF): Taiwan Strait solo defense vs allied air/maritime/SSN coalition.
    let sea_air = [
        AggregateEquipmentClass::MultiroleFighter,
        AggregateEquipmentClass::LongRangeSam,
        AggregateEquipmentClass::AircraftCarrier,
        AggregateEquipmentClass::CruiserDestroyer,
        AggregateEquipmentClass::FrigateCorvette,
        AggregateEquipmentClass::AttackSubmarineDiesel,
        AggregateEquipmentClass::AttackSubmarineNuclearPowered,
    ];
    let strait_solo = execute_coalition_campaign(
        &state,
        LaunchCoalitionScenarioReq {
            scenario_id: "rand_mg888_solo".to_string(),
            name: "MG-888 Strait Solo Defense".to_string(),
            session_purpose: SessionPurposeKind::SystemExploration,
            theater_ref: "taiwan_strait".to_string(),
            as_of_year: Some(2025),
            is_backcast: Some(false),
            historical_comparison_note: None,
            master_seed: 88801,
            campaign_ticks: Some(6),
            campaign_horizon_hours: None,
            mc_runs: Some(120),
            enable_extended_umbrella: Some(false),
            sides: vec![
                build_side_from_snapshot(
                    &snap,
                    "side_a",
                    1,
                    &["TWN"],
                    "taiwan_strait",
                    &sea_air,
                    0.80,
                ),
                build_side_from_snapshot(
                    &snap,
                    "side_b",
                    2,
                    &["CHN"],
                    "taiwan_strait",
                    &sea_air,
                    0.55,
                ),
            ],
            neutrals: vec![],
            tier_a_inventories_json: vec![],
        },
        "WhiteCellAdjudicator",
    )
    .await
    .expect("execute MG-888 solo");

    let strait_allied = execute_coalition_campaign(
        &state,
        LaunchCoalitionScenarioReq {
            scenario_id: "rand_mg888_allied".to_string(),
            name: "MG-888 Allied Maritime & Air Defense".to_string(),
            session_purpose: SessionPurposeKind::SystemExploration,
            theater_ref: "taiwan_strait".to_string(),
            as_of_year: Some(2025),
            is_backcast: Some(false),
            historical_comparison_note: None,
            master_seed: 88801,
            campaign_ticks: Some(6),
            campaign_horizon_hours: None,
            mc_runs: Some(120),
            enable_extended_umbrella: Some(true),
            sides: vec![
                build_side_from_snapshot(
                    &snap,
                    "side_a",
                    1,
                    &["TWN", "USA", "JPN"],
                    "taiwan_strait",
                    &sea_air,
                    0.50,
                ),
                build_side_from_snapshot(
                    &snap,
                    "side_b",
                    2,
                    &["CHN"],
                    "taiwan_strait",
                    &sea_air,
                    0.55,
                ),
            ],
            neutrals: vec!["PHL".to_string()],
            tier_a_inventories_json: vec![],
        },
        "WhiteCellAdjudicator",
    )
    .await
    .expect("execute MG-888 allied");

    assert!(
        strait_allied.sweep_report.side_a_loss_ratio_p10_p50_p90[1]
            < strait_solo.sweep_report.side_a_loss_ratio_p10_p50_p90[1],
        "MG-888 directional check failed: allied maritime/air reinforcement must reduce Side A median loss ratio"
    );
    assert!(!strait_allied.sweep_report.tornado_bars.is_empty());
    assert_eq!(strait_allied.sweep_report.rdm_regret_table.len(), 3);
}
