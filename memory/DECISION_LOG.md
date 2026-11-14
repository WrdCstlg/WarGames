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


## D-012 / ADR-0012: Five-Workstream Swarm Verification, Multi-Ring Expansion, Ratchet Tightening & Local Compose Deployment
- **Date:** 2026-11-12
- **Decision:** Integrate five disjoint, mutation-proven swarm workstreams linearly onto `main` (`cc974f8`, `973a124`, `6652409`, `47470de`, `e9dd17d`) with zero new external dependencies (`SE-6`), synchronize `SE-3` structural and sequence diagrams in `docs/ARCHITECTURE.md`, and monotonically tighten `.quality/thresholds.json` (`D-H13`):
  1. **`viewshed-los` (`crates/sim-compute-gpu`):** Add `ElevationDemGrid` (`dem.rs`), `CpuReferenceViewshedEngine` (`cpu_viewshed.rs`) implementing radial `Wgs84GeodesicSolver` ray marching with `4/3`-Earth curvature + tropospheric refraction drop `d^2 / (2 * (4/3) * R_earth)` and monotonic horizon-slope occlusion, and 64-byte `VIEWSHED_LOS_WGSL` uniform/storage contract validation (`shader_contract.rs`).
  2. **`ai-analytics` (`crates/sim-ai-c2`, `crates/sim-analytics`):** Add `HtnDoctrinePlanner` (`planner.rs`) decomposing primitive and compound doctrine tasks into `CBML_ORDER_SCHEMA_JSON` payloads gated through `OrderValidator::validate_json` -> sealed `ValidatedOrder`, plus `DuckDbTelemetryStore` OLAP `summarize_run_lethality`, `record_run_outcome`, and `summarize_monte_carlo_sweep` (`analytics.rs`) computing `p50`/`p90` quantiles and MORS loss-exchange ratios over `mc_run_summaries` + `mc_engagement_telemetry`.
  3. **`c4isr-ui` (`packages/symbology-msdl`, `packages/ui-client`):** Implement deterministic MIL-STD-2525E 20-digit SIDC validation and NATO SVG frame rendering (`symbology-msdl/src/index.ts`) and a React 19 C4ISR tactical console (`App.tsx`, `GatewayClient.ts`, `TrackTable.tsx`, `OrderConsole.tsx`, `cbmlValidation.ts`, `plwsWire.ts`, `tacticalRoster.ts`) enforcing `SL-13` Fog-of-War wire checks and symmetric resource cleanup.
  4. **`gateway-deploy` (`services/cloud-gateway`, `docker-compose.dev.yml`, `.env.example`):** Add fail-closed RBAC REST endpoints `GET /api/v1/status` (omitting `truth_entity_count` for non-White-Cell roles per `SL-13`) and `POST /api/v1/orders` (`api.rs`), loopback-only CORS (`cors.rs`), non-root `UID 10001:10001` `cloud-gateway` Compose orchestration on `127.0.0.1:${POLEMOS_GATEWAY_PORT:-18088}:8080`, and default `POLEMOS_PG_PORT` of `15432` avoiding Windows `winnat` `55391..55490` dynamic port exclusions.
  5. **`adversarial-qa` (`crates/sim-core/tests`, `apps/desktop-tauri/tests`):** Add 60-tick antimeridian/polar/antipodal maneuver, disaggregation/salvo/re-aggregation MORS conservation, SHA-256 replay determinism, and 12-vector tamper stress suites (`adversarial_campaign_stress.rs`) plus async Tokio IPC isolation and `polemos-asset://` HTTP 206 / traversal fuzz tests (`ipc_and_asset_adversarial.rs`).
  6. **Monotonic `D-H13` Ratchet Tightening:** Lower `Logic.max_lines.N` from `435` to `300` (`max(300, min(435, 278))`), lower `services/cloud-gateway/src/lib.rs` `B_f` from `457` to `455`, record pre-existing untouched `packages/schemas/src/lib.rs` `B_f = 435`, update `last_p75` (`Logic = 278`, `View = 183`), and raise `workspace_test_pass_floor` from `26` to `44`.
