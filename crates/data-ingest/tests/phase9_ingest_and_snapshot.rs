use data_ingest::snapshot::{
    EMBEDDED_COUNTRIES_JSON, EMBEDDED_DYADS_JSON, EMBEDDED_INVENTORIES_JSON, EMBEDDED_MANIFEST_JSON,
};
use data_ingest::{
    import_atop_alliances_csv, import_cow_nmc_csv, import_sipri_milex_csv, FrozenForceSnapshot,
    IngestError,
};
use polemos_schemas::{
    CoalitionSideSpec, DataSourceTier, FrontClassCommitment, SourceConfidence, SourcedValue,
};
use sim_invariants::CoalitionValidator;
use std::path::Path;

fn doctrine_sv(val: f64) -> SourcedValue {
    SourcedValue {
        value: val,
        low: (val - 0.08).max(0.05),
        high: (val + 0.08).min(0.99),
        source_id: "SRC-USGOV-CRS-DOD".to_string(),
        locator: "RAND-DOCTRINE-REF".to_string(),
        retrieved_on: "2026-11-12".to_string(),
        confidence: SourceConfidence::Likely,
        tier: DataSourceTier::AnalystAuthored,
        as_of_year: Some(2025),
        notes: None,
    }
}

#[test]
fn loads_bundled_2025_and_2021_snapshots_with_deterministic_sha256_and_ring1a_compatibility() {
    let bundled_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/bundled");
    let s1 = FrozenForceSnapshot::load_from_bundled_dir(&bundled_dir, 2025).expect("load 2025");
    let s2 = FrozenForceSnapshot::from_embedded_bundled(2025).expect("embedded 2025");
    assert_eq!(s1.snapshot_sha256_hex, s2.snapshot_sha256_hex);
    assert!(s1.countries.len() >= 45);
    assert_eq!(s1.available_years, vec![2021, 2025]);

    // Backcast 2021 snapshot must differ deterministically from 2025
    let s2021 = FrozenForceSnapshot::from_embedded_bundled(2021).expect("embedded 2021");
    assert_ne!(s1.snapshot_sha256_hex, s2021.snapshot_sha256_hex);
    assert!(
        s2021.countries["UKR"]
            .military_capability
            .active_personnel
            .value
            < s1.countries["UKR"]
                .military_capability
                .active_personnel
                .value
    );

    // Build a multi-country coalition from bundled OSINT and verify Ring 1A ValidatedForcePackage
    let roster = s1.known_iso3_roster();
    let coalition = CoalitionValidator::validate_coalition(
        vec![
            CoalitionSideSpec {
                side_id: "NATO-EAST".into(),
                name: "Allied Eastern Flank".into(),
                faction_id: 1,
                lead_nation: "USA".into(),
                members: vec![
                    "USA".into(),
                    "POL".into(),
                    "LTU".into(),
                    "SWE".into(),
                    "GBR".into(),
                ],
                commitments: vec![
                    FrontClassCommitment {
                        iso3: "POL".into(),
                        front_id: "SUWALKI".into(),
                        equipment_class: "MainBattleTank".into(),
                        committed_share: 0.70,
                    },
                    FrontClassCommitment {
                        iso3: "USA".into(),
                        front_id: "SUWALKI".into(),
                        equipment_class: "MultiroleFighter".into(),
                        committed_share: 0.15,
                    },
                    FrontClassCommitment {
                        iso3: "GBR".into(),
                        front_id: "BALTIC-SEA".into(),
                        equipment_class: "CLS-SSN".into(),
                        committed_share: 0.50,
                    },
                ],
                interoperability_factor: doctrine_sv(0.91),
                will_to_fight_breakpoint: doctrine_sv(0.35),
            },
            CoalitionSideSpec {
                side_id: "OPFOR-WEST".into(),
                name: "Eastern Combined Grouping".into(),
                faction_id: 2,
                lead_nation: "RUS".into(),
                members: vec!["RUS".into(), "BLR".into()],
                commitments: vec![FrontClassCommitment {
                    iso3: "RUS".into(),
                    front_id: "SUWALKI".into(),
                    equipment_class: "MainBattleTank".into(),
                    committed_share: 0.35,
                }],
                interoperability_factor: doctrine_sv(0.84),
                will_to_fight_breakpoint: doctrine_sv(0.40),
            },
        ],
        vec!["FIN".into()],
        &roster,
    )
    .expect("valid bundled coalition");

    let pkg = CoalitionValidator::validate_force_package(&coalition, &s1.inventories_vec())
        .expect("valid bundled force package");
    assert_eq!(pkg.allocations().len(), 4);
}

