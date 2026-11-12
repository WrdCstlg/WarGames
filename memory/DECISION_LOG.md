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

## D-005 / ADR-0005: Isolated Upstream `tauri::generate_context!()` Macro Lint Carve-Out
- **Date:** 2026-11-10
- **Decision:** Override `R-NO-WEAKENING-CHECKS` solely on a dedicated 4-line `load_tauri_context()` helper function in `apps/desktop-tauri/src/main.rs` carrying `#[allow(clippy::disallowed_types)]` around `tauri::generate_context!()`, while preserving workspace-wide `disallowed_types = "deny"` across all handwritten Ring 0, Ring 1, Ring 2, and Ring 3 modules.
- **Evidence:** Upstream `tauri-utils-2.10.2/src/config.rs:4960-4974` (`impl ToTokens for PluginConfig`) unconditionally emits `quote! { ::std::collections::HashMap }` (marked upstream `TODO: Remove this in v3, use a BTreeMap`). Verified `cargo clippy` passes with `0` warnings across all 9 other crates and `desktop-tauri --lib`.
- **Alternatives Rejected:** Removing `disallowed_types = "deny"` from `apps/desktop-tauri` or `Cargo.toml` (rejected because crate-wide relaxation would let `HashMap` leak into handwritten desktop IPC or protocol code).
- **APPROVED BY:** "Comments on artifact URI: file:///c%3A/Users/SenanSumrein/.gemini/antigravity/brain/c7386b45-aa73-4348-b506-28e942c5c19c/enterprise_cicd_audit.md\n\nThe user has approved this document." (2026-11-10T23:10:21-05:00)

## D-006 / ADR-0006: Enterprise CI/CD Supply-Chain, Fail-Closed Auth (`SE-4`) & Workflow Pipeline (`SE-1`)
- **Date:** 2026-11-10
- **Decision:** (1) Declare `onlyBuiltDependencies: [esbuild]` in `pnpm-workspace.yaml` so `pnpm install --frozen-lockfile --offline` succeeds cleanly under `pnpm 12.18.0`; (2) align `Cargo.toml` `rust-version = "1.90"` with `tauri@2.12.5` and add permissive transitive licenses `"MIT-0"` (`borrow-or-share@0.2.4`), `"CDLA-Permissive-2.0"` (`webpki-roots@1.0.11`), and `private = { ignore = true }` in `deny.toml`; (3) harden `services/cloud-gateway/src/lib.rs` (`WsSessionQuery::parse_role`) to fail closed (`400 Bad Request`) on missing or unrecognized `role` query strings rather than defaulting to `BlueCommand`; and (4) codify the 5-stage verification pipeline in `.github/workflows/ci.yml`.
- **Evidence:** Full 5-stage Enterprise CI/CD audit recorded in `enterprise_cicd_audit.md` (`ERR_PNPM_IGNORED_BUILDS` exit `1`, SPDX license & MSRV metadata checks, and `SE-4` fail-closed inspection at `services/cloud-gateway/src/lib.rs:201-210`).
- **Alternatives Rejected:** Passing `--ignore-scripts` globally in CI (rejected because explicit `onlyBuiltDependencies` allowlists only vetted native helpers); silently mapping unknown WebSocket roles to `BlueCommand` (rejected under `SE-4` fail-closed security rule).
- **APPROVED BY:** "Comments on artifact URI: file:///c%3A/Users/SenanSumrein/.gemini/antigravity/brain/c7386b45-aa73-4348-b506-28e942c5c19c/enterprise_cicd_audit.md\n\nThe user has approved this document." (2026-11-10T23:10:21-05:00)

## D-007 / ADR-0007: `pnpm 12` Canonical `allowBuilds` Key Superseding `D-006` Key Name
- **Date:** 2026-11-10
- **Decision:** Supersede the `onlyBuiltDependencies` key name noted in `D-006` item (1) with `pnpm 12.18.0`'s canonical `allowBuilds: { esbuild: true }` stanza generated by `pnpm approve-builds esbuild -y` in `pnpm-workspace.yaml`.
- **Evidence:** `pnpm install --frozen-lockfile --offline` exited `0` in `20ms` (`FrozenLockfileExit: 0`) once `allowBuilds: { esbuild: true }` was written to `pnpm-workspace.yaml`.
- **Alternatives Rejected:** `pnpm 10`'s legacy `onlyBuiltDependencies` key (rejected by `pnpm 12.18.0` with `ERR_PNPM_IGNORED_BUILDS`).
- **APPROVED BY:** "Comments on artifact URI: file:///c%3A/Users/SenanSumrein/.gemini/antigravity/brain/c7386b45-aa73-4348-b506-28e942c5c19c/enterprise_cicd_audit.md\n\nThe user has approved this document." (2026-11-10T23:10:21-05:00)

