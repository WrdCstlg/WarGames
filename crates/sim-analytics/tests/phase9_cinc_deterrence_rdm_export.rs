//! Phase 9 `GW-T04` Verification: COW CINC, Open Composite Index, Boulding WGS-84 LSG,
//! `D-019` Existential Nuclear Deterrence Non-Capitulation, Sensitivity/RDM, and DuckDB Parquet/CSV Export.

use polemos_schemas::{
    CountryProfile, DataSourceTier, DeterrencePosture, DeterrencePostureKind,
    MilitaryCapabilityRealm, NationalPerformanceRealm, NationalResourcesRealm, SourceConfidence,
    SourcedValue,
};
use sim_analytics::{
    compute_boulding_lsg_multiplier, compute_cow_cinc_shares, compute_open_composite_index,
    evaluate_trial_realization, export_country_balance_csv_and_parquet,
    run_coalition_analytical_sweep, CampaignRegimeOutcome, CowNmcSixIndicators,
    DuckDbTelemetryStore, OpenIndexWeights, RunOutcomeRecord, SideAnalyticalInputs, TriBand,
    TrialSideRealization,
};
use sim_geodesy::Wgs84Coord;

fn sv(v: f64, lo: f64, hi: f64) -> SourcedValue {
    SourcedValue {
        value: v,
        low: lo,
        high: hi,
        source_id: "SRC-CIA-WFB-2026".to_string(),
        locator: "test-fixture".to_string(),
        retrieved_on: "2026-11-12".to_string(),
        confidence: SourceConfidence::High,
        tier: DataSourceTier::Bundled,
        as_of_year: Some(2025),
        notes: None,
    }
}

fn sample_profile(
    iso3: &str,
    gdp: f64,
    pop: f64,
    pers: f64,
    rdy: f64,
    posture: DeterrencePostureKind,
) -> CountryProfile {
    CountryProfile {
        iso3: iso3.to_string(),
        name: format!("State {iso3}"),
        region: "Global".to_string(),
        cow_ccode: Some(2),
        gw_code: Some(2),
        capital_lat_deg: 38.9,
        capital_lon_deg: -77.0,
        as_of_year: 2025,
        is_stale_snapshot: false,
        national_resources: NationalResourcesRealm {
            population: sv(pop, pop * 0.98, pop * 1.02),
            gdp_usd: sv(gdp, gdp * 0.95, gdp * 1.05),
            urban_population: None,
            iron_steel_tons: None,
            primary_energy_pec: None,
        },
        national_performance: NationalPerformanceRealm {
            mobilization_capacity: sv(0.75, 0.65, 0.85),
            c2_readiness_index: sv(rdy, rdy * 0.9, (rdy * 1.05).min(1.0)),
        },
        military_capability: MilitaryCapabilityRealm {
            active_personnel: sv(pers, pers * 0.95, pers * 1.05),
            reserve_personnel: None,
            military_expenditure_usd: None,
            military_expenditure_pct_gdp: sv(3.2, 3.0, 3.5),
            cinc_score: None,
        },
        service_branches: vec![
            "Army".to_string(),
            "Navy".to_string(),
            "AirForce".to_string(),
        ],
        deterrence_posture: DeterrencePosture {
            posture,
            umbrella_guarantor_iso3: None,
            existential_threat_threshold: sv(0.42, 0.35, 0.50),
            doctrine_note: "Conventional-only model with existential threshold".to_string(),
            source_id: "SRC-RAND-RR3144".to_string(),
            locator: "10.7249/RR3144".to_string(),
            retrieved_on: "2026-11-12".to_string(),
        },
        competing_estimates: Vec::new(),
    }
}

