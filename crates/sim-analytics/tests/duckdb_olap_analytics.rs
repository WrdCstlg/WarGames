#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

use sim_analytics::{
    format_sha256_hex, DuckDbTelemetryStore, MonteCarloSweepSummary, RunOutcomeRecord,
    DUCKDB_INIT_SQL,
};
use sim_core::{
    resolve_tactical_salvo, DeterministicWorldEcs, EngagementTelemetryRecord, LanchesterLaw,
    SalvoEngagementContext, SalvoWeaponProfile, SubsystemRngTag, TelemetryStore, UnitEcsComponent,
    UnitInitSpec,
};
use sim_geodesy::{GeodesicSolver, Wgs84Coord, Wgs84GeodesicSolver};
use std::collections::BTreeMap;

fn linear_quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let idx = q * ((sorted.len() - 1) as f64);
    let lo = idx.floor() as usize;
    let hi = idx.ceil() as usize;
    let frac = idx - (lo as f64);
    sorted[lo] + frac * (sorted[hi] - sorted[lo])
}

#[derive(Debug, Clone)]
struct SeedRunArtifact {
    outcome: RunOutcomeRecord,
    telemetry: Vec<EngagementTelemetryRecord>,
}

fn execute_single_seed_campaign(
    scenario_id: &str,
    run_idx: usize,
    master_seed: u64,
) -> SeedRunArtifact {
    let run_id = format!("{scenario_id}-RUN-{run_idx:02}");
    let mut world = DeterministicWorldEcs::new(&run_id, master_seed);
    let solver = Wgs84GeodesicSolver;

    let blue_origin = Wgs84Coord::new(54.1500, 22.8500, 135.0).expect("valid blue origin");
    // Derive deterministic per-seed range offset in [18 km, 36 km] using world ChaCha8Rng hierarchy
    let seed_draw = world
        .rng_hierarchy()
        .sample_u64(0, SubsystemRngTag::Kinematics as u32, 1001);
    let range_offset_m = 18_000.0 + ((seed_draw % 18_001) as f64);
    let red_origin = solver
        .direct_geodesic_point(blue_origin, 52.5, range_offset_m)
        .expect("project red origin on WGS-84 ellipsoid");

    let initial_blue_hulls = 24u32;
    let initial_red_hulls = 24u32;

    world.register_unit(UnitEcsComponent::new(UnitInitSpec {
        entity_id: 1001,
        faction_id: 1,
        sidc_2525e: "10031000161211000000".to_string(),
        position: blue_origin,
        readiness_pct: 0.95,
        cohesion_pct: 0.92,
        fuel_kg: 18_000.0,
        hull_count: initial_blue_hulls,
        munition_rounds: 180,
    }));
    world.register_unit(UnitEcsComponent::new(UnitInitSpec {
        entity_id: 2001,
        faction_id: 2,
        sidc_2525e: "10061000161211000000".to_string(),
        position: red_origin,
        readiness_pct: 0.90,
        cohesion_pct: 0.88,
        fuel_kg: 16_000.0,
        hull_count: initial_red_hulls,
        munition_rounds: 160,
    }));

    let excalibur_profile = SalvoWeaponProfile {
        munition_sku_id: "MUN-155MM-EXCALIBUR".to_string(),
        max_range_m: 45_000.0,
        base_pk: 0.72,
        defender_intercept_pk: 0.15,
        defender_intercepts_per_hull: 1,
        suppression_per_leaker: 0.06,
    };

    // Phase A: Stochastic ChaCha8Rng Hughes salvo exchange on tick 1
    world.step_tick();
    let mut salvo_rng = world.rng_hierarchy().stream_for(
        world.tick_index(),
        SubsystemRngTag::SalvoAdjudication as u32,
        1001,
    );
    let salvo_out = resolve_tactical_salvo(
        &solver,
        &mut salvo_rng,
        SalvoEngagementContext {
            shooter_pos: blue_origin,
            shooter_readiness_pct: 0.95,
            target_pos: red_origin,
            target_hulls: initial_red_hulls,
            target_suppression_pct: 0.0,
            salvo_fired: 10,
        },
        &excalibur_profile,
    );

    // Phase B: Operational RK4 Lanchester Square engagement inside DeterministicWorldEcs
    let duration_s = 75.0 + ((seed_draw % 90) as f64);
    let lanch_res = world
        .adjudicate_lanchester_engagement(
            1001,
            2001,
            LanchesterLaw::AimedSquare,
            0.0014,
            0.0010,
            duration_s,
        )
        .expect("adjudicate operational Lanchester step");
    let final_digest = world.step_tick();

    let mut telemetry = Vec::with_capacity(3);
    telemetry.push(EngagementTelemetryRecord {
        run_id: run_id.clone(),
        tick_index: 1,
        shooter_entity_id: 1001,
        target_entity_id: 2001,
        munition_sku_id: excalibur_profile.munition_sku_id.clone(),
        geodesic_range_m: salvo_out.geodesic_range_m,
        hit_probability: salvo_out.effective_hit_probability,
        kills_inflicted: salvo_out.kills_inflicted,
    });
    telemetry.extend(world.drain_engagement_telemetry());

    let blue_casualties = lanch_res.blue_hulls_lost;
    let red_casualties = lanch_res
        .red_hulls_lost
        .saturating_add(salvo_out.kills_inflicted);

    let outcome = RunOutcomeRecord {
        run_id,
        scenario_id: scenario_id.to_string(),
        master_seed,
        total_ticks: world.tick_index(),
        scale_tier: "Operational".to_string(),
        blue_casualties,
        red_casualties,
        munitions_expended: 10,
        fuel_burned_kg: world.total_fuel_burned_kg(),
        final_state_sha256: format_sha256_hex(&final_digest),
    };

    SeedRunArtifact { outcome, telemetry }
}