## D-008 / ADR-0008: Phase 2 Multi-Scale Geodesics, Kinematics, Salvo/Lanchester Solvers & Conservation Engine
- **Date:** 2026-11-11
- **Decision:** Advance Project Polemos to Phase 2 (`P2-T01`..`P2-T05`) across Ring 0 (`sim-geodesy`), Ring 1A (`sim-invariants`), Ring 1B (`sim-core`), and Ring 2/3 telemetry/gateway wiring with zero new external dependencies (`SE-6` clean):
  1. Implement `Wgs84GeodesicSolver` in `crates/sim-geodesy` (iterative Vincenty ellipsoid direct/inverse geodesic solver with antipodal convergence fallback and Bowring ECEF-to-WGS-84 geodetic inversion).
  2. Seal `ValidatedDisaggregation` and `ValidatedReaggregation` capability tokens in `crates/sim-invariants` with deterministic largest-remainder integer partitioning so disaggregation and re-aggregation conserve exact hull counts, munition rounds, and fuel mass.
  3. Implement multi-scale WGS-84 waypoint kinematics (`kinematics.rs`), `ChaCha8Rng`-seeded Hughes tactical salvo solver + RK4 operational Lanchester Square/Linear differential solver (`combat.rs`), and dynamic formation disaggregation/re-aggregation (`scale.rs`) in `crates/sim-core`, emitting `EngagementTelemetryRecord` rows with ellipsoid `geodesic_range_m` into `DuckDbTelemetryStore`.
- **Evidence:** Phase 1 locked at `c1696e5` (`19/19` CI gates `PASS`); `AGENTS.md` `P-12` unlocked Phase 2 upon Phase 1 lock.
- **Alternatives Rejected:** Planar Euclidean lat/lon kinematics (rejected due to high-latitude distortion); naive integer division during disaggregation (rejected because truncated munition/hull remainders violate MORS conservation laws); adding external geodesic C/Rust crates (rejected to keep Ring 0 dependency-free and 100% deterministic across native and `wasm32-unknown-unknown`).
- **APPROVED BY:** "move to the next major stage. I want tthis to be ready" (2026-11-11T17:22:00-05:00)


## D-009 / ADR-0009: Stage 2 DevSecOps Supply-Chain CVE Remediation & Scoped Upstream GTK3 Advisory Carve-Out
- **Date:** 2026-11-11
- **Decision:** Remediate 13 of 15 transitive CVEs reported by `osv-scanner v2.7.0` directly at the lockfile root by (1) upgrading `rusqlite` from `"0.32"` to `"0.42"` (`libsqlite3-sys >= 0.39.0`, fixing `RUSTSEC-2026-0459`) in `Cargo.toml` and (2) declaring `overrides` (`handlebars: ">=4.7.10"` and `"minimatch@>=10.0.0 <11.0.1": ">=11.0.1"`) in `pnpm-workspace.yaml` (eliminating all 12 npm advisories including Critical `CVSS 9.8` `GHSA-2w6w-674q-4c4q` and `GHSA-8r5x-fm3f-whwj`). Record scoped, review-dated advisory exemptions in `deny.toml` and `.osv-scanner.toml` solely for the 2 unfixable upstream Tauri v2 Linux GTK3 target crates (`RUSTSEC-2024-0429` on `glib 0.18.5` and `RUSTSEC-2024-0370` on `proc-macro-error 1.0.4`) pending Tauri v3 migration off `webkit2gtk-4.1` / `gtk-rs 0.18`.
- **Evidence:** `ghcr.io/google/osv-scanner:v2.7.0 scan source -r /repo` (`OsvScannerExit=1`, 15 vulnerabilities across 5 transitive packages) and `cargo tree` / `pnpm why` dependency trace (`cicd_stage2_audit_and_plan.md`).
- **Alternatives Rejected:** Leaving `rusqlite 0.32` or `handlebars 4.7.8` unpatched and ignoring their advisories (rejected under `R-NO-WEAKENING-CHECKS` because upstream patched versions exist); globally disabling advisory scanning in CI (rejected under `SE-4`).
- **APPROVED BY:** "Comments on artifact URI: file:///c%3A/Users/SenanSumrein/.gemini/antigravity/brain/c7386b45-aa73-4348-b506-28e942c5c19c/cicd_stage2_audit_and_plan.md\n\nThe user has approved this document." (2026-11-11T23:54:03-05:00)

