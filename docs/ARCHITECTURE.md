# Project Polemos -- Baseline Architecture & Platform Boundary

## 1. Executive Summary
Project Polemos is a multi-scale deterministic wargaming simulation, analysis, and C4ISR visualization platform scaling from meter-level tactical firefights to multi-theater strategic wars across Native Desktop (Tauri v2) and Web (WASM / Cloud) runtimes.

## 2. Four-Ring Inward Dependency Architecture

| Ring | Crates / Packages | Responsibility & Constraints |
| :--- | :--- | :--- |
| **Ring 0** | `packages/schemas` (`polemos-schemas`, `@polemos/schemas`), `crates/sim-geodesy` | FlatBuffers (`.fbs`) wire schemas, C-BML & SISO MSDL Draft 2020-12 JSON schemas, and pure Rust WGS-84/ECEF ellipsoid geodesy (`Wgs84GeodesicSolver` Vincenty direct/inverse + 5-step Newton-Bowring `Wgs84Coord::from_ecef`). Zero I/O, zero async runtime dependencies, full `wasm32-unknown-unknown` portability. |
| **Ring 1** | `crates/sim-invariants` (Ring 1A), `crates/sim-core` (Ring 1B) | Sealed `ValidatedOrder`, `ValidatedDisaggregation`, and `ValidatedReaggregation` capability tokens, deterministic largest-remainder MORS hull/fuel/munition conservation gate, `IndexMap` ECS state, WGS-84 ellipsoid waypoint kinematics (`kinematics.rs`), `ChaCha8Rng` Hughes salvo + RK4 Lanchester Square/Linear differential combat solvers (`combat.rs`), spatial dispersion & hull-weighted centroid re-aggregation (`scale.rs`), and `(master_seed, tick_index, subsystem_tag, entity_id)` `ChaCha8Rng` stream derivation. Imports Ring 0 only. |
| **Ring 2** | `crates/data-ingest`, `crates/sim-compute-gpu`, `crates/sim-ai-c2`, `crates/sim-analytics` | Operational and analytical persistence adapters (PostgreSQL/PostGIS/TimescaleDB, SQLite WAL + R-Tree, DuckDB OLAP), wgpu viewshed compute pipeline interfaces, and grammar-constrained C-BML AI adapters. `duckdb` is strictly confined to `sim-analytics` and `data-ingest`. |
| **Ring 3** | `apps/desktop-tauri`, `services/cloud-gateway`, `packages/symbology-msdl`, `packages/ui-client` | Native Tauri v2 desktop shell (`polemos-asset://` HTTP 206 byte-range handler + async Tokio IPC), Axum multiplayer gateway with RBAC Perceptual Fog-of-War filtering, MIL-STD-2525E symbology, and React 19 UI shell. |

## 3. Five-Persona Structural Safeguards

1. **MORS Operations Research Analyst:** Enforces positive platform mass, `[0.0, 1.0]` probability and readiness bounds, non-negative magazines, and strict hull/fuel/munition conservation across scale transitions.
2. **Deterministic Systems Architect:** Enforces `clippy::disallowed_types` banning `std::collections::HashMap` and `std::collections::HashSet`, `clippy::float_cmp`, seeded `ChaCha8Rng` key derivation, and async-only Tokio Tauri IPC commands.
3. **Geospatial & GIS Lead:** Enforces `GEOGRAPHY(PointZ, 4326)` and `GEOGRAPHY(LineStringZ, 4326)` in PostgreSQL/PostGIS, synchronized R-Tree spatial virtual tables in SQLite, and precomputed WGS-84 ellipsoid `geodesic_range_m` in DuckDB OLAP telemetry.
4. **Adversarial AI & Verification Lead:** Isolates all AI command agents behind `cbml_order.schema.json` and `sim_invariants::OrderValidator`, requiring a sealed `ValidatedOrder` capability token before `sim-core` mutates state.
5. **Multiplayer Netcode & Security Lead:** Enforces server-side RBAC Perceptual Fog-of-War in `services/cloud-gateway` (omitting `truth_entities` at the FlatBuffers byte level for non-White-Cell sessions), path-traversal sandboxing in `polemos-asset://`, and `chk_license_commercial_gate` on `dataset_provenance`.
