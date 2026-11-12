-- Project Polemos Phase 9 Migration 0002 (SQLite WAL): Provenance Redistribution & Storage Gate
-- Uses SQLite canonical table-rebuild pattern to widen license_tier CHECK bounds while adding
-- redistribution_allowed, storage_scope, and chk_redistribution_gate (GW-T01 / GWS-2).

PRAGMA foreign_keys = OFF;

CREATE TABLE dataset_provenance_v2 (
    provenance_id TEXT PRIMARY KEY,
    source_name TEXT NOT NULL,
    source_version TEXT NOT NULL,
    source_uri TEXT NOT NULL,
    ingested_at TEXT NOT NULL DEFAULT (datetime('now')),
    license_tier TEXT NOT NULL CHECK (
        license_tier IN (
            'PUBLIC_DOMAIN',
            'CC0',
            'ODbL',
            'CC_BY',
            'CC_BY_SA',
            'NON_COMMERCIAL_RESTRICTED',
            'PERMISSION_REQUIRED',
            'PROPRIETARY_SUBSCRIPTION'
        )
    ),
    commercial_build_allowed INTEGER NOT NULL CHECK (commercial_build_allowed IN (0, 1)),
    redistribution_allowed INTEGER NOT NULL DEFAULT 0 CHECK (redistribution_allowed IN (0, 1)),
    storage_scope TEXT NOT NULL DEFAULT 'LOCAL_ONLY' CHECK (storage_scope IN ('BUNDLED', 'LOCAL_ONLY')),
    attribution_notice TEXT NOT NULL,
    CONSTRAINT chk_license_commercial_gate CHECK (
        NOT (
            license_tier IN (
                'NON_COMMERCIAL_RESTRICTED',
                'PERMISSION_REQUIRED',
                'PROPRIETARY_SUBSCRIPTION'
            )
            AND commercial_build_allowed = 1
        )
    ),
    CONSTRAINT chk_redistribution_gate CHECK (
        NOT (
            license_tier IN (
                'NON_COMMERCIAL_RESTRICTED',
                'PERMISSION_REQUIRED',
                'PROPRIETARY_SUBSCRIPTION'
            )
            AND (redistribution_allowed = 1 OR storage_scope = 'BUNDLED')
        )
    )
);

INSERT INTO dataset_provenance_v2 (
    provenance_id,
    source_name,
    source_version,
    source_uri,
    ingested_at,
    license_tier,
    commercial_build_allowed,
    redistribution_allowed,
    storage_scope,
    attribution_notice
)
SELECT
    provenance_id,
    source_name,
    source_version,
    source_uri,
    ingested_at,
    license_tier,
    commercial_build_allowed,
    CASE WHEN license_tier IN ('PUBLIC_DOMAIN', 'CC0', 'ODbL', 'CC_BY', 'CC_BY_SA') THEN 1 ELSE 0 END,
    CASE WHEN license_tier IN ('PUBLIC_DOMAIN', 'CC0', 'ODbL', 'CC_BY', 'CC_BY_SA') THEN 'BUNDLED' ELSE 'LOCAL_ONLY' END,
    attribution_notice
FROM dataset_provenance;

DROP TABLE dataset_provenance;
ALTER TABLE dataset_provenance_v2 RENAME TO dataset_provenance;

PRAGMA foreign_keys = ON;
