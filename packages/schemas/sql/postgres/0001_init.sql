-- Project Polemos Canonical Operational Schema: PostgreSQL 17 + PostGIS + TimescaleDB
-- Enforces WGS-84 ellipsoid GEOGRAPHY types, MORS physical bounds, and row-level licensing hygiene.

CREATE EXTENSION IF NOT EXISTS postgis;
CREATE EXTENSION IF NOT EXISTS timescaledb;
CREATE EXTENSION IF NOT EXISTS pgcrypto;

CREATE TABLE dataset_provenance (
    provenance_id VARCHAR(64) PRIMARY KEY,
    source_name VARCHAR(128) NOT NULL,
    source_version VARCHAR(64) NOT NULL,
    source_uri TEXT NOT NULL,
    ingested_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    license_tier VARCHAR(32) NOT NULL CHECK (
        license_tier IN ('PUBLIC_DOMAIN', 'ODbL', 'CC_BY', 'NON_COMMERCIAL_RESTRICTED')
    ),
    commercial_build_allowed BOOLEAN NOT NULL,
    attribution_notice TEXT NOT NULL,
    CONSTRAINT chk_license_commercial_gate CHECK (
        NOT (license_tier = 'NON_COMMERCIAL_RESTRICTED' AND commercial_build_allowed = TRUE)
    )
);

CREATE TABLE reference_platforms (
    platform_code VARCHAR(64) PRIMARY KEY,
    display_name VARCHAR(128) NOT NULL,
    domain VARCHAR(32) NOT NULL CHECK (
        domain IN ('Land', 'Air', 'MaritimeSurface', 'Subsurface', 'Space', 'Cyber')
    ),
    mass_kg DOUBLE PRECISION NOT NULL CHECK (mass_kg > 0.0),
    max_speed_mps DOUBLE PRECISION NOT NULL CHECK (max_speed_mps >= 0.0),
    combat_range_km DOUBLE PRECISION NOT NULL CHECK (combat_range_km >= 0.0),
    fuel_cap_kg DOUBLE PRECISION NOT NULL CHECK (fuel_cap_kg >= 0.0),
    unit_replacement_cost DOUBLE PRECISION NOT NULL CHECK (unit_replacement_cost >= 0.0),
    rcs_m2_json JSONB NOT NULL,
    ir_sig_json JSONB NOT NULL,
    armor_rating_json JSONB NOT NULL,
    provenance_id VARCHAR(64) NOT NULL REFERENCES dataset_provenance(provenance_id)
);

CREATE TABLE reference_sensors (
    sensor_code VARCHAR(64) PRIMARY KEY,
    display_name VARCHAR(128) NOT NULL,
    modality VARCHAR(32) NOT NULL CHECK (
        modality IN ('RADAR', 'EO_IR', 'ESM', 'SONAR_PASSIVE', 'SONAR_ACTIVE', 'SAR_SPACE')
    ),
    max_range_km DOUBLE PRECISION NOT NULL CHECK (max_range_km > 0.0),
    fov_deg DOUBLE PRECISION NOT NULL CHECK (fov_deg > 0.0 AND fov_deg <= 360.0),
    eccm_rating DOUBLE PRECISION NOT NULL CHECK (eccm_rating BETWEEN 0.0 AND 1.0),
    provenance_id VARCHAR(64) NOT NULL REFERENCES dataset_provenance(provenance_id)
);

CREATE TABLE reference_weapons_munitions (
    munition_sku_id VARCHAR(64) PRIMARY KEY,
    display_name VARCHAR(128) NOT NULL,
    guidance_type VARCHAR(32) NOT NULL,
    kinematic_range_km DOUBLE PRECISION NOT NULL CHECK (kinematic_range_km > 0.0),
    cruise_mach DOUBLE PRECISION NOT NULL CHECK (cruise_mach > 0.0),
    pk_base DOUBLE PRECISION NOT NULL CHECK (pk_base BETWEEN 0.0 AND 1.0),
    salvo_rof_rpm DOUBLE PRECISION NOT NULL CHECK (salvo_rof_rpm > 0.0),
    cep_m DOUBLE PRECISION NOT NULL CHECK (cep_m >= 0.0),
    unit_cost DOUBLE PRECISION NOT NULL CHECK (unit_cost >= 0.0),
    production_lead_days DOUBLE PRECISION NOT NULL CHECK (production_lead_days >= 0.0),
    provenance_id VARCHAR(64) NOT NULL REFERENCES dataset_provenance(provenance_id)
);

CREATE TABLE platform_loadouts (
    platform_code VARCHAR(64) NOT NULL REFERENCES reference_platforms(platform_code),
    munition_sku_id VARCHAR(64) NOT NULL REFERENCES reference_weapons_munitions(munition_sku_id),
    magazine_qty INTEGER NOT NULL CHECK (magazine_qty >= 0),
    reload_time_s DOUBLE PRECISION NOT NULL CHECK (reload_time_s >= 0.0),
    PRIMARY KEY (platform_code, munition_sku_id)
);

CREATE TABLE orbat_templates (
    template_id VARCHAR(64) PRIMARY KEY,
    template_name VARCHAR(128) NOT NULL,
    echelon VARCHAR(32) NOT NULL,
    sidc_2525e VARCHAR(30) NOT NULL,
    default_platform_code VARCHAR(64) NOT NULL REFERENCES reference_platforms(platform_code),
    authorized_hull_count INTEGER NOT NULL CHECK (authorized_hull_count > 0),
    provenance_id VARCHAR(64) NOT NULL REFERENCES dataset_provenance(provenance_id)
);