- **Evidence:** Independent read-only `verifier` audit (`5/5 PASS`, `PairwiseOverlaps = 0`), negative-then-positive `R-MUTATION-PROOF` runs across all 5 workstreams, `node tools/check-ratchets.mjs` (`0` violations), and live Docker Compose E2E verification on `127.0.0.1:18088`.
- **Alternatives Rejected:** Non-linear merge commits (rejected under `SE-1` linear history policy); leaving `Logic.max_lines.N` at `435` or `workspace_test_pass_floor` at `26` after modularization lowered `p75` to `278` and expanded workspace `#[test]` coverage to `44` (rejected under `D-H13` monotonic ratchet rule); exposing `truth_entity_count` on `/api/v1/status` to non-White-Cell sessions (rejected under `SL-13`).
- **APPROVED BY:** "deploy swarms of agents to test and improve and deploy" (2026-11-12T03:03:21-05:00)


## D-013 / ADR-0013: Seeded Suwalki/Baltic Theater Order-of-Battle & Interactive C4ISR Demonstration Map
- **Date:** 2026-11-12
- **Decision:** (1) Extract `services/cloud-gateway/src/theater_seed.rs` (`Logic` <= 300 lines, keeping `services/cloud-gateway/src/lib.rs` <= 455 lines) so `GatewayAppState::default()` initializes `cloud-theater-01` with a deterministic 6-unit multi-domain Baltic/Suwalki Order-of-Battle (`101`, `102`, `401` Blue; `7001`, `201` Red; `301` GreenNeutral), calibrated weapon profiles (`SKU-120MM-APFSDS`, `SKU-152MM-KRASNOPOL`, `SKU-AIM120D`), and 4 noisy sensor-derived `PerceptualTrackInput` contacts distinct from opposing ground-truth coordinates so `SL-13` byte-level `EntityTruthRecord` omission holds strictly while live C-BML `MoveOrder` and `EngageOrder` dispatches return `HTTP 200 ORDER_ADJUDICATED` with real Vincenty kinematics and `ChaCha8Rng` Hughes salvo telemetry; and (2) add a zero-dependency interactive WGS-84 Theater Tactical Map SVG (`packages/ui-client/src/TheaterMap.tsx`, `View` <= 250 lines), align `DEFAULT_GATEWAY_URL` to `http://127.0.0.1:18088` (matching the live Compose deployment), wire `GET /api/v1/status` live SHA-256 / `truth_entity_count` inspection and post-adjudication auto-refresh into `packages/ui-client`, and keep `ui_bundle_js_bytes <= 250000` with zero new external dependencies (`SE-6`).
- **Evidence:** Read-only inspection of `services/cloud-gateway/src/lib.rs:198-208` (`0` default units causing `409 ORDER_CONFLICT` on UI order dispatch) and `packages/ui-client/src/GatewayClient.ts:19` (`:8080` default vs live `:18088` Docker Compose container).
- **Alternatives Rejected:** Leaving `GatewayAppState::default()` empty and faking order adjudication client-side (rejected because end-to-end demonstration must exercise real Ring 1A `OrderValidator` + Ring 1B `DeterministicWorldEcs` + `SL-13` wire filtering); raising `ui_bundle_js_max_bytes` or adding heavy map libraries (rejected under `D-H13` / `SE-6`).
- **APPROVED BY:** "Once done I want to see a functional UI that I can use to demonstrate the system capabilities" (2026-11-12T03:04:45-05:00)


