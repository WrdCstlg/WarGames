use std::collections::BTreeMap;
use std::process::Command;

/// Assigns each workspace package to its architectural ring (0, 1, 2, or 3).
fn ring_of_workspace_crate(name: &str) -> Option<u8> {
    match name {
        "polemos-schemas" | "sim-geodesy" => Some(0),
        "sim-invariants" | "sim-core" => Some(1),
        "sim-compute-gpu" | "sim-ai-c2" | "sim-analytics" | "data-ingest" => Some(2),
        "desktop-tauri" | "cloud-gateway" => Some(3),
        _ => None,
    }
}

#[test]
fn enforces_four_ring_inward_dependency_dag_and_forbidden_crates() {
    let output = Command::new("cargo")
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .output()
        .expect("failed to execute cargo metadata");

    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let meta: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse cargo metadata JSON");
    let packages = meta["packages"]
        .as_array()
        .expect("packages array in cargo metadata");

    let forbidden_in_ring_0_and_1 = ["tokio", "rusqlite", "duckdb", "wgpu", "axum"];
    let mut visited_crates = BTreeMap::new();

    for pkg in packages {
        let pkg_name = pkg["name"].as_str().expect("package name");
        let src_ring = ring_of_workspace_crate(pkg_name).unwrap_or_else(|| {
            panic!("unclassified workspace crate `{pkg_name}` in 4-Ring architecture")
        });
        visited_crates.insert(pkg_name.to_string(), src_ring);

        let deps = pkg["dependencies"]
            .as_array()
            .expect("dependencies array on package");

        for dep in deps {
            let dep_name = dep["name"].as_str().expect("dependency name");
            let dep_kind = dep["kind"].as_str().unwrap_or("normal");

            // Check normal (non-dev) dependencies for upward ring edges
            if dep_kind == "normal" {
                if let Some(target_ring) = ring_of_workspace_crate(dep_name) {
                    assert!(
                        target_ring <= src_ring,
                        "Ring DAG violation: `{pkg_name}` (Ring {src_ring}) depends upward on `{dep_name}` (Ring {target_ring})"
                    );
                }
            }

            // Ring 0 and Ring 1 must never depend on I/O, DB, GPU, or async web runtime crates
            if src_ring <= 1 && dep_kind == "normal" {
                assert!(
                    !forbidden_in_ring_0_and_1.contains(&dep_name),
                    "Ring {src_ring} purity violation: `{pkg_name}` imports forbidden runtime/storage crate `{dep_name}`"
                );
            }

            // DuckDB must remain strictly confined to `sim-analytics` and `data-ingest`
            if dep_name == "duckdb" {
                assert!(
                    pkg_name == "sim-analytics" || pkg_name == "data-ingest",
                    "DuckDB confinement violation: `{pkg_name}` imports `duckdb` (allowed only in `sim-analytics` and `data-ingest`)"
                );
            }
        }
    }

    assert_eq!(
        visited_crates.len(),
        10,
        "expected all 10 workspace crates to be verified in the 4-Ring DAG"
    );
}
