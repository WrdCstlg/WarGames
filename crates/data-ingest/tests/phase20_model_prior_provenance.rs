#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 20 (`RS-T02`, `OBS-18-2`, `OBS-18-4`) ModelPrior epistemic provenance verification.

use data_ingest::FrozenForceSnapshot;
use polemos_schemas::{
    resolve_competing_sourced_values, validate_sourced_value_json, DataSourceTier,
    SelectionRuleKind, SourceConfidence, SourcedValue,
};

#[test]
fn model_prior_ranks_strictly_below_all_empirical_tiers_without_averaging() {
    assert_eq!(DataSourceTier::ModelPrior.precedence_rank(), 0);
    assert!(
        DataSourceTier::ModelPrior.precedence_rank() < DataSourceTier::Bundled.precedence_rank()
    );
    assert!(
        DataSourceTier::Bundled.precedence_rank()
            < DataSourceTier::AnalystAuthored.precedence_rank()
    );
    assert!(
        DataSourceTier::AnalystAuthored.precedence_rank()
            < DataSourceTier::LocalImport.precedence_rank()
    );
    assert!(
        DataSourceTier::LocalImport.precedence_rank()
            < DataSourceTier::InstitutionImport.precedence_rank()
    );

    let raw_prior = r#"{
        "value": 0.42, "low": 0.32, "high": 0.52,
        "source_id": "SRC-POLEMOS-MODEL-PRIOR",
        "locator": "MODEL-ASSUMPTION-D019-THRESHOLD#USA",
        "retrieved_on": "2026-11-21",
        "confidence": "Likely",
        "tier": "MODEL_PRIOR",
        "as_of_year": 2025
    }"#;
    let prior = validate_sourced_value_json(raw_prior).expect("valid MODEL_PRIOR SourcedValue");
    assert_eq!(prior.tier, DataSourceTier::ModelPrior);

    let empirical = SourcedValue {
        value: 0.36,
        low: 0.30,
        high: 0.44,
        source_id: "SRC-EMPIRICAL-STUDY".to_string(),
        locator: "table-2".to_string(),
        retrieved_on: "2026-11-21".to_string(),
        confidence: SourceConfidence::High,
        tier: DataSourceTier::Bundled,
        as_of_year: Some(2024),
        notes: None,
    };

    let resolved = resolve_competing_sourced_values(
        &[prior.clone(), empirical.clone()],
        SelectionRuleKind::TierPrecedenceMostRecent,
    )
    .expect("resolve competing");
    assert_eq!(resolved.tier, DataSourceTier::Bundled);
    assert_eq!(resolved.source_id, "SRC-EMPIRICAL-STUDY");
    assert!((resolved.value - 0.36).abs() < 1e-9);

    let envelope = resolve_competing_sourced_values(
        &[prior, empirical],
        SelectionRuleKind::EnvelopeSpanningAllSources,
    )
    .expect("resolve envelope");
    assert_eq!(envelope.tier, DataSourceTier::Bundled);
    assert!((envelope.low - 0.30).abs() < 1e-9);
    assert!((envelope.high - 0.52).abs() < 1e-9);
}

#[test]
fn bundled_snapshot_tags_all_existential_thresholds_as_model_prior_and_cleans_unchecked_citations()
{
    for year in [2021_u16, 2025_u16] {
        let snap = FrozenForceSnapshot::from_embedded_bundled(year)
            .expect("embedded bundled snapshot must validate");
        assert_eq!(snap.countries.len(), 171);

        let prior_ds = snap
            .manifest
            .datasets
            .iter()
            .find(|d| d.dataset_id == "SRC-POLEMOS-MODEL-PRIOR")
            .expect("manifest must register SRC-POLEMOS-MODEL-PRIOR");
        assert_eq!(prior_ds.license_tier, "CC0");
        assert!(!prior_ds.commercial_build_allowed);
        assert!(prior_ds.redistribution_allowed);
        assert_eq!(prior_ds.storage_scope, "BUNDLED");

        for (iso3, prof) in &snap.countries {
            let thr = &prof.deterrence_posture.existential_threat_threshold;
            assert_eq!(
                thr.tier,
                DataSourceTier::ModelPrior,
                "{iso3} ({year}) threshold must be MODEL_PRIOR"
            );
            assert_eq!(
                thr.confidence,
                SourceConfidence::Low,
                "{iso3} ({year}) MODEL_PRIOR threshold must carry Low confidence (OBS-20-15)"
            );
            assert_eq!(
                thr.source_id, "SRC-POLEMOS-MODEL-PRIOR",
                "{iso3} ({year}) threshold source_id must be SRC-POLEMOS-MODEL-PRIOR"
            );
            assert!(
                !prof.deterrence_posture.doctrine_note.contains("RR-2341-A"),
                "{iso3} ({year}) doctrine_note still contains unchecked RR-2341-A"
            );
            assert!(
                !prof.deterrence_posture.doctrine_note.contains("RR-3144"),
                "{iso3} ({year}) doctrine_note still contains unchecked RR-3144"
            );
        }
    }
}