## D-014 / ADR-0014: Map-Centric Joint Multi-Domain Conventional Wargaming System & Ring 1A `NoWmdInvariant`
- **Date:** 2026-11-12
- **Decision:** Transform Project Polemos from a schematic debug console into a playable, map-centric Joint Multi-Domain Conventional Wargaming System across Ring 1A (`crates/sim-invariants`), Ring 3 backend (`services/cloud-gateway`), and Ring 3 frontend (`packages/ui-client`) with zero new external dependencies (`SE-6`):
  1. **Ring 1A Formal `NoWmdInvariant` (`crates/sim-invariants/src/wmd_gate.rs`):** Enforce a strict conventional-only weapons policy in `OrderValidator::validate`, rejecting nuclear, thermonuclear, biological, chemical, radiological, and strategic WMD identifiers (`InvariantError::ProhibitedWmdWeapon` -> `HTTP 422 WMD_PROHIBITED`).
  2. **Multi-Theater Joint Conventional Campaign Engine (`services/cloud-gateway/src/{weapons_catalog.rs,theater_catalog.rs,wargame_engine.rs,wargame_api.rs}`):** Provide 4 playable real-world theaters (`suwalki_baltic`, `taiwan_strait`, `korean_peninsula`, `eastern_med`) populated with Air Force (fighters, SEAD, strike, AWACS, MPA/UAV), Navy (CSGs, destroyers, frigates, conventional attack submarines), and Military Ground forces (mechanized/airborne infantry, main battle tanks, 155mm/MLRS artillery, Patriot/S-400 SAM air defense, sustainment logistics), 15 conventional weapon profiles, dynamic WGS-84 Vincenty radar/sonar detection with `ChaCha8Rng` CEP Fog-of-War (`SL-13` ground-truth non-leakage preserved), reserve force deployment (`POST /api/v1/deploy`), continuous/step simulation clock + `HtnDoctrinePlanner` conventional AI opponent (`POST /api/v1/step`), scenario switching (`POST /api/v1/scenario`), and role-filtered operational picture (`GET /api/v1/cop`).
  3. **Interactive Geographic Map & Wargame HUD (`packages/ui-client`):** Replace the static `860x260` schematic box and raw JSON `<textarea>` with a full-viewport pan/zoom Web Mercator slippy tile + air-gapped vector coastline/base geographic map (`WorldMapViewport.tsx`), branch-filtered Joint ORBAT (`OrbatPanel.tsx`), point-and-click Move/Strike/Deploy map orders, conventional weapon launcher HUD, simulation clock (`Play/Pause/Speed/Step`), and live BDA combat feed (`CommandHud.tsx`), keeping every `Logic` file `<= 300` lines, every `View` file `<= 250` lines, and `ui_bundle_js_bytes <= 250000` (`D-H13`).
- **Evidence:** Inspection of `https://artificialweapons.com/wargame/` (`2026-11-12`, `StatusCode=200`, `2751` lines: static 5-step wizard with zero geographic map and nuclear `Poseidon` UUV entries) and `packages/ui-client/src/{TheaterMap.tsx,OrderConsole.tsx}` (`860x260` schematic box + raw C-BML JSON editor).
- **Alternatives Rejected:** Adding heavy external map libraries such as `maplibre-gl` or `leaflet` (rejected under `SE-6` dependency discipline and `D-H13` `250,000 B` JS bundle budget); permitting nuclear/chemical/biological WMD loadouts (explicitly forbidden by owner instruction); exposing opposing `EntityTruthRecord` ground truth to faction sessions (rejected under `SL-13`).
- **APPROVED BY:** "THis is not a wargaming system. [AI Wargame Simulator | ArtificialWeapons](https://artificialweapons.com/wargame/) Check this out. But even that is insufficient. I want this to become real wargaming system with maps, units being used from Airforce, navy, military infantry etc. mostly  conventional weapons and no WMD" (2026-11-12T09:39:30-05:00)


