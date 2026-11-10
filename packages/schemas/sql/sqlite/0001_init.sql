-- Project Polemos Canonical Desktop Operational Schema: SQLite WAL + R-Tree Spatial Index
-- Enforces identical MORS physical bounds, licensing provenance gate, and R-Tree spatial triggers.

PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS dataset_provenance (
    provenance_id TEXT PRIMARY KEY,
    source_name TEXT NOT NULL,
    source_version TEXT NOT NULL,
    source_uri TEXT NOT NULL,
    ingested_at TEXT NOT NULL DEFAULT (datetime('now')),
    license_tier TEXT NOT NULL CHECK (
        license_tier IN ('PUBLIC_DOMAIN', 'ODbL', 'CC_BY', 'NON_COMMERCIAL_RESTRICTED')
    ),
    commercial_build_allowed INTEGER NOT NULL CHECK (commercial_build_allowed IN (0, 1)),
    attribution_notice TEXT NOT NULL,
    CONSTRAINT chk_license_commercial_gate CHECK (
        NOT (license_tier = 'NON_COMMERCIAL_RESTRICTED' AND commercial_build_allowed = 1)
    )
);

CREATE TABLE IF NOT EXISTS reference_platforms (
    platform_code TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    domain TEXT NOT NULL CHECK (
        domain IN ('Land', 'Air', 'MaritimeSurface', 'Subsurface', 'Space', 'Cyber')
    ),
    mass_kg REAL NOT NULL CHECK (mass_kg > 0.0),
    max_speed_mps REAL NOT NULL CHECK (max_speed_mps >= 0.0),
    combat_range_km REAL NOT NULL CHECK (combat_range_km >= 0.0),
    fuel_cap_kg REAL NOT NULL CHECK (fuel_cap_kg >= 0.0),
    unit_replacement_cost REAL NOT NULL CHECK (unit_replacement_cost >= 0.0),
    rcs_m2_json TEXT NOT NULL,
    ir_sig_json TEXT NOT NULL,
    armor_rating_json TEXT NOT NULL,
    provenance_id TEXT NOT NULL REFERENCES dataset_provenance(provenance_id)
);

CREATE TABLE IF NOT EXISTS reference_sensors (
    sensor_code TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    modality TEXT NOT NULL CHECK (
        modality IN ('RADAR', 'EO_IR', 'ESM', 'SONAR_PASSIVE', 'SONAR_ACTIVE', 'SAR_SPACE')
    ),
    max_range_km REAL NOT NULL CHECK (max_range_km > 0.0),
    fov_deg REAL NOT NULL CHECK (fov_deg > 0.0 AND fov_deg <= 360.0),
    eccm_rating REAL NOT NULL CHECK (eccm_rating BETWEEN 0.0 AND 1.0),
    provenance_id TEXT NOT NULL REFERENCES dataset_provenance(provenance_id)
);

CREATE TABLE IF NOT EXISTS reference_weapons_munitions (
    munition_sku_id TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    guidance_type TEXT NOT NULL,
    kinematic_range_km REAL NOT NULL CHECK (kinematic_range_km > 0.0),
    cruise_mach REAL NOT NULL CHECK (cruise_mach > 0.0),
    pk_base REAL NOT NULL CHECK (pk_base BETWEEN 0.0 AND 1.0),
    salvo_rof_rpm REAL NOT NULL CHECK (salvo_rof_rpm > 0.0),
    cep_m REAL NOT NULL CHECK (cep_m >= 0.0),
    unit_cost REAL NOT NULL CHECK (unit_cost >= 0.0),
    production_lead_days REAL NOT NULL CHECK (production_lead_days >= 0.0),
    provenance_id TEXT NOT NULL REFERENCES dataset_provenance(provenance_id)
);

CREATE TABLE IF NOT EXISTS platform_loadouts (
    platform_code TEXT NOT NULL REFERENCES reference_platforms(platform_code),
    munition_sku_id TEXT NOT NULL REFERENCES reference_weapons_munitions(munition_sku_id),
    magazine_qty INTEGER NOT NULL CHECK (magazine_qty >= 0),
    reload_time_s REAL NOT NULL CHECK (reload_time_s >= 0.0),
    PRIMARY KEY (platform_code, munition_sku_id)
);

CREATE TABLE IF NOT EXISTS orbat_templates (
    template_id TEXT PRIMARY KEY,
    template_name TEXT NOT NULL,
    echelon TEXT NOT NULL,
    sidc_2525e TEXT NOT NULL CHECK (length(sidc_2525e) <= 30),
    default_platform_code TEXT NOT NULL REFERENCES reference_platforms(platform_code),
    authorized_hull_count INTEGER NOT NULL CHECK (authorized_hull_count > 0),
    provenance_id TEXT NOT NULL REFERENCES dataset_provenance(provenance_id)
);