## D-010 / ADR-0010: Full-History `gitleaks` Secret Gate & Historical Test-Coordinate Fingerprint Allowlist
- **Date:** 2026-11-11
- **Decision:** Rename test float coordinate variables `secret_red_lat`, `secret_red_lon`, and `secret_red_alt` to `hidden_red_lat`, `hidden_red_lon`, and `hidden_red_alt` in `services/cloud-gateway/src/lib.rs`, configure `.gitleaks.toml` with `[extend] useDefault = true`, and record the single exact commit-fingerprint allowlist entry (`860fd1cba78b498fea3bc6820d46e7cb7ab096cd:services/cloud-gateway/src/lib.rs:generic-api-key:262`) in `.gitleaksignore` so full-history `gitleaks detect` enforces every default rule with exit code `0`.
- **Evidence:** `zricethezav/gitleaks:v8.24.2 detect --source=/repo --verbose` (`GitleaksExit=1` on the `secret_red_lon` WGS-84 test coordinate float variable at line 262 in commit `860fd1c`).
- **Alternatives Rejected:** Scanning only `--no-git` working tree files (rejected because secret leaks in commit history remain exposed upon remote publication); disabling `generic-api-key` globally (rejected under `R-NO-WEAKENING-CHECKS`).
- **APPROVED BY:** "Comments on artifact URI: file:///c%3A/Users/SenanSumrein/.gemini/antigravity/brain/c7386b45-aa73-4348-b506-28e942c5c19c/cicd_stage2_audit_and_plan.md\n\nThe user has approved this document." (2026-11-11T23:54:03-05:00)

## D-011 / ADR-0011: Stage 2 Release Promotion (`R-VERSIONED`), Non-Root OCI Containerization, Dynamic Ratchets (`D-H13`) & PostGIS/TimescaleDB Live CD Pipeline
- **Date:** 2026-11-11
- **Decision:** (1) Configure `[profile.release]` (`lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`) in `Cargo.toml`, expose `custom-protocol = ["tauri/custom-protocol"]` in `apps/desktop-tauri/Cargo.toml`, and generate hash-pinned `SHA256SUMS.txt` + `release-manifest.json` via `tools/package-release.mjs` (`R-VERSIONED`); (2) make `POLEMOS_GATEWAY_BIND` configurable in `services/cloud-gateway/src/main.rs` (defaulting to `127.0.0.1:8080`), author a multi-stage non-root `services/cloud-gateway/Dockerfile` (`UID 10001`), and parameterize `docker-compose.dev.yml` + `.env.example`; (3) enforce `D-H13` dynamic code-health and NFR ratchets via `.quality/thresholds.json` and `tools/check-ratchets.mjs` alongside `SE-3` `classDiagram` and `sequenceDiagram` models in `docs/ARCHITECTURE.md`; and (4) codify Stage 2 DevSecOps, live `timescale/timescaledb-ha:pg17` SQL E2E, release promotion, and container smoke gates in `.github/workflows/ci.yml` and `.github/workflows/cd-release.yml`.
- **Evidence:** Diagnostic probes `P-1..P-6` in `cicd_stage2_audit_and_plan.md` (`ReleaseCheckExit=0`, port `5432` host collision with `mrgpu-postgres`, and `Logic` `p75 = 435` / `View` `max = 57` line metrics).
- **Alternatives Rejected:** Rebuilding binaries at release time without SHA-256 promotion manifests (rejected under `R-VERSIONED`); binding `0.0.0.0:8080` unconditionally in local dev (rejected under `SE-4` least-exposure principle).
- **APPROVED BY:** "Comments on artifact URI: file:///c%3A/Users/SenanSumrein/.gemini/antigravity/brain/c7386b45-aa73-4348-b506-28e942c5c19c/cicd_stage2_audit_and_plan.md\n\nThe user has approved this document." (2026-11-11T23:54:03-05:00)