## D-015 / ADR-0015: Phase 9 Execution Prompt Activation & Hash-Pinning (`GW-T00`..`GW-T08`)
- **Date:** 2026-11-12
- **Decision:** Activate and hash-pin `docs/PHASE_9_EXECUTION_PROMPT.md` (`SHA-256: 39C9340E6988644C7F8A0C93EEB7A1625ABE4FECC1BA527DA741390D3BDE58BE`) governing Phase 9 ("Global Coalition Wargaming on Open-Source Force Data") across tasks `GW-T00` through `GW-T08` and local stop codes `GWS-1` through `GWS-10` on local repository `c:/AI Projects/WarGames` (`git remote -v` empty; local-only commits).
- **Evidence:** `Get-FileHash docs/PHASE_9_EXECUTION_PROMPT.md -Algorithm SHA256` -> `39C9340E6988644C7F8A0C93EEB7A1625ABE4FECC1BA527DA741390D3BDE58BE` (`2026-11-12`).
- **Alternatives Rejected:** Executing against an unpinned draft prompt without owner sign-off (rejected under Global Governance Core `§1.1` Level 3 and `S-7`).
- **APPROVED BY:** "1. approve ... 9. Proceed end to end. You now know what needs to be done." (2026-11-12T18:26:20-05:00)

## D-016 / ADR-0016 (`OD-1`): Academic, Non-Commercial Build Posture
- **Date:** 2026-11-12
- **Decision:** Declare all Polemos builds strictly academic and non-commercial (`commercial_build_allowed = FALSE` enforced in Rust `ProvenanceGuard` and SQL `chk_license_commercial_gate` across PostgreSQL, SQLite, and DuckDB).
- **Evidence:** COW (`https://correlatesofwar.org/data-sets/`, retrieved `2026-11-12`) and SIPRI (`https://www.sipri.org/about/terms-and-conditions`, retrieved `2026-11-12`) prohibit commercial use without separate paid licensing.
- **Alternatives Rejected:** Leaving commercial build flags open while importing `NON_COMMERCIAL_RESTRICTED` academic series (rejected under `SL-15` and `GWS-2`).
- **APPROVED BY:** "2. agree" (2026-11-12T18:26:20-05:00)

## D-017 / ADR-0017 (`OD-2`): Three-Tier Open-Source Force Data & `SourcedValue` Architecture
- **Date:** 2026-11-12
- **Decision:** Adopt the 3-tier open-source force architecture: Tier B (`BUNDLED` redistributable: CIA World Factbook final edition `PUBLIC_DOMAIN`, Natural Earth `PUBLIC_DOMAIN`, UCDP `CC_BY`, World Bank WDI `SP.POP.TOTL` & `NY.GDP.MKTP.CD` `CC_BY`, and cited Polemos catalog), Tier L (`LOCAL_ONLY` user-supplied imports: COW, SIPRI, ATOP, IISS institutional), and Tier A (`ANALYST_AUTHORED` cited CSV/JSON/UI equipment-class inventories). Require every quantitative input rendered or simulated to carry `SourcedValue { value, low, high, source_id, locator, retrieved_on, confidence, tier }` (`GWS-5`).
- **Evidence:** Live `GW-T00` audit (`c8fdd6e` on `spike/osint-sources`, `2026-11-12`) confirming no single source is simultaneously global, equipment-level, current, and redistributable.
- **Alternatives Rejected:** Scraping restricted rankings or silently fabricating unsourced equipment tables (rejected under `GWS-4` and `GWS-5`).
- **APPROVED BY:** "3. Approve" (2026-11-12T18:26:20-05:00)