#[test]
fn rejects_tampered_bundled_payload_sha256_mismatch() {
    let mut tampered_countries = EMBEDDED_COUNTRIES_JSON.as_bytes().to_vec();
    tampered_countries.push(b' ');
    let res = FrozenForceSnapshot::from_raw_bundled_blobs(
        EMBEDDED_MANIFEST_JSON,
        &tampered_countries,
        EMBEDDED_INVENTORIES_JSON.as_bytes(),
        EMBEDDED_DYADS_JSON.as_bytes(),
        2025,
    );
    assert!(
        matches!(res, Err(IngestError::SnapshotIntegrityError(_))),
        "Tampered bundled countries_tier_b.json SHA-256 must be rejected; got {res:?}"
    );
}

#[test]
fn imports_local_cow_sipri_and_atop_csvs_deterministically_with_provenance_precedence() {
    let tmp_dir = std::env::temp_dir().join("polemos_phase9_gw_t03_local_test");
    std::fs::create_dir_all(&tmp_dir).expect("create temp dir");
    let cow_csv = tmp_dir.join("cow_nmc.csv");
    let sipri_csv = tmp_dir.join("sipri_milex.csv");
    let atop_csv = tmp_dir.join("atop_alliances.csv");

    // Synthetic schema-faithful test rows only (zero redistributed real COW/SIPRI tables)
    std::fs::write(
        &cow_csv,
        "stateabb,ccode,year,milex,milper,irst,pec,tpop,upop,cinc\n\
         USA,2,2022,877000000,1390,80500,2210000,333000,275000,0.133500\n\
         UKG,200,2022,68500000,150,6100,165000,67500,56000,0.014200\n",
    )
    .unwrap();
    std::fs::write(
        &sipri_csv,
        "iso3,year,milex_usd_m,milex_pct_gdp\n\
         USA,2024,916000.0,3.38\n\
         POL,2024,38000.0,4.15\n",
    )
    .unwrap();
    std::fs::write(
        &atop_csv,
        "iso3_a,iso3_b,defense,neutrality,year\n\
         USA,POL,1,0,2018\n\
         USA,JPN,1,0,2018\n",
    )
    .unwrap();

    let mut snap_a = FrozenForceSnapshot::from_embedded_bundled(2025).unwrap();
    let sha_before = snap_a.snapshot_sha256_hex.clone();
    assert_eq!(snap_a.countries["USA"].cow_ccode, None);

    let r_cow = import_cow_nmc_csv(&mut snap_a, &cow_csv).expect("import COW");
    assert_eq!(r_cow.imported_rows, 2);
    assert_eq!(snap_a.countries["USA"].cow_ccode, Some(2));
    assert_eq!(snap_a.countries["GBR"].cow_ccode, Some(200));
    // LOCAL_IMPORT precedence over BUNDLED (D-023): 1,390,000 replaces bundled 1,328,000 without averaging!
    assert_eq!(
        snap_a.countries["USA"]
            .military_capability
            .active_personnel
            .source_id,
        "SRC-COW-NMC-V7"
    );
    assert!(
        (snap_a.countries["USA"]
            .military_capability
            .active_personnel
            .value
            - 1_390_000.0)
            .abs()
            < 1e-6
    );

    import_sipri_milex_csv(&mut snap_a, &sipri_csv).expect("import SIPRI");
    assert_eq!(
        snap_a.countries["POL"]
            .military_capability
            .military_expenditure_pct_gdp
            .source_id,
        "SRC-SIPRI-MILEX-2025"
    );
    import_atop_alliances_csv(&mut snap_a, &atop_csv).expect("import ATOP");
    assert_eq!(snap_a.alliance_hints.len(), 2);
    assert_ne!(snap_a.snapshot_sha256_hex, sha_before);

    // Repeat on a fresh snapshot and prove identical SHA-256
    let mut snap_b = FrozenForceSnapshot::from_embedded_bundled(2025).unwrap();
    import_cow_nmc_csv(&mut snap_b, &cow_csv).unwrap();
    import_sipri_milex_csv(&mut snap_b, &sipri_csv).unwrap();
    import_atop_alliances_csv(&mut snap_b, &atop_csv).unwrap();
    assert_eq!(snap_a.snapshot_sha256_hex, snap_b.snapshot_sha256_hex);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