#[test]
fn multi_seed_world_campaign_olap_lethality_and_sweep_match_analytical_reference() {
    assert!(!DUCKDB_INIT_SQL.to_uppercase().contains("ST_DISTANCE("));

    let scenario_id = "SCEN-SUWALKI-MC-09";
    let seeds: [u64; 9] = [
        0x1001_0000_0000_0001,
        0x2002_0000_0000_0002,
        0x3003_0000_0000_0003,
        0x4004_0000_0000_0004,
        0x5005_0000_0000_0005,
        0x6006_0000_0000_0006,
        0x7007_0000_0000_0007,
        0x9009_DEAD_BEEF_CAFE, // High-bit u64 > i64::MAX
        0xFEDC_BA98_7654_3210, // High-bit u64 > i64::MAX
    ];

    let artifacts: Vec<SeedRunArtifact> = seeds
        .iter()
        .enumerate()
        .map(|(idx, &seed)| execute_single_seed_campaign(scenario_id, idx + 1, seed))
        .collect();

    let mut store_forward = DuckDbTelemetryStore::open_in_memory().expect("open forward store");
    for art in &artifacts {
        store_forward
            .append_engagement_telemetry(&art.telemetry)
            .expect("append telemetry forward");
        store_forward
            .record_run_outcome(&art.outcome)
            .expect("record outcome forward");
    }

    // Populate a second DuckDB store in reverse run order to prove insertion-order invariance
    let mut store_reverse = DuckDbTelemetryStore::open_in_memory().expect("open reverse store");
    for art in artifacts.iter().rev() {
        store_reverse
            .append_engagement_telemetry(&art.telemetry)
            .expect("append telemetry reverse");
        store_reverse
            .record_run_outcome(&art.outcome)
            .expect("record outcome reverse");
    }

    // 1. Verify single-run lethality summary and deterministic BTreeMap SKU ordering on Run 01
    let first = &artifacts[0];
    let run_summary = store_forward
        .summarize_run_lethality(&first.outcome.run_id)
        .expect("summarize_run_lethality");
    assert_eq!(run_summary.total_engagements, 3);
    let expected_run_kills: u64 = first
        .telemetry
        .iter()
        .map(|r| u64::from(r.kills_inflicted))
        .sum();
    assert_eq!(run_summary.total_kills, expected_run_kills);

    let sku_keys: Vec<String> = run_summary.by_munition_sku.keys().cloned().collect();
    assert_eq!(
        sku_keys,
        vec![
            "LANCHESTER-AIMED-SQUARE".to_string(),
            "MUN-155MM-EXCALIBUR".to_string(),
        ]
    );
    assert_eq!(
        run_summary,
        store_reverse
            .summarize_run_lethality(&first.outcome.run_id)
            .expect("reverse summarize_run_lethality")
    );

    // 2. Compute analytical reference across all 9 seeds and compare with DuckDB OLAP sweep
    let mut run_kills_vec: Vec<f64> = artifacts
        .iter()
        .map(|a| {
            a.telemetry
                .iter()
                .map(|r| f64::from(r.kills_inflicted))
                .sum()
        })
        .collect();
    run_kills_vec.sort_by(|a, b| a.total_cmp(b));

    let expected_min_kills = run_kills_vec[0];
    let expected_max_kills = *run_kills_vec.last().unwrap();
    let expected_mean_kills = run_kills_vec.iter().sum::<f64>() / (run_kills_vec.len() as f64);
    let expected_p50_kills = linear_quantile(&run_kills_vec, 0.50);
    let expected_p90_kills = linear_quantile(&run_kills_vec, 0.90);

    let expected_blue_cas: u64 = artifacts
        .iter()
        .map(|a| u64::from(a.outcome.blue_casualties))
        .sum();
    let expected_red_cas: u64 = artifacts
        .iter()
        .map(|a| u64::from(a.outcome.red_casualties))
        .sum();
    let expected_ler = (expected_red_cas as f64) / (expected_blue_cas as f64);

    let sweep_fwd: MonteCarloSweepSummary = store_forward
        .summarize_monte_carlo_sweep(scenario_id)
        .expect("forward sweep summary");
    let sweep_rev: MonteCarloSweepSummary = store_reverse
        .summarize_monte_carlo_sweep(scenario_id)
        .expect("reverse sweep summary");

    assert_eq!(sweep_fwd.run_count, 9);
    assert_eq!(sweep_fwd.total_engagements, 27);
    assert_eq!(sweep_fwd.total_blue_casualties, expected_blue_cas);
    assert_eq!(sweep_fwd.total_red_casualties, expected_red_cas);
    assert!((sweep_fwd.min_kills - expected_min_kills).abs() < 1e-9);
    assert!((sweep_fwd.max_kills - expected_max_kills).abs() < 1e-9);
    assert!((sweep_fwd.mean_kills - expected_mean_kills).abs() < 1e-9);
    assert!((sweep_fwd.p50_kills - expected_p50_kills).abs() < 1e-9);
    assert!((sweep_fwd.p90_kills - expected_p90_kills).abs() < 1e-9);
    assert!((sweep_fwd.loss_exchange_ratio - expected_ler).abs() < 1e-9);
    assert!(
        sweep_fwd.mean_geodesic_range_m >= 18_000.0 && sweep_fwd.mean_geodesic_range_m <= 36_000.0
    );

    // Insertion-order invariance check between forward and reverse DuckDB stores
    assert!((sweep_fwd.p50_kills - sweep_rev.p50_kills).abs() < 1e-12);
    assert!((sweep_fwd.p90_kills - sweep_rev.p90_kills).abs() < 1e-12);
    assert!((sweep_fwd.loss_exchange_ratio - sweep_rev.loss_exchange_ratio).abs() < 1e-12);
    assert!((sweep_fwd.mean_geodesic_range_m - sweep_rev.mean_geodesic_range_m).abs() < 1e-11);
}