#[test]
fn verifies_cow_cinc_exact_shares_open_composite_index_and_boulding_wgs84_lsg() {
    let nmc = vec![
        CowNmcSixIndicators {
            iso3: "USA".to_string(),
            total_pop: 335_000.0,
            urban_pop: 278_000.0,
            iron_steel: 81_000.0,
            primary_energy: 2_200_000.0,
            mil_personnel: 1_328.0,
            mil_expenditure: 880_000.0,
        },
        CowNmcSixIndicators {
            iso3: "CHN".to_string(),
            total_pop: 1_410_000.0,
            urban_pop: 910_000.0,
            iron_steel: 1_019_000.0,
            primary_energy: 3_800_000.0,
            mil_personnel: 2_035.0,
            mil_expenditure: 296_000.0,
        },
        CowNmcSixIndicators {
            iso3: "POL".to_string(),
            total_pop: 38_000.0,
            urban_pop: 23_000.0,
            iron_steel: 8_000.0,
            primary_energy: 105_000.0,
            mil_personnel: 202.0,
            mil_expenditure: 35_000.0,
        },
    ];
    let cinc_map = compute_cow_cinc_shares(&nmc).expect("valid CINC");
    let sum_cinc: f64 = cinc_map.values().map(|c| c.cinc).sum();
    assert!(
        (sum_cinc - 1.0).abs() < 1e-9,
        "COW CINC shares must sum to 1.0, got {sum_cinc}"
    );
    // Exact manual check on POL iron_steel share: 8000 / 1108000 = 0.0072202166...
    assert!((cinc_map["POL"].irst_share - (8_000.0 / 1_108_000.0)).abs() < 1e-9);

    let profiles = vec![
        sample_profile(
            "USA",
            27e12,
            335e6,
            1.32e6,
            0.92,
            DeterrencePostureKind::IndependentDeterrent,
        ),
        sample_profile(
            "POL",
            0.85e12,
            38e6,
            0.21e6,
            0.84,
            DeterrencePostureKind::ExtendedUmbrella,
        ),
    ];
    let default_rows =
        compute_open_composite_index(&profiles, &OpenIndexWeights::default()).expect("open index");
    assert_eq!(default_rows[0].iso3, "USA");
    assert!(default_rows[0].open_composite_score > default_rows[1].open_composite_score);

    let dc = Wgs84Coord::new(38.9072, -77.0369, 0.0).unwrap();
    let tokyo = Wgs84Coord::new(35.6762, 139.6503, 0.0).unwrap();
    let taiwan_strait = Wgs84Coord::new(24.35, 120.45, 0.0).unwrap();
    let (dc_km, dc_lsg) = compute_boulding_lsg_multiplier(dc, taiwan_strait, 0.08).unwrap();
    let (tyo_km, tyo_lsg) = compute_boulding_lsg_multiplier(tokyo, taiwan_strait, 0.08).unwrap();
    assert!(dc_km > 12_000.0 && tyo_km < 2_500.0);
    assert!(
        tyo_lsg > dc_lsg,
        "closer theater staging must preserve higher LSG multiplier"
    );
}

#[test]
fn verifies_d019_existential_nuclear_deterrence_non_capitulation_and_deterministic_rdm_sweep() {
    // Overwhelming Side A conventional advantage (3.0x power), Side B threshold = 0.40:
    // 1. When Side B is ConventionalOnly -> SideAConventionalAdvantage
    let (_, loss_b_conv, reg_conv, sh_conv) = evaluate_trial_realization(
        TrialSideRealization {
            power: 300.0,
            breakpoint: 0.45,
            existential_threshold: 0.40,
            nuclear_backed: false,
        },
        TrialSideRealization {
            power: 100.0,
            breakpoint: 0.45,
            existential_threshold: 0.40,
            nuclear_backed: false,
        },
    );
    assert!(loss_b_conv > 0.55);
    assert_eq!(reg_conv, CampaignRegimeOutcome::SideAConventionalAdvantage);
    assert!(sh_conv.abs() < 1e-9);

    // 2. When Side B holds IndependentDeterrent (`D-019`) -> refuses conventional capitulation!
    let (_, loss_b_nuc, reg_nuc, sh_nuc) = evaluate_trial_realization(
        TrialSideRealization {
            power: 300.0,
            breakpoint: 0.45,
            existential_threshold: 0.40,
            nuclear_backed: false,
        },
        TrialSideRealization {
            power: 100.0,
            breakpoint: 0.45,
            existential_threshold: 0.40,
            nuclear_backed: true,
        },
    );
    assert!(loss_b_nuc > 0.55);
    assert_eq!(
        reg_nuc,
        CampaignRegimeOutcome::ExistentialDeterrenceStandoff,
        "nuclear-backed state crossing existential threshold must enter ExistentialDeterrenceStandoff"
    );
    assert!(sh_nuc >= 0.99);

    let side_a = SideAnalyticalInputs {
        side_id: "SIDE_A".to_string(),
        committed_combat_power: TriBand {
            low: 240.0,
            mode: 300.0,
            high: 350.0,
        },
        readiness: TriBand {
            low: 0.80,
            mode: 0.90,
            high: 0.95,
        },
        salvo_pk: TriBand {
            low: 0.65,
            mode: 0.75,
            high: 0.85,
        },
        interoperability: TriBand {
            low: 0.85,
            mode: 0.92,
            high: 0.98,
        },
        will_to_fight_breakpoint: TriBand {
            low: 0.40,
            mode: 0.50,
            high: 0.60,
        },
        existential_threat_threshold: TriBand {
            low: 0.40,
            mode: 0.45,
            high: 0.55,
        },
        deterrence_posture: DeterrencePostureKind::IndependentDeterrent,
        enable_extended_umbrella: true,
    };
    let side_b = SideAnalyticalInputs {
        side_id: "SIDE_B".to_string(),
        committed_combat_power: TriBand {
            low: 90.0,
            mode: 110.0,
            high: 135.0,
        },
        readiness: TriBand {
            low: 0.70,
            mode: 0.80,
            high: 0.88,
        },
        salvo_pk: TriBand {
            low: 0.55,
            mode: 0.68,
            high: 0.76,
        },
        interoperability: TriBand {
            low: 0.80,
            mode: 0.90,
            high: 0.95,
        },
        will_to_fight_breakpoint: TriBand {
            low: 0.35,
            mode: 0.45,
            high: 0.55,
        },
        existential_threat_threshold: TriBand {
            low: 0.38,
            mode: 0.42,
            high: 0.48,
        },
        deterrence_posture: DeterrencePostureKind::IndependentDeterrent,
        enable_extended_umbrella: true,
    };

    let rep1 = run_coalition_analytical_sweep(&side_a, &side_b, 2026_0904, 128).unwrap();
    let rep2 = run_coalition_analytical_sweep(&side_a, &side_b, 2026_0904, 128).unwrap();
    assert_eq!(
        rep1, rep2,
        "ChaCha8Rng sweep must be bit-identical across runs"
    );
    assert!(rep1.deterrence_summary.existential_standoff_probability > 0.80);
    assert_eq!(rep1.tornado_bars.len(), 5);
    assert!(rep1.tornado_bars[0].swing_magnitude >= rep1.tornado_bars[4].swing_magnitude);
    assert_eq!(rep1.rdm_regret_table.len(), 3);
}