CREATE TABLE scenarios (
    scenario_id VARCHAR(64) PRIMARY KEY,
    scenario_name VARCHAR(128) NOT NULL,
    msdl_version VARCHAR(32) NOT NULL,
    sim_epoch_utc TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    provenance_id VARCHAR(64) NOT NULL REFERENCES dataset_provenance(provenance_id)
);

CREATE TABLE scenario_units (
    unit_id BIGINT PRIMARY KEY,
    scenario_id VARCHAR(64) NOT NULL REFERENCES scenarios(scenario_id),
    faction_id INTEGER NOT NULL CHECK (faction_id > 0),
    unit_name VARCHAR(128) NOT NULL,
    sidc_2525e VARCHAR(30) NOT NULL,
    platform_code VARCHAR(64) NOT NULL REFERENCES reference_platforms(platform_code),
    hull_count INTEGER NOT NULL CHECK (hull_count >= 0),
    readiness_pct DOUBLE PRECISION NOT NULL CHECK (readiness_pct BETWEEN 0.0 AND 1.0),
    cohesion_pct DOUBLE PRECISION NOT NULL CHECK (cohesion_pct BETWEEN 0.0 AND 1.0),
    fuel_kg DOUBLE PRECISION NOT NULL CHECK (fuel_kg >= 0.0),
    geom GEOGRAPHY(PointZ, 4326) NOT NULL
);

CREATE INDEX idx_scenario_units_geom_gist ON scenario_units USING GIST (geom);

CREATE TABLE infrastructure_nodes (
    node_id BIGINT PRIMARY KEY,
    scenario_id VARCHAR(64) NOT NULL REFERENCES scenarios(scenario_id),
    node_name VARCHAR(128) NOT NULL,
    node_type VARCHAR(32) NOT NULL,
    controlling_faction_id INTEGER NOT NULL CHECK (controlling_faction_id >= 0),
    max_throughput_tons_day DOUBLE PRECISION NOT NULL CHECK (max_throughput_tons_day >= 0.0),
    structural_hp DOUBLE PRECISION NOT NULL CHECK (structural_hp BETWEEN 0.0 AND 1.0),
    geom GEOGRAPHY(PointZ, 4326) NOT NULL
);

CREATE INDEX idx_infrastructure_nodes_geom_gist ON infrastructure_nodes USING GIST (geom);

CREATE TABLE infrastructure_edges (
    edge_id BIGINT PRIMARY KEY,
    scenario_id VARCHAR(64) NOT NULL REFERENCES scenarios(scenario_id),
    source_node_id BIGINT NOT NULL REFERENCES infrastructure_nodes(node_id),
    dest_node_id BIGINT NOT NULL REFERENCES infrastructure_nodes(node_id),
    corridor_mode VARCHAR(32) NOT NULL CHECK (
        corridor_mode IN ('ROAD', 'RAIL', 'PIPELINE', 'SEA_LANE', 'AIR_CORRIDOR')
    ),
    capacity_tons_day DOUBLE PRECISION NOT NULL CHECK (capacity_tons_day >= 0.0),
    geom GEOGRAPHY(LineStringZ, 4326) NOT NULL
);

CREATE INDEX idx_infrastructure_edges_geom_gist ON infrastructure_edges USING GIST (geom);

CREATE TABLE sim_tick_states (
    sim_time TIMESTAMPTZ NOT NULL,
    run_id VARCHAR(64) NOT NULL,
    tick_index BIGINT NOT NULL CHECK (tick_index >= 0),
    entity_id BIGINT NOT NULL,
    faction_id INTEGER NOT NULL,
    readiness_pct DOUBLE PRECISION NOT NULL CHECK (readiness_pct BETWEEN 0.0 AND 1.0),
    cohesion_pct DOUBLE PRECISION NOT NULL CHECK (cohesion_pct BETWEEN 0.0 AND 1.0),
    fuel_kg DOUBLE PRECISION NOT NULL CHECK (fuel_kg >= 0.0),
    geom GEOGRAPHY(PointZ, 4326) NOT NULL,
    PRIMARY KEY (sim_time, run_id, entity_id)
);

SELECT create_hypertable('sim_tick_states', 'sim_time');

CREATE TABLE sim_combat_events (
    event_time TIMESTAMPTZ NOT NULL,
    run_id VARCHAR(64) NOT NULL,
    tick_index BIGINT NOT NULL CHECK (tick_index >= 0),
    event_id BIGINT NOT NULL,
    shooter_entity_id BIGINT NOT NULL,
    target_entity_id BIGINT NOT NULL,
    munition_sku_id VARCHAR(64) NOT NULL,
    salvo_fired INTEGER NOT NULL CHECK (salvo_fired > 0),
    kills_inflicted INTEGER NOT NULL CHECK (kills_inflicted >= 0),
    geodesic_range_m DOUBLE PRECISION NOT NULL CHECK (geodesic_range_m >= 0.0),
    PRIMARY KEY (event_time, run_id, event_id)
);

SELECT create_hypertable('sim_combat_events', 'event_time');

CREATE TABLE sim_supply_ledger (
    ledger_time TIMESTAMPTZ NOT NULL,
    run_id VARCHAR(64) NOT NULL,
    tick_index BIGINT NOT NULL CHECK (tick_index >= 0),
    edge_id BIGINT NOT NULL,
    supply_class INTEGER NOT NULL CHECK (supply_class IN (1, 3, 5, 8, 9)),
    dispatched_kg DOUBLE PRECISION NOT NULL CHECK (dispatched_kg >= 0.0),
    delivered_kg DOUBLE PRECISION NOT NULL CHECK (delivered_kg >= 0.0),
    interdicted_kg DOUBLE PRECISION NOT NULL CHECK (interdicted_kg >= 0.0),
    PRIMARY KEY (ledger_time, run_id, edge_id, supply_class)
);

SELECT create_hypertable('sim_supply_ledger', 'ledger_time');
