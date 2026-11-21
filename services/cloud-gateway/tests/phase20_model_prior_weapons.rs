#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Phase 20 (`RS-T02`, `OBS-18-2`) weapons catalog ModelPrior provenance audit.

use cloud_gateway::weapons_catalog::conventional_weapons_catalog;
use polemos_schemas::DataSourceTier;

#[test]
fn weapons_catalog_base_pk_uses_model_prior_not_unchecked_rand_citation() {
    let catalog = conventional_weapons_catalog();
    assert!(
        catalog.len() >= 15,
        "expected at least 15 conventional weapons"
    );
    for w in &catalog {
        assert_eq!(
            w.base_pk_sourced.tier,
            DataSourceTier::ModelPrior,
            "SKU {} base_pk_sourced must use DataSourceTier::ModelPrior",
            w.sku
        );
        assert_eq!(
            w.base_pk_sourced.source_id, "SRC-POLEMOS-MODEL-PRIOR",
            "SKU {} base_pk_sourced must reference SRC-POLEMOS-MODEL-PRIOR",
            w.sku
        );
        assert!(
            !w.base_pk_sourced.source_id.contains("MG888"),
            "SKU {} still cites unchecked MG888",
            w.sku
        );
    }
}
