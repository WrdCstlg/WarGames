-- Project Polemos Phase 9 Migration 0002 (PostgreSQL 17): Provenance Redistribution & Storage Gate
-- Extends license_tier enum, adds redistribution_allowed and storage_scope, and enforces
-- chk_license_commercial_gate (D-016) plus chk_redistribution_gate (GW-T01 / GWS-2).

ALTER TABLE dataset_provenance DROP CONSTRAINT IF EXISTS dataset_provenance_license_tier_check;
ALTER TABLE dataset_provenance DROP CONSTRAINT IF EXISTS chk_license_commercial_gate;

ALTER TABLE dataset_provenance
    ADD COLUMN redistribution_allowed BOOLEAN NOT NULL DEFAULT FALSE;

ALTER TABLE dataset_provenance
    ADD COLUMN storage_scope VARCHAR(32) NOT NULL DEFAULT 'LOCAL_ONLY';

ALTER TABLE dataset_provenance
    ADD CONSTRAINT chk_dataset_provenance_license_tier CHECK (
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
    );

ALTER TABLE dataset_provenance
    ADD CONSTRAINT chk_dataset_provenance_storage_scope CHECK (
        storage_scope IN ('BUNDLED', 'LOCAL_ONLY')
    );

ALTER TABLE dataset_provenance
    ADD CONSTRAINT chk_license_commercial_gate CHECK (
        NOT (
            license_tier IN (
                'NON_COMMERCIAL_RESTRICTED',
                'PERMISSION_REQUIRED',
                'PROPRIETARY_SUBSCRIPTION'
            )
            AND commercial_build_allowed = TRUE
        )
    );

ALTER TABLE dataset_provenance
    ADD CONSTRAINT chk_redistribution_gate CHECK (
        NOT (
            license_tier IN (
                'NON_COMMERCIAL_RESTRICTED',
                'PERMISSION_REQUIRED',
                'PROPRIETARY_SUBSCRIPTION'
            )
            AND (redistribution_allowed = TRUE OR storage_scope = 'BUNDLED')
        )
    );