CREATE TABLE IF NOT EXISTS scenarios (
    scenario_id TEXT PRIMARY KEY,
    scenario_name TEXT NOT NULL,
    msdl_version TEXT NOT NULL,
    sim_epoch_utc TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    provenance_id TEXT NOT NULL REFERENCES dataset_provenance(provenance_id)
);

CREATE TABLE IF NOT EXISTS scenario_units (
    unit_id INTEGER PRIMARY KEY,
    scenario_id TEXT NOT NULL REFERENCES scenarios(scenario_id),
    faction_id INTEGER NOT NULL CHECK (faction_id > 0),
    unit_name TEXT NOT NULL,
    sidc_2525e TEXT NOT NULL CHECK (length(sidc_2525e) <= 30),
    platform_code TEXT NOT NULL REFERENCES reference_platforms(platform_code),
    hull_count INTEGER NOT NULL CHECK (hull_count >= 0),
    readiness_pct REAL NOT NULL CHECK (readiness_pct BETWEEN 0.0 AND 1.0),
    cohesion_pct REAL NOT NULL CHECK (cohesion_pct BETWEEN 0.0 AND 1.0),
    fuel_kg REAL NOT NULL CHECK (fuel_kg >= 0.0),
    lat_deg REAL NOT NULL CHECK (lat_deg BETWEEN -90.0 AND 90.0),
    lon_deg REAL NOT NULL CHECK (lon_deg BETWEEN -180.0 AND 180.0),
    alt_m REAL NOT NULL CHECK (alt_m >= -15000.0)
);

CREATE VIRTUAL TABLE IF NOT EXISTS rtree_scenario_units USING rtree(
    unit_id,
    min_lon, max_lon,
    min_lat, max_lat
);

CREATE TRIGGER IF NOT EXISTS trg_scenario_units_rtree_insert
AFTER INSERT ON scenario_units
BEGIN
    INSERT INTO rtree_scenario_units (unit_id, min_lon, max_lon, min_lat, max_lat)
    VALUES (NEW.unit_id, NEW.lon_deg, NEW.lon_deg, NEW.lat_deg, NEW.lat_deg);
END;

CREATE TRIGGER IF NOT EXISTS trg_scenario_units_rtree_update
AFTER UPDATE ON scenario_units
BEGIN
    UPDATE rtree_scenario_units
    SET min_lon = NEW.lon_deg,
        max_lon = NEW.lon_deg,
        min_lat = NEW.lat_deg,
        max_lat = NEW.lat_deg
    WHERE unit_id = NEW.unit_id;
END;

CREATE TRIGGER IF NOT EXISTS trg_scenario_units_rtree_delete
AFTER DELETE ON scenario_units
BEGIN
    DELETE FROM rtree_scenario_units WHERE unit_id = OLD.unit_id;
END;

CREATE TABLE IF NOT EXISTS infrastructure_nodes (
    node_id INTEGER PRIMARY KEY,
    scenario_id TEXT NOT NULL REFERENCES scenarios(scenario_id),
    node_name TEXT NOT NULL,
    node_type TEXT NOT NULL,
    controlling_faction_id INTEGER NOT NULL CHECK (controlling_faction_id >= 0),
    max_throughput_tons_day REAL NOT NULL CHECK (max_throughput_tons_day >= 0.0),
    structural_hp REAL NOT NULL CHECK (structural_hp BETWEEN 0.0 AND 1.0),
    lat_deg REAL NOT NULL CHECK (lat_deg BETWEEN -90.0 AND 90.0),
    lon_deg REAL NOT NULL CHECK (lon_deg BETWEEN -180.0 AND 180.0),
    alt_m REAL NOT NULL CHECK (alt_m >= -15000.0)
);

CREATE VIRTUAL TABLE IF NOT EXISTS rtree_infrastructure_nodes USING rtree(
    node_id,
    min_lon, max_lon,
    min_lat, max_lat
);

CREATE TRIGGER IF NOT EXISTS trg_infra_nodes_rtree_insert
AFTER INSERT ON infrastructure_nodes
BEGIN
    INSERT INTO rtree_infrastructure_nodes (node_id, min_lon, max_lon, min_lat, max_lat)
    VALUES (NEW.node_id, NEW.lon_deg, NEW.lon_deg, NEW.lat_deg, NEW.lat_deg);
END;

CREATE TRIGGER IF NOT EXISTS trg_infra_nodes_rtree_update
AFTER UPDATE ON infrastructure_nodes
BEGIN
    UPDATE rtree_infrastructure_nodes
    SET min_lon = NEW.lon_deg,
        max_lon = NEW.lon_deg,
        min_lat = NEW.lat_deg,
        max_lat = NEW.lat_deg
    WHERE node_id = NEW.node_id;
END;

CREATE TRIGGER IF NOT EXISTS trg_infra_nodes_rtree_delete
AFTER DELETE ON infrastructure_nodes
BEGIN
    DELETE FROM rtree_infrastructure_nodes WHERE node_id = OLD.node_id;
END;
