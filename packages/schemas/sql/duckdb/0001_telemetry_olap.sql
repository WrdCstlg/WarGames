-- Project Polemos Canonical OLAP Analytical Schema: DuckDB Columnar Store
-- Note: DuckDB Spatial lacks a spherical geography type. All geographic distances stored here
-- (`geodesic_range_m`) MUST be precomputed upstream on the WGS-84 ellipsoid in `sim-geodesy` or PostGIS.
-- Do NOT invoke planar ST_Distance on geographic lat/lon coordinates in DuckDB.

CREATE TABLE IF NOT EXISTS mc_run_metadata (
    run_id VARCHAR PRIMARY KEY,
    scenario_id VARCHAR NOT NULL,
    master_seed UBIGINT NOT NULL,
    total_ticks UBIGINT NOT NULL,
    scale_tier VARCHAR NOT NULL CHECK (scale_tier IN ('Tactical', 'Operational', 'Strategic')),
    started_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    final_state_sha256 VARCHAR(64) NOT NULL
);

CREATE TABLE IF NOT EXISTS mc_tick_attrition (
    run_id VARCHAR NOT NULL,
    tick_index UBIGINT NOT NULL,
    faction_id USMALLINT NOT NULL,
    domain VARCHAR NOT NULL,
    active_hulls UINTEGER NOT NULL CHECK (active_hulls >= 0),
    hulls_lost_tick UINTEGER NOT NULL CHECK (hulls_lost_tick >= 0),
    mean_readiness_pct DOUBLE NOT NULL CHECK (mean_readiness_pct BETWEEN 0.0 AND 1.0),
    mean_cohesion_pct DOUBLE NOT NULL CHECK (mean_cohesion_pct BETWEEN 0.0 AND 1.0),
    PRIMARY KEY (run_id, tick_index, faction_id, domain)
);

CREATE TABLE IF NOT EXISTS mc_munition_burn (
    run_id VARCHAR NOT NULL,
    tick_index UBIGINT NOT NULL,
    faction_id USMALLINT NOT NULL,
    munition_sku_id VARCHAR NOT NULL,
    rounds_expended UINTEGER NOT NULL CHECK (rounds_expended >= 0),
    remaining_stockpile UINTEGER NOT NULL CHECK (remaining_stockpile >= 0),
    replacement_cost_usd DOUBLE NOT NULL CHECK (replacement_cost_usd >= 0.0),
    PRIMARY KEY (run_id, tick_index, faction_id, munition_sku_id)
);

CREATE TABLE IF NOT EXISTS mc_engagement_telemetry (
    run_id VARCHAR NOT NULL,
    tick_index UBIGINT NOT NULL,
    shooter_entity_id UBIGINT NOT NULL,
    target_entity_id UBIGINT NOT NULL,
    munition_sku_id VARCHAR NOT NULL,
    geodesic_range_m DOUBLE NOT NULL CHECK (geodesic_range_m >= 0.0),
    hit_probability DOUBLE NOT NULL CHECK (hit_probability BETWEEN 0.0 AND 1.0),
    kills_inflicted UINTEGER NOT NULL CHECK (kills_inflicted >= 0)
);
