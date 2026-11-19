//! Phase 18 citation integrity (`OBS-17-4`): the bundled Tier B JSON embedded into `data-ingest`
//! must label the `D-019` existential threshold as a model assumption, not as RAND RR-3144.

use data_ingest::snapshot::{EMBEDDED_COUNTRIES_JSON, EMBEDDED_MANIFEST_JSON};

/// Lists every required phrase missing from `text` and every forbidden phrase still present.
fn citation_violations(text: &str, required: &[&str], forbidden: &[&str]) -> Vec<String> {
    let mut violations = Vec::new();
    for &phrase in required {
        if !text.contains(phrase) {
            violations.push(format!("missing `{phrase}`"));
        }
    }
    for &phrase in forbidden {
        let hits = text.matches(phrase).count();
        if hits > 0 {
            violations.push(format!("still contains `{phrase}` ({hits}x)"));
        }
    }
    violations
}

// Given the embedded countries JSON, When searched, Then threshold locators read
// MODEL-ASSUMPTION-D019-THRESHOLD#<ISO3> and nothing cites RR-3144 or RR3144.
#[test]
fn given_embedded_countries_json_when_searched_then_thresholds_are_model_assumptions() {
    let violations = citation_violations(
        EMBEDDED_COUNTRIES_JSON,
        &["MODEL-ASSUMPTION-D019-THRESHOLD#"],
        &["RR-3144", "RR3144"],
    );
    assert!(
        violations.is_empty(),
        "embedded countries_tier_b.json citation violations: {violations:?}"
    );
}

// Given the embedded manifest JSON, When searched, Then no attribution notice cites RR-3144.
#[test]
fn given_embedded_manifest_json_when_searched_then_no_notice_cites_rr_3144() {
    let violations = citation_violations(EMBEDDED_MANIFEST_JSON, &[], &["RR-3144"]);
    assert!(
        violations.is_empty(),
        "embedded manifest.json citation violations: {violations:?}"
    );
}