## D-018 / ADR-0018 (`OD-3`): Route-Level UI Code-Splitting & Dual Initial/Total JS Bundle Ratchets
- **Date:** 2026-11-12
- **Decision:** Keep the initial entry JavaScript payload (`index.html` `<script type="module">` + `<link rel="modulepreload">` chunks) at or below `250,000 B` (`ui_initial_js_max_bytes = 250000`) via route/tab-level `React.lazy` code-splitting in `packages/ui-client`, while enforcing an explicit total `.js` chunk ceiling `ui_total_js_max_bytes = 400000` in `.quality/thresholds.json` and `tools/check-ratchets.mjs`.
- **Evidence:** Baseline `node tools/check-ratchets.mjs` (`2026-11-12`) measured `249,852 / 250,000 B` (`148 B` headroom) because `tools/check-ratchets.mjs:180-191` summed all `.js` assets rather than distinguishing initial-load entry JS from lazy chunks.
- **Alternatives Rejected:** Raising the initial-load JS ceiling above `250,000 B` (rejected to preserve fast initial load); leaving `totalBytes` uncapped after splitting (rejected under `D-H13`).
- **APPROVED BY:** "4. Approve" (2026-11-12T18:26:20-05:00)

## D-019 / ADR-0019 (`OD-4`): Strategic Nuclear Deterrence & Existential-Threat Non-Capitulation Factor in Conventional War
- **Date:** 2026-11-12
- **Decision:** Preserve `D-014` (`NoWmdInvariant` in `crates/sim-invariants/src/wmd_gate.rs`) without relaxation -- zero nuclear, biological, chemical, radiological weapons or strategic delivery platforms (`ICBM`, `SLBM`, `SSBN`) are ever playable, launchable, or orderable (`HTTP 422 WMD_PROHIBITED`). Simultaneously, override the passive-badge-only framing of `OD-4` (`§1.2`) to model **Strategic Nuclear Deterrence & Existential-Threat Non-Capitulation** as an active conventional-war analytical and war-termination factor:
  1. Country profiles include sourced deterrence posture (`independent_deterrent`, `extended_umbrella`, or `none`), alliance umbrella reference, and an editable `existential_threat_threshold: SourcedValue` (homeland / regime / core force-loss fraction `[0.0, 1.0]`).
  2. When a conventional campaign pushes a nuclear-armed (or treaty-umbrella-backed, when enabled) side past its `existential_threat_threshold`, that country **does not accept conventional defeat/capitulation**: its conventional `will_to_fight` resists collapse and the campaign adjudicator / Monte Carlo / RDM engine transitions the outcome from conventional victory into **`ExistentialDeterrenceStandoff` / `EscalationShadowRisk`** (`escalation_shadow_index`), teaching graduate students why conventional war termination against nuclear-armed powers under existential threat cannot be reduced to pure Lanchester attrition (`Mazarr et al. 2021, RR-3144-A`).
- **Evidence:** `crates/sim-invariants/src/wmd_gate.rs:7-108` (`D-014` conventional-only weapon gate) and Crossref `10.7249/RR3144` (`HTTP 200`, `2026-11-12`).
- **Alternatives Rejected:** Making nuclear warheads or `ICBM`/`SLBM`/`SSBN` playable (forbidden by `D-014` and `GWS-6`); reducing nuclear deterrence to a cosmetic badge with zero effect on conventional war-termination dynamics (explicitly rejected by owner in item 5).
- **APPROVED BY:** "5. No. Showcase nuclear deterence as a factor in conventional war that this country will not simply accept defeat if it considers the conflict an existential threat." (2026-11-12T18:26:20-05:00)

## D-020 / ADR-0020 (`OD-5`): Owner-Signed External Data Permission Templates & Strict `CITE_ONLY` / `LOCAL_ONLY` Enforcement
- **Date:** 2026-11-12
- **Decision:** Author `docs/PERMISSION_REQUEST_TEMPLATES.md` for owner signature and dispatch to COW, SIPRI, IISS, RAND (`permissions@rand.org`), and Global Firepower, while strictly enforcing `LOCAL_ONLY` on COW/SIPRI/ATOP/IISS and `CITE_ONLY` on GFP/RAND in code and SQL until written clearance is obtained (`SE-1` RACI).
- **Evidence:** `docs/DATA_SOURCES.md` (`c8fdd6e` on `spike/osint-sources`, `2026-11-12`).
- **Alternatives Rejected:** Bundling restricted data preemptively or sending legal inquiries automatically as an agent (rejected under `SE-1` owner-only RACI and `GWS-2`).
- **APPROVED BY:** "6. Yes" (2026-11-12T18:26:20-05:00)