#[test]
fn exports_mc_summaries_and_static_balance_to_csv_and_parquet_via_duckdb() {
    let mut store = DuckDbTelemetryStore::open_in_memory().unwrap();
    store
        .record_run_outcome(&RunOutcomeRecord {
            run_id: "run-exp-01".to_string(),
            scenario_id: "scen-phase9".to_string(),
            master_seed: 42,
            total_ticks: 30,
            scale_tier: "Operational".to_string(),
            blue_casualties: 12,
            red_casualties: 19,
            munitions_expended: 140,
            fuel_burned_kg: 4_250.5,
            final_state_sha256: "a".repeat(64),
        })
        .unwrap();

    let tmp_dir = std::env::temp_dir().join(format!("polemos_gwt04_{}", std::process::id()));
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let mc_csv = tmp_dir.join("mc_runs.csv");
    let mc_pq = tmp_dir.join("mc_runs.parquet");
    let bal_csv = tmp_dir.join("balance.csv");
    let bal_pq = tmp_dir.join("balance.parquet");

    assert_eq!(
        store
            .export_mc_summaries_csv("scen-phase9", &mc_csv)
            .unwrap(),
        1
    );
    assert_eq!(
        store
            .export_mc_summaries_parquet("scen-phase9", &mc_pq)
            .unwrap(),
        1
    );

    let profiles = vec![
        sample_profile(
            "USA",
            27e12,
            335e6,
            1.32e6,
            0.92,
            DeterrencePostureKind::IndependentDeterrent,
        ),
        sample_profile(
            "JPN",
            4.2e12,
            124e6,
            0.25e6,
            0.88,
            DeterrencePostureKind::ExtendedUmbrella,
        ),
    ];
    let rows = compute_open_composite_index(&profiles, &OpenIndexWeights::default()).unwrap();
    assert_eq!(
        export_country_balance_csv_and_parquet(&rows, &bal_csv, &bal_pq).unwrap(),
        2
    );

    assert!(std::fs::metadata(&mc_csv).unwrap().len() > 40);
    assert!(std::fs::metadata(&mc_pq).unwrap().len() > 100);
    assert!(std::fs::metadata(&bal_csv).unwrap().len() > 60);
    assert!(std::fs::metadata(&bal_pq).unwrap().len() > 100);

    let pq_str = bal_pq.to_str().unwrap().replace('\\', "/");
    let roundtrip_cnt: i64 = store
        .connection()
        .query_row(
            &format!("SELECT CAST(COUNT(*) AS BIGINT) FROM read_parquet('{pq_str}')"),
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(roundtrip_cnt, 2);
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
