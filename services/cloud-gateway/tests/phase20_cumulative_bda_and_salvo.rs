#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 20 (`RS-T04`, `OBS-17-3`) Monotonic Cumulative BDA Kill Counter Beyond 48-Event Ring Buffer.

use cloud_gateway::{
    live_outcome::compute_live_outcome_summary, wargame_engine::record_engagements,
    wargame_types::TheaterRuntimeState, SessionRole,
};
use sim_core::{
    DeterministicWorldEcs, EngagementTelemetryRecord, UnitEcsComponent, UnitInitSpec, Wgs84Coord,
};

#[test]
fn cumulative_bda_kills_persist_strictly_past_48_ring_buffer_evictions() {
    let mut world = DeterministicWorldEcs::new("p20-bda-60", 17);
    world.register_unit(UnitEcsComponent::new(UnitInitSpec {
        entity_id: 1,
        faction_id: 1,
        sidc_2525e: "10031000161211000000".to_string(),
        position: Wgs84Coord::new(54.0, 23.0, 60.0).expect("pos"),
        readiness_pct: 0.9,
        cohesion_pct: 0.9,
        fuel_kg: 10_000.0,
        hull_count: 20,
        munition_rounds: 200,
    }));
    world.register_unit(UnitEcsComponent::new(UnitInitSpec {
        entity_id: 2,
        faction_id: 2,
        sidc_2525e: "10061000161211000000".to_string(),
        position: Wgs84Coord::new(54.1, 23.1, 60.0).expect("pos"),
        readiness_pct: 0.9,
        cohesion_pct: 0.9,
        fuel_kg: 10_000.0,
        hull_count: 100,
        munition_rounds: 200,
    }));

    let mut meta = TheaterRuntimeState::default();
    let records: Vec<EngagementTelemetryRecord> = (0..60_u64)
        .map(|i| EngagementTelemetryRecord {
            run_id: "p20-bda-60".to_string(),
            tick_index: i + 1,
            shooter_entity_id: 1,
            target_entity_id: 2,
            munition_sku_id: "SKU-120MM-APFSDS".to_string(),
            geodesic_range_m: 3_200.0,
            hit_probability: 0.72,
            kills_inflicted: 1,
        })
        .collect();
    record_engagements(&world, &mut meta, records);

    assert_eq!(meta.bda_log.len(), 48, "ring buffer must stay capped at 48");
    assert_eq!(
        meta.cumulative_kills(1, 2),
        60,
        "cumulative kill counter must preserve all 60 kills beyond ring buffer eviction"
    );
    assert_eq!(meta.total_confirmed_kills_for(Some(1)), 60);

    let blue_live = compute_live_outcome_summary(&world, &meta, SessionRole::BlueCommand);
    assert_eq!(
        blue_live.side_b.lost_hulls, 60,
        "BlueCommand FoW enemy lost_hulls must reflect full 60 cumulative kills, not truncated 48"
    );
}