## D-021 / ADR-0021 (`OD-6`): Ephemeral Role-Only Classroom Sessions & Zero Student PII Storage (`GWS-9`)
- **Date:** 2026-11-12
- **Decision:** Run seminar/classroom multi-team exercises using local-first / institution-hosted anonymous team role codes (`WhiteCellAdjudicator`, `BlueCommand`, `RedCommand`, `GreenNeutral`) with zero student names, email addresses, institutional IDs, or grade records persisted anywhere in SQL, DuckDB, logs, or exports (`GWS-9`).
- **Evidence:** FERPA / academic data-minimization boundary (`Phase 9 Execution Prompt §9 OD-6`).
- **Alternatives Rejected:** Creating persistent student user accounts before a formal privacy impact and FERPA governance record exists (rejected under `GWS-9`).
- **APPROVED BY:** "7. Sure" (2026-11-12T18:26:20-05:00)

## D-022 / ADR-0022 (`OD-7`): Persona 6 -- Academic Methods and Data-Licensing Reviewer
- **Date:** 2026-11-12
- **Decision:** Add **Persona 6 ("Academic Methods and Data-Licensing Reviewer")** to `docs/VALIDATION_LEDGER.md` and `.polemos-ops/state.json` to audit `chk_redistribution_gate`, `SourcedValue` completeness (`GWS-5`), zero Tier L byte leakage (`GWS-2`), CINC/RDM/LSG/Deterrence methodological transparency, and exploratory-analysis labeling.
- **Evidence:** `docs/VALIDATION_LEDGER.md` (`Personas 1..5`) extended to 6 personas for Phase 9 academic rigor.
- **Alternatives Rejected:** Merging licensing and academic-methods checks invisibly into netcode tests without dedicated gate ownership.
- **APPROVED BY:** "8. Yes" (2026-11-12T18:26:20-05:00)

## D-023 / ADR-0023 (`GW-T00` Spike, `GWS-8` Selection Rule & `GW-T01` Equipment Enum): OSINT Audit Outcomes
- **Date:** 2026-11-12
- **Decision:** Record `GW-T00` spike findings (`c8fdd6e` on `spike/osint-sources`) and lock three binding schemas/rules for `GW-T01`..`GW-T08`:
  1. **WDI Third-Party Carve-Out:** Bundle WDI `SP.POP.TOTL` and `NY.GDP.MKTP.CD` (`CC_BY`), and exclude WDI `MS.MIL.TOTL.P1` (IISS source) and `MS.MIL.XPND.*` (SIPRI source) from `data/bundled/`.
  2. **Multi-Source Selection Rule (`GWS-8`):** Store all competing `SourcedValue` entries separately in country profiles; when selecting a single scalar/interval for simulation or display, apply deterministic precedence `INSTITUTION_IMPORT` (`Tier L` IISS, most recent `as_of_year`) > `LOCAL_IMPORT` (`Tier L` COW/SIPRI, most recent `as_of_year`) > `ANALYST_AUTHORED` (`Tier A`, most recent `as_of_year`) > `BUNDLED` (`Tier B`, most recent `as_of_year`), while offering an explicit `"EnvelopeSpanningAllSources"` (`min(low)..max(high)`) mode for uncertainty Monte Carlo sweeps -- never silently averaging sources.
  3. **Canonical Aggregate Conventional Equipment Class Enum (`GW-T01`, 16 classes):** `MainBattleTank`, `InfantryFightingVehicleApc`, `SelfPropelledArtillery`, `MultipleLaunchRocketSystem`, `ShortMediumRangeSam`, `LongRangeSam`, `MultiroleFighter`, `StrikeBomberConventional`, `AttackHelicopter`, `AewAndIsrAircraft`, `TankerTransportAircraft`, `AircraftCarrier`, `CruiserDestroyer`, `FrigateCorvette`, `AttackSubmarineDiesel`, `AttackSubmarineNuclearPowered` (propulsion-only conventional attack boat `SSN`; `SSBN`/`ICBM`/`SLBM` banned by `NoWmdInvariant`).