#[test]
fn exact_quantiles_and_fail_closed_analytics_validation() {
    let mut store = DuckDbTelemetryStore::open_in_memory().expect("open store");
    let digest_hex = format_sha256_hex(&[0xAB; 32]);
    assert_eq!(digest_hex.len(), 64);

    // 5 controlled runs with kills [10, 20, 30, 40, 50], blue casualties sum=20, red casualties sum=130
    let fixtures = [
        ("R-1", 10u32, 2u32, 8u32),
        ("R-2", 20u32, 4u32, 16u32),
        ("R-3", 30u32, 5u32, 25u32),
        ("R-4", 40u32, 5u32, 35u32),
        ("R-5", 50u32, 4u32, 46u32),
    ];

    for (idx, (rid, kills, blue_cas, red_cas)) in fixtures.iter().enumerate() {
        store
            .append_engagement_telemetry(&[EngagementTelemetryRecord {
                run_id: (*rid).to_string(),
                tick_index: 5,
                shooter_entity_id: 10,
                target_entity_id: 20,
                munition_sku_id: "SKU-A".to_string(),
                geodesic_range_m: 10_000.0 + (idx as f64) * 1_000.0,
                hit_probability: 0.5,
                kills_inflicted: *kills,
            }])
            .unwrap();
        store
            .record_run_outcome(&RunOutcomeRecord {
                run_id: (*rid).to_string(),
                scenario_id: "SCEN-EXACT".to_string(),
                master_seed: (idx + 1) as u64,
                total_ticks: 10,
                scale_tier: "Tactical".to_string(),
                blue_casualties: *blue_cas,
                red_casualties: *red_cas,
                munitions_expended: 20,
                fuel_burned_kg: 125.5,
                final_state_sha256: digest_hex.clone(),
            })
            .unwrap();
    }

    let sweep = store.summarize_monte_carlo_sweep("SCEN-EXACT").unwrap();
    assert_eq!(sweep.run_count, 5);
    assert!((sweep.min_kills - 10.0).abs() < 1e-9);
    assert!((sweep.max_kills - 50.0).abs() < 1e-9);
    assert!((sweep.mean_kills - 30.0).abs() < 1e-9);
    assert!((sweep.p50_kills - 30.0).abs() < 1e-9);
    assert!((sweep.p90_kills - 46.0).abs() < 1e-9);
    assert!((sweep.loss_exchange_ratio - 6.5).abs() < 1e-9);
    assert!((sweep.mean_geodesic_range_m - 12_000.0).abs() < 1e-9);

    // Unseen run returns zeroed summary with empty BTreeMap
    let empty_run = store.summarize_run_lethality("NON-EXISTENT-RUN").unwrap();
    assert_eq!(empty_run.total_engagements, 0);
    assert_eq!(empty_run.by_munition_sku, BTreeMap::new());

    // Fail-closed input validation checks
    assert!(store.summarize_run_lethality("   ").is_err());
    assert!(store.summarize_monte_carlo_sweep("").is_err());
    assert!(store
        .record_run_outcome(&RunOutcomeRecord {
            run_id: "BAD-HEX".to_string(),
            scenario_id: "SCEN-EXACT".to_string(),
            master_seed: 1,
            total_ticks: 1,
            scale_tier: "Tactical".to_string(),
            blue_casualties: 0,
            red_casualties: 0,
            munitions_expended: 0,
            fuel_burned_kg: 10.0,
            final_state_sha256: "short_not_64_chars".to_string(),
        })
        .is_err());
    assert!(store
        .record_run_outcome(&RunOutcomeRecord {
            run_id: "BAD-SCALE".to_string(),
            scenario_id: "SCEN-EXACT".to_string(),
            master_seed: 1,
            total_ticks: 1,
            scale_tier: "Galactic".to_string(),
            blue_casualties: 0,
            red_casualties: 0,
            munitions_expended: 0,
            fuel_burned_kg: 10.0,
            final_state_sha256: digest_hex,
        })
        .is_err());
}
