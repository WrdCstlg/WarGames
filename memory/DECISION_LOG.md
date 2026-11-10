# Project Polemos -- Architecture & Governance Decision Log

## D-001 / ADR-0001: 4-Ring Inward Dependency Architecture & WASM Core Isolation
- **Date:** 2026-11-10
- **Decision:** Partition the polyglot monorepo into four strict concentric rings:
  - Ring 0 (`packages/schemas`, `crates/sim-geodesy`): Pure data types, wire schemas, and WGS-84/ECEF geodesy with zero I/O or async runtime dependencies.
  - Ring 1 (`crates/sim-invariants`, `crates/sim-core`): Deterministic ECS simulation core and invariant validators importing Ring 0 only, compiling cleanly to `wasm32-unknown-unknown`.
  - Ring 2 (`crates/data-ingest`, `crates/sim-compute-gpu`, `crates/sim-ai-c2`, `crates/sim-analytics`): Infrastructure adapters implementing Ring 1 port traits; `duckdb` is confined strictly to `sim-analytics` and `data-ingest`.
  - Ring 3 (`apps/desktop-tauri`, `services/cloud-gateway`, `packages/symbology-msdl`, `packages/ui-client`): Native desktop, cloud gateway, and UI delivery shells.
- **Evidence:** Enforced mechanically via `crates/sim-core/tests/architecture_dag.rs` (`cargo metadata` graph verifier) and `eslint.config.mjs` (`eslint-plugin-boundaries`).
- **Alternatives Rejected:** Separate desktop and web simulation codebases (rejected due to combat math drift across platforms); allowing SQLite/DuckDB or Tokio inside `sim-core` (rejected because native C/OS dependencies break `wasm32-unknown-unknown` compilation).
- **APPROVED BY:** Owner instruction (2026-11-10): "Place the monorepo directly inside `c:/AI Projects/WarGames/`... Author aligned governance rules in `AGENTS.md`, `CLAUDE.md`, and `GEMINI.md` plus ADR-0001 through ADR-0004 in `memory/DECISION_LOG.md` documenting: 4-Ring Inward Dependency Architecture".

## D-002 / ADR-0002: Cross-Platform Determinism & Sealed Capability Token (`ValidatedOrder`)
- **Date:** 2026-11-10
- **Decision:** Ban `std::collections::HashMap` and `std::collections::HashSet` via `clippy::disallowed_types` in Ring 0 and Ring 1 in favor of deterministic `IndexMap`/`BTreeMap`; derive all simulation randomness from a hierarchical `(master_seed: u64, tick_index: u64, subsystem_tag: u32, entity_id: u64)` tuple feeding `ChaCha8Rng`; and require a sealed `ValidatedOrder` capability token constructible only by `sim-invariants::OrderValidator::validate` before `sim-core` mutates ECS state.
- **Evidence:** Enforced via `clippy.toml`, `#![deny(clippy::disallowed_types)]`, `#![deny(clippy::float_cmp)]`, private fields on `ValidatedOrder`, and `proptest` fuzzing in `packages/schemas/tests/cbml_fuzz_validation.rs`.
- **Alternatives Rejected:** OS-seeded RNG or `HashMap` state tables (rejected due to cross-platform replay divergence); direct ECS mutation by LLM/RL agents (rejected due to hallucinated logistics or kinematic violations).
- **APPROVED BY:** Owner instruction (2026-11-10): "Sealed `ValidatedOrder` in `crates/sim-invariants`: private inner struct field so only `OrderValidator::validate(...)` inside `sim-invariants` can mint a `ValidatedOrder` passed into `sim-core`. Deterministic PRNG hierarchy in `crates/sim-core`: explicit `(master_seed: u64, tick_index: u64, subsystem_tag: u32, entity_id: u64)` key derivation feeding `ChaCha8Rng` with zero OS entropy calls."

## D-003 / ADR-0003: Triple-Engine Persistence & Row-Level Provenance Licensing Gate
- **Date:** 2026-11-10
- **Decision:** Maintain canonical SQL DDL migrations across PostgreSQL 17 (`postgis` + `timescaledb` hypertables with `GEOGRAPHY(PointZ, 4326)`), SQLite WAL (`R-Tree` virtual tables kept in sync via triggers), and DuckDB OLAP telemetry tables storing precomputed WGS-84 ellipsoid `geodesic_range_m`. Enforce `chk_license_commercial_gate` (`NOT (license_tier = 'NON_COMMERCIAL_RESTRICTED' AND commercial_build_allowed = TRUE)`) at the database constraint level.
- **Evidence:** Verified in `crates/data-ingest/tests/mors_schema_constraints.rs` and `crates/data-ingest/tests/geo_sql_and_msdl_audit.rs`.
- **Alternatives Rejected:** Computing geographic distances with DuckDB planar geometry functions (rejected due to spherical projection distortion); application-only license checks (rejected because direct SQL ingestion could bypass application guards).
- **APPROVED BY:** Owner instruction (2026-11-10): "Author production-grade SQL DDL migrations across all three persistence engines (PostgreSQL 17 + PostGIS + TimescaleDB, SQLite WAL + R-Tree, and DuckDB OLAP Telemetry)... `CONSTRAINT chk_license_commercial_gate CHECK (NOT (license_tier = 'NON_COMMERCIAL_RESTRICTED' AND commercial_build_allowed = TRUE))`."

## D-004 / ADR-0004: Server-Side Perceptual Fog-of-War & Air-Gapped Byte-Range Asset Protocol
- **Date:** 2026-11-10
- **Decision:** Enforce server-side perceptual filtering in `services/cloud-gateway` so `WorldStateFrame` serialized for any role other than `WhiteCellAdjudicator` sets `filter_mode = FactionSensorFiltered` and omits `truth_entities` completely at the FlatBuffers byte level. In `apps/desktop-tauri`, serve local `.pmtiles` and COG `.tif` archives over an async `polemos-asset://` protocol supporting HTTP `206 Partial Content` byte ranges while canonicalizing paths (stripping Windows `\\?\` prefixes) to reject `..` traversal outside the sandbox root.
- **Evidence:** Verified by byte-level FlatBuffers inspection tests in `services/cloud-gateway` and async range/traversal unit tests in `apps/desktop-tauri/src/asset_protocol.rs`.
- **Alternatives Rejected:** Filtering unspotted enemy units only in the browser UI (rejected because WebSocket inspection leaks raw enemy coordinates); loading entire multi-gigabyte PMTiles/COG files into memory over synchronous Tauri IPC (rejected due to UI thread freezes and memory exhaustion).
- **APPROVED BY:** Owner instruction (2026-11-10): "Implement `asset_protocol.rs` via `register_asynchronous_uri_scheme_protocol(\"polemos-asset\", ...)` on Tokio supporting `Range: bytes=start-end` (`206 Partial Content`...) and canonical Windows path sandboxing... Scaffold Axum server (`/healthz` and `/ws/sim/{run_id}`) with RBAC role guard... stripping `truth_entities` at serialization whenever role != `WhiteCellAdjudicator`."