- **Evidence:** Live HTTP 200 verification of COW, SIPRI, UCDP, ATOP, CIA sunset notice, Wayback CIA Factbook archive (`20250103114207`, `20251207221633`), Natural Earth `LICENSE.md`, WDI indicator API, Crossref `10.7249/*` RAND DOIs, and 20/20 country Factbook coverage recorded on `spike/osint-sources` (`c8fdd6e`).
- **Alternatives Rejected:** Bundling WDI `MS.MIL.*` series (rejected due to third-party IISS/SIPRI terms); silent arithmetic mean across disagreeing sources (rejected under `GWS-8`).
- **APPROVED BY:** "9. Proceed end to end. You now know what needs to be done." (2026-11-12T18:26:20-05:00)

## D-024 / ADR-0024 (`GW-T05b` & `OBS-1`/`OBS-2`): Provenance-Tracked Weapons Calibration & Krasnopol Range Fix
- **Date:** 2026-11-12
- **Decision:** After completing behavior-preserving `GW-T05a` (`BP`, tagging legacy rows `LEGACY_UNSOURCED` with identical state SHA-256), apply behavior-changing `GW-T05b` (`BC`) to attach `SourcedValue` range and `base_pk` intervals to all 15 conventional weapon profiles (`OBS-1`) and correct `SKU-152MM-KRASNOPOL` `max_range_m` from `260,000 m` to `20,000 m` (`low = 18,000 m`, `high = 25,000 m`, citing open-source KBP 2K25 152 mm specification, `OBS-2`).
- **Evidence:** `services/cloud-gateway/src/weapons_catalog.rs:57` (`260000` m typo) vs `GW-T00` open-source 2K25 Krasnopol specification (`20,000 m` baseline).
- **Alternatives Rejected:** Mixing catalog extraction and numeric correction in a single commit (rejected under `R-BP-BC-SEPARATION`); retaining a 260 km range on a 152 mm tube-fired guided shell.
- **APPROVED BY:** "9. Proceed end to end. You now know what needs to be done." (2026-11-12T18:26:20-05:00)

## D-025 / ADR-0025 (`OBS-3`): Align `AGENTS.md` `P-8` with `ENGINEERING_METHODS.md` Inclusivity & Style Contract
- **Date:** 2026-11-12
- **Decision:** Update `AGENTS.md` `P-8` from `"Formatting & Style Rule"` to `"Inclusivity, Ergonomics & Style Scope"` covering WCAG 2.1 AA accessibility (full keyboard navigation, semantic tables for screen readers, non-color-only faction identity) alongside the existing repo-wide zero-em-dash rule.
- **Evidence:** `AGENTS.md:29` vs Global Governance Core Part III (`P-8 Inclusivity/ergonomics`) and `Phase 9 Execution Prompt §7 & §13 OBS-3`; backed up `AGENTS.md` (`SHA-256: A7FEF01124F73931E5267238139010BA011A0D27EF2FD4E7EA86206AB86961A4`) prior to edit (`R-BACKUP-FIRST`).
- **Alternatives Rejected:** Leaving `P-8` misaligned with the canonical `P-1..P-12` profile contract.
- **APPROVED BY:** "9. Proceed end to end. You now know what needs to be done." (2026-11-12T18:26:20-05:00)

