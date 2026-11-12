-- Project Polemos Phase 9 Migration 0002 (DuckDB OLAP): Provenance Redistribution & Storage Gate
-- Enforces identical license_tier, chk_license_commercial_gate, and chk_redistribution_gate
-- invariants inside DuckDB analytical and CSV import sessions (GW-T01 / GWS-2).

CREATE TABLE IF NOT EXISTS dataset_provenance (
    provenance_id VARCHAR PRIMARY KEY,
    source_name VARCHAR NOT NULL,
    source_version VARCHAR NOT NULL,
    source_uri VARCHAR NOT NULL,
    ingested_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    license_tier VARCHAR NOT NULL CHECK (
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
    commercial_build_allowed BOOLEAN NOT NULL,
    redistribution_allowed BOOLEAN NOT NULL DEFAULT FALSE,
    storage_scope VARCHAR NOT NULL DEFAULT 'LOCAL_ONLY' CHECK (
        storage_scope IN ('BUNDLED', 'LOCAL_ONLY')
    ),
    sha256_hex VARCHAR(64) NOT NULL,
    attribution_notice VARCHAR NOT NULL,
    CONSTRAINT chk_license_commercial_gate CHECK (
        NOT (
            license_tier IN (
                'NON_COMMERCIAL_RESTRICTED',
                'PERMISSION_REQUIRED',
                'PROPRIETARY_SUBSCRIPTION'
            )
            AND commercial_build_allowed = TRUE
        )
    ),
    CONSTRAINT chk_redistribution_gate CHECK (
        NOT (
            license_tier IN (
                'NON_COMMERCIAL_RESTRICTED',
                'PERMISSION_REQUIRED',
                'PROPRIETARY_SUBSCRIPTION'
            )
            AND (redistribution_allowed = TRUE OR storage_scope = 'BUNDLED')
        )
    )
);
