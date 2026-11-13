//! `GW-T05a` (`BP`) Exact State SHA-256 Parity Verification (`R-BP-BC-SEPARATION`).

use cloud_gateway::{
    catalog_provenance_data::{
        PROVENANCED_BASE_ROWS, PROVENANCED_LEGACY_ROWS, PROVENANCED_RESERVE_SPECS,
        PROVENANCED_THEATER_ROWS, PROVENANCED_UNIT_ROWS, PROVENANCED_WEAPON_SPECS,
    },
    theater_catalog::build_joint_theater,
    GatewayAppState,
};

fn hex32(d: &[u8; 32]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

#[tokio::test]
async fn verifies_exact_pre_refactor_ecs_sha256_and_legacy_unsourced_provenance_tags() {
    for slice in [
        PROVENANCED_THEATER_ROWS,
        PROVENANCED_BASE_ROWS,
        PROVENANCED_UNIT_ROWS,
        PROVENANCED_LEGACY_ROWS,
        PROVENANCED_WEAPON_SPECS,
        PROVENANCED_RESERVE_SPECS,
    ] {
        assert!(!slice.is_empty());
        assert!(slice
            .iter()
            .all(|r| r.provenance_status == "LEGACY_UNSOURCED" && !r.source_ref.is_empty()));
    }

    let def_state = GatewayAppState::default();
    assert_eq!(
        hex32(&def_state.world.read().await.compute_state_sha256()),
        "bb674c26b16dde1f5c0ce76a0c3d07cc7069a21aac089b985323c084d0f0db1d"
    );

    let expected = [
        (
            "suwalki_baltic",
            "3beb824664d310db26672f4c1805106894a995484a3c563a824bfb0088630471",
        ),
        (
            "taiwan_strait",
            "e2c6c3b5eac5c9439797b3205f40cf06890d72beab34b1e4491862bbbb158b72",
        ),
        (
            "korean_peninsula",
            "3a5df2b0fc8b6d9bff8a1034f2f58f64294cecf6cdfe2f5b9bf002e9dfcf92cb",
        ),
        (
            "eastern_med",
            "8608d1bab56d9a6f93622c82f0090858e4ff95538feb6110d46078074a074935",
        ),
    ];
    for (tid, want_sha) in expected {
        let (_, w, _) = build_joint_theater(tid).expect("theater exists");
        assert_eq!(
            hex32(&w.compute_state_sha256()),
            want_sha,
            "BP parity on {tid}"
        );
    }
}