## D-026 / ADR-0026 (`GW-T09`..`GW-T12`): Native Desktop Icon, Loopback Gateway Sidecar & Stage 2 Coalition Deliverables
- **Date:** 2026-11-13
- **Decision:** Deliver native standalone desktop launch and complete all Stage 2 items from the Anthropic-drafted Phase 9 specification (`polemos-global-coalition-prompt.md` sections 2, 5, and 7) across four atomic tasks:
  1. **`GW-T09` (Desktop Icon, Loopback CSP & Gateway Sidecar):** Replace placeholder stub icons in `apps/desktop-tauri/icons/` with multi-resolution Project Polemos C4ISR geodesic-reticle icons (`32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.png`, and multi-frame `icon.ico`), permit strictly loopback `127.0.0.1:18088` and `127.0.0.1:8080` HTTP/WebSocket origins in `apps/desktop-tauri/tauri.conf.json` `connect-src`, auto-bootstrap sibling `cloud-gateway` when `127.0.0.1:18088` is unoccupied (`apps/desktop-tauri/src/gateway_sidecar.rs`), and create the Windows Desktop shortcut `C:\Users\SenanSumrein\Desktop\Polemos.lnk` (`tools/install-desktop-shortcut.ps1`).
  2. **`GW-T10` (Ring 1B `sim-core` Coalition Formations & `ChaCha8Rng` Uncertainty Stream):** Add `crates/sim-core/src/coalition_formations.rs` (`wasm32-unknown-unknown` clean) instantiating Operational and Strategic formations directly from sealed `ValidatedForcePackage` capability tokens and sampling bounded `[low, value, high]` `SourcedValue` intervals deterministically via `SubsystemRngTag::CoalitionUncertainty`.
  3. **`GW-T11` (Stage 2 Any-Dyad Geodesic Theater Generator, Tier L Verifier & Classroom Injects):** Add `services/cloud-gateway/src/dyad_theater_gen.rs` (`theater_ref = "auto_dyad"` / `"dyad:*"`, `POST /api/v1/theaters/generate`) deriving WGS-84 Vincenty geodesic midpoints, azimuth-aligned staging bases, adaptive zoom, and Boulding `LSG` multipliers for any recognized state dyad or coalition; add `services/cloud-gateway/src/tier_a_and_local_api.rs` (`POST /api/v1/sources/verify-local` returning SHA-256 `LocalDatasetReceipt` records with zero raw Tier L byte leakage per `GWS-2`, and White-Cell `POST /api/v1/adjudication/inject` for `UC-4` classroom seminar injects).
  4. **`GW-T12` (Guided Tier A Student Builder, CSV Template, Alliance Hints & DTO Parity):** Add guided point-and-click Tier A cited inventory entry + CSV template download/import (`GWS-5`), clickable treaty/alliance bloc hints, classroom inject controls, Monte Carlo sweep CSV export, and exact Rust-to-TypeScript DTO alignment inside the lazy `CoalitionLabView` chunk (`D-018`).
- **Evidence:** `apps/desktop-tauri/tauri.conf.json:38-50`, `apps/desktop-tauri/icons/icon.ico` (`137 B` stub), `polemos-global-coalition-prompt.md` lines 113-122, 199-201, 223-236; backed up `memory/DECISION_LOG.md` (`SHA-256: F71C4D9D9388C3DF17BACCB35A7CA7521EC8EDF86B53AA356069CA09607929B8`) prior to append (`R-BACKUP-FIRST`).
- **Alternatives Rejected:** Retaining `137 B` placeholder icons or blocked loopback `connect-src` in `desktop-tauri`; requiring Docker Desktop to run `Polemos.lnk`; restricting global coalition play to the 4 Stage 1 preset theaters; requiring IR students to hand-type raw `ForceInventory` JSON without a guided form or CSV template.
- **APPROVED BY:** "Create a desktop icon and let's continue the development based on the items that have been generated via Anthropic model" (2026-11-13T12:14:14-05:00)
