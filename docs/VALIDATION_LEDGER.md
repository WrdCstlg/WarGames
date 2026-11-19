# Project Polemos -- Phase 1 Multi-Persona Validation Ledger

## Phase 1 Summary
- **Status:** PASS
- **Workspace Root:** `c:/AI Projects/WarGames`
- **Mission Control Telemetry:** `http://127.0.0.1:4400`

---

## Persona 1: Military Operations Research Auditor (MORS)
- **Target Suite:** `crates/data-ingest/tests/mors_schema_constraints.rs`
- **Command:** `node .polemos-ops/run-logged.mjs P1-T06 cargo test -p data-ingest --test mors_schema_constraints`
- **Invariants Verified:**
  1. Non-positive `mass_kg <= 0.0` rejected by SQLite `CHECK (mass_kg > 0.0)` constraint.
  2. Out-of-bounds `pk_base > 1.0` rejected by `CHECK (pk_base BETWEEN 0.0 AND 1.0)` constraint.
  3. Negative `magazine_qty < 0` rejected by `CHECK (magazine_qty >= 0)` constraint.
  4. Negative `readiness_pct < 0.0` rejected by `CHECK (readiness_pct BETWEEN 0.0 AND 1.0)` constraint.
  5. `rtree_scenario_units` spatial index stays synchronized across `INSERT`, `UPDATE`, and `DELETE` triggers.
  6. `MorsConservationVerifier` enforces exact hull, munition, and fuel conservation across disaggregation and re-aggregation.
- **Verdict:** `PASS`

---

## Persona 2: Deterministic Systems & Native Performance Auditor
- **Target Suites:**
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo test -p sim-core --test architecture_dag`
  - `cargo check -p polemos-schemas -p sim-geodesy -p sim-invariants -p sim-core --target wasm32-unknown-unknown`
  - `cargo test -p sim-core` (`chacha8_rng_hierarchy_is_bit_identical_across_1000_tuples`)
  - `cargo test -p desktop-tauri` (`serves_http_206_partial_content_and_blocks_path_traversal`)
- **Invariants Verified:**
  1. `std::collections::HashMap` and `std::collections::HashSet` banned via `clippy::disallowed_types`.
  2. Zero upward dependency edges across Rings 0, 1, 2, and 3; zero forbidden runtime/storage crates (`tokio`, `rusqlite`, `duckdb`, `wgpu`, `axum`) in Ring 0 and Ring 1; `duckdb` confined strictly to `sim-analytics` and `data-ingest`.
  3. Ring 0 and Ring 1 crates compile cleanly for `wasm32-unknown-unknown`.
  4. `ChaCha8Rng` key derivation from `(master_seed, tick_index, subsystem_tag, entity_id)` is 100% deterministic across 1,000 tuples with zero OS entropy calls.
  5. `polemos-asset://` serves `206 Partial Content` with `Content-Range` and `Accept-Ranges: bytes` while rejecting `..` path traversal with `403 FORBIDDEN`.
- **Verdict:** `PASS`

---

## Persona 3: Geospatial, Symbology & Standards Auditor
- **Target Suite:** `crates/data-ingest/tests/geo_sql_and_msdl_audit.rs`
- **Command:** `node .polemos-ops/run-logged.mjs P1-T06 cargo test -p data-ingest --test geo_sql_and_msdl_audit`
- **Invariants Verified:**
  1. `sql/postgres/0001_init.sql` parses cleanly via `sqlparser` (`PostgreSqlDialect`) and verifies `GEOGRAPHY(PointZ, 4326)`, `GEOGRAPHY(LineStringZ, 4326)`, GIST spatial indexes, and TimescaleDB `create_hypertable` calls (`sim_tick_states`, `sim_combat_events`, `sim_supply_ledger`).
  2. `sql/duckdb/0001_telemetry_olap.sql` executes cleanly in embedded DuckDB and stores precomputed WGS-84 ellipsoid `geodesic_range_m` without planar `ST_Distance` distortions.
  3. Canonical SISO MSDL scenario fixture validates against `msdl_scenario.schema.json` while malformed MIL-STD-2525E SIDCs are rejected.
- **Verdict:** `PASS`

---

## Persona 4: Formal Invariant & Adversarial AI Safety Auditor
- **Target Suite:** `packages/schemas/tests/cbml_fuzz_validation.rs`
- **Command:** `node .polemos-ops/run-logged.mjs P1-T06 cargo test -p polemos-schemas --test cbml_fuzz_validation`
- **Invariants Verified:**
  1. `proptest` fuzzing across 1,000 adversarial C-BML JSON payloads (out-of-bounds WGS-84 coordinates, negative/zero salvo counts, hallucinated extra properties, mismatched payload discriminators, empty target lists) achieves 100% deterministic rejection with zero panics.
  2. Valid C-BML orders round-trip cleanly through `OrderEnvelope` FlatBuffers binary serialization and mint a sealed `sim_invariants::ValidatedOrder` capability token.
- **Verdict:** `PASS`

---

## Persona 5: Multiplayer Security, Air-Gap & Data Licensing Auditor
- **Target Suites:**
  - `cargo test -p cloud-gateway` (`blue_command_serializer_strips_truth_entities_and_raw_red_coordinates_at_byte_level`, `ws_session_query_fails_closed_on_missing_or_unknown_role`)
  - `cargo test -p data-ingest --test mors_schema_constraints` (`chk_license_commercial_gate`)
  - `cargo test -p desktop-tauri` (`serves_http_206_partial_content_and_blocks_path_traversal`)
- **Invariants Verified:**
  1. `cloud-gateway` `BlueCommand` serializer enforces `filter_mode = FactionSensorFiltered`, omits `truth_entities`, and strips raw Red `f64` coordinate byte sequences at the FlatBuffers binary level.
  2. `cloud-gateway` `WsSessionQuery::parse_role` fails closed (`400 Bad Request`, `SE-4` / `R-MUTATION-PROOF`) on missing or unrecognized RBAC session roles over HTTP and WebSocket upgrades.
  3. `chk_license_commercial_gate` in both PostgreSQL and SQLite rejects `(license_tier = 'NON_COMMERCIAL_RESTRICTED', commercial_build_allowed = TRUE)`.
- **Verdict:** `PASS`

---

## Enterprise CI/CD Pipeline Sign-Off (`P1-T07`)
- **Workflow File:** `.github/workflows/ci.yml`
- **Verified Stages (`100% PASS`):**
  1. `Test-InstructionDisplacement.ps1`, zero em-dash scan (`EmDashHits: 0`), zero attribution-trailer/secret scan, zero handwritten `unsafe` scan, and `flatc v24.3.25` Rust/TS zero-drift verification (`FlatBuffersDriftFiles: 0`).
  2. `pnpm install --frozen-lockfile --offline` (`allowBuilds: { esbuild: true }`), `pnpm lint:boundaries`, `pnpm -r typecheck`, and `pnpm -r build`.
  3. `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` (with isolated `D-005` `load_tauri_context()` wrapper), `deny.toml` SPDX allowlist + crates.io source check (`UnlistedLicenseCrates: 0`), and `Cargo.toml` `rust-version = "1.90"` alignment.
  4. `cargo check -p polemos-schemas -p sim-geodesy -p sim-invariants -p sim-core --target wasm32-unknown-unknown`, `cargo test --workspace` (`14 passed; 0 failed` + `10` doc-test suites), `cargo build --workspace`, and live-socket `cloud-gateway.exe` `/healthz` + fail-closed `400` + WebSocket `PLWS` binary frame verification.


---

# Project Polemos -- Phase 2 Multi-Persona Validation Ledger (`P2-T01`..`P2-T05`)

## Phase 2 Summary
- **Status:** `PASS`
- **Decision Reference:** `D-008 / ADR-0008` (`memory/DECISION_LOG.md`)

### Persona 1: Military Operations Research Auditor (MORS)
- **Target Suites:**
  - `node .polemos-ops/run-logged.mjs P2-T05 cargo test -p sim-invariants` (`2 passed; 0 failed`)
  - `node .polemos-ops/run-logged.mjs P2-T05 cargo test -p sim-core --test phase2_multiscale_simulation` (`4 passed; 0 failed`)
- **Invariants Verified:**
  1. Odd hull (`45`) and munition (`1,765`) formations partition deterministically via largest-remainder distribution (`[12, 11, 11, 11]` hulls) and re-aggregate with zero hull, round, or fuel mass loss (`R-MUTATION-PROOF`: `P2T02_MutationBrokenExitCode=101` -> `0`).
  2. Multi-scale battalion disaggregation -> geodesic maneuver -> Hughes tactical salvo combat -> re-aggregation conserves exact global mass (`active + expended_or_destroyed == initial` to `< 1e-6 kg` fuel; `R-MUTATION-PROOF`: `P2T05_MutationBrokenExitCode=101` -> `0`).
  3. 4th-order Runge-Kutta (`solve_lanchester_rk4`) conserves both Lanchester Aimed Square (`c_B B^2 - c_R R^2`) and Area Linear (`c_B B - c_R R`) invariants within `< 1e-8` across mid-battle and annihilation boundaries.
- **Verdict:** `PASS`

### Persona 2: Deterministic Systems & Native Performance Auditor
- **Target Suites:**
  - `node .polemos-ops/run-logged.mjs P2-T05 cargo test -p sim-core --test phase2_multiscale_simulation` (`persona2_independent_worlds_produce_bit_identical_sha256_hashes_across_multiscale_campaign`)
  - `node .polemos-ops/run-logged.mjs P2-T03 cargo check -p polemos-schemas -p sim-geodesy -p sim-invariants -p sim-core --target wasm32-unknown-unknown`
- **Invariants Verified:**
  1. Independent `DeterministicWorldEcs` instances with identical seeds produce bit-identical `[u8; 32]` SHA-256 digests across every tick of multi-scale disaggregation, geodesic movement, salvo fire, re-aggregation, and Lanchester adjudication.
  2. Canonical IEEE-754 bit hashing (`(val + 0.0).to_bits()`) normalizes signed zero without float equality comparisons, compiling cleanly on both `x86_64-pc-windows-msvc` and `wasm32-unknown-unknown`.
- **Verdict:** `PASS`

### Persona 3: Geospatial, Symbology & Standards Auditor
- **Target Suites:**
  - `node .polemos-ops/run-logged.mjs P2-T05 cargo test -p sim-geodesy` (`5 passed; 0 failed`, including 500 `proptest` direct/inverse reciprocity cases)
  - `node .polemos-ops/run-logged.mjs P2-T04 cargo test -p data-ingest --test geo_sql_and_msdl_audit` (`4 passed; 0 failed`)
- **Invariants Verified:**
  1. `Wgs84GeodesicSolver` matches Geoscience Australia Flinders Peak -> Buninyong (`54,972.271 m` within `< 5 mm`), pole-to-pole meridian (`20,003,931.458 m`), 5-step Newton-Bowring `Wgs84Coord::from_ecef` (`< 0.1 mm`), and 500 `proptest` direct/inverse reciprocity vectors (`< 0.05 m`).
  2. `hull_weighted_wgs84_centroid` prevents wide-area ECEF chord sag during formation re-aggregation.
  3. `sim-core` Hughes salvo and Lanchester engagements emit exact Vincenty `geodesic_range_m` records directly into `DuckDbTelemetryStore`.
- **Verdict:** `PASS`

### Persona 4: Formal Invariant & Adversarial AI Safety Auditor
- **Target Suites:**
  - `node .polemos-ops/run-logged.mjs P2-T05 cargo test -p sim-invariants`
  - `node .polemos-ops/run-logged.mjs P2-T05 cargo test -p sim-core --test phase2_multiscale_simulation` (`persona3_and_persona4_geodesic_kinematics_fuel_clamp_and_tamper_rejection`)
- **Invariants Verified:**
  1. `ValidatedDisaggregation` and `ValidatedReaggregation` are sealed inside `sim-invariants` via private `SealedCapabilityToken`.
  2. `DeterministicWorldEcs` rejects direct tactical orders to inactive disaggregated containers (`InactiveDisaggregatedContainer`), mismatched parent/child conservation snapshots (`ScaleConservationMismatch`), and partial/duplicate child re-aggregation (`InvalidReaggregationState`).
- **Verdict:** `PASS`

### Persona 5: Multiplayer Security, Air-Gap & Data Licensing Auditor
- **Target Suite:** `node .polemos-ops/run-logged.mjs P2-T05 cargo test -p cloud-gateway` (`3 passed; 0 failed`)
- **Invariants Verified:**
  1. Disaggregated Red tactical sub-formations (`8001..=8004`) are stripped completely at the FlatBuffers byte level from `BlueCommand` `WorldStateFrame` payloads (zero raw `f64` coordinate byte leaks), while `WhiteCellAdjudicator` receives active children (`parent_formation_id = 8000`) and skips inactive parent container shells (`R-MUTATION-PROOF`: `P2T04_MutationBrokenExitCode=101` -> `0`).
- **Verdict:** `PASS`


---

# Project Polemos -- Stage 2 Enterprise CI/CD, DevSecOps & Release Promotion Ledger (`D-009`..`D-011`)

## Stage 2 Summary
- **Status:** `PASS`
- **Decision References:** `D-009`, `D-010`, `D-011` (`memory/DECISION_LOG.md`)
- **Workflow Files:** `.github/workflows/ci.yml`, `.github/workflows/cd-release.yml` (`rhysd/actionlint:1.7.7` -> `0` errors)

### 1. DevSecOps Supply-Chain & Secret Scanning (`D-009`, `D-010`)
- **`osv-scanner v2.7.0` (`ghcr.io/google/osv-scanner:v2.7.0 scan source --config=/repo/.osv-scanner.toml -r /repo`):**
  - Eliminated 13 of 15 transitive CVEs at the lockfile root (`rusqlite` `0.32 -> 0.42` / `libsqlite3-sys 0.40.0` resolving `RUSTSEC-2026-0459`; `pnpm-workspace.yaml` `overrides` upgrading `handlebars >= 4.7.10` and `minimatch >= 11.0.1`, eliminating all 12 npm advisories including Critical `CVSS 9.8` `GHSA-2w6w-674q-4c4q` and `GHSA-8r5x-fm3f-whwj`).
  - Scoped review-dated carve-outs in `deny.toml` and `.osv-scanner.toml` solely for upstream Tauri v2 Linux GTK3 target crates (`GHSA-wrw7-89jp-8q8g` / `RUSTSEC-2024-0429` and `RUSTSEC-2024-0370`).
  - **Verdict:** `PASS` (`OsvScannerExit=0`, `UnlistedLicenseCrates=0`).
- **`gitleaks v8.24.2` (`zricethezav/gitleaks:v8.24.2 detect --source=/repo --config=/repo/.gitleaks.toml --gitleaks-ignore-path=/repo/.gitleaksignore`):**
  - Renamed test float variables `secret_red_*` -> `hidden_red_*` in `services/cloud-gateway/src/lib.rs` and fingerprint-pinned historical commit `860fd1c` in `.gitleaksignore` with `[extend] useDefault = true` intact.
  - **Verdict:** `PASS` (`GitleaksDetectExit=0`, `0` leaks across full commit history).

### 2. Dynamic Quality & NFR Ratchets (`D-H13` / `D-011`) + `SE-3` Modeling
- **Ratchet Gate (`node tools/check-ratchets.mjs` + `.quality/thresholds.json`):**
  - `Logic.max_lines`: `19` files, `T=300`, `N=435`, `H=500`, `current_p75=435`, `files_over_N=4` (all locked by `B_f` baselines).
  - `View.max_lines`: `3` files, `T=250`, `N=250`, `H=400`, `current_p75=57`, `files_over_N=0`.
  - NFR ceilings: `ui_bundle_js_bytes = 225,252 / 250,000 B`, `workspace_rust_tests = 26 / 26`, `handwritten_unsafe_files = 0`, `em_dash_tracked_files = 0`.
  - **`R-MUTATION-PROOF`:** Lowering `B_f` on `services/cloud-gateway/src/lib.rs` (`457 -> 450`) and raising floor to `27` exited `1` (`RatchetLineMutationBrokenExit=1`); restoring exited `0` (`RatchetPassExit=0`).
- **`SE-3` Architecture Diagrams (`docs/ARCHITECTURE.md`):**
  - Added 12-node `classDiagram` (`MissingArchPaths=0` via `Test-Path`) and multi-actor `sequenceDiagram` covering fail-closed `400 Bad Request` RBAC rejection, `OrderValidator` error return, Vincenty + `ChaCha8Rng` tick execution, and `PLWS` Fog-of-War serialization.

### 3. Non-Root OCI Containerization, Parameterized Compose & `R-VERSIONED` Release Promotion (`D-011`)
- **Non-Root Container (`services/cloud-gateway/Dockerfile`, `polemos-cloud-gateway:stage2`):**
  - Multi-stage `rust:1-slim-bookworm` (`--release --locked`) -> `debian:stable-slim` (`30.48 MB`, `UID 10001:10001`).
  - Configurable `POLEMOS_GATEWAY_BIND` (`services/cloud-gateway/src/config.rs`, `R-MUTATION-PROOF`: `ConfigMutationBrokenExit=101 -> 0`) and built-in `--healthcheck` probe (`ContainerSelfHealthcheckExit=0`).
  - Live container smoke gate verified `/healthz` (`200`), fail-closed RBAC (`400`), and `BlueCommand` WebSocket `PLWS` binary frame (`120 B`, `ContainerSmokeOverall=PASS`).
- **Parameterized Compose (`docker-compose.dev.yml` + `.env.example`):**
  - Verified fail-closed rejection when `POLEMOS_PG_PASSWORD` is unset (`ComposeMissingPasswordExit=1`) and host port `55432` default (`ComposeValidExit=0`, avoiding host port `5432` collision).
- **Release Promotion Bundle (`tools/package-release.mjs`):**
  - **`R-MUTATION-PROOF`:** Refused promotion prior to `--release` build (`PackageReleaseMissingBinsExit=1`), then assembled `target/release-bundle/SHA256SUMS.txt` and `target/release-bundle/release-manifest.json` from `--release --locked --features desktop-tauri/custom-protocol` artifacts (`lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`).



---

# Project Polemos -- Swarm Verification, Multi-Ring Expansion & Live Compose Deployment Ledger (`D-012`)

## Swarm Cycle Summary (`D-012`)
- **Status:** `PASS`
- **Decision Reference:** `D-012 / ADR-0012` (`memory/DECISION_LOG.md`)
- **Linear `main` Cherry-Pick Sequence:** `cc974f8` (`viewshed-los`), `973a124` (`ai-analytics`), `6652409` (`c4isr-ui`), `47470de` (`gateway-deploy`), `e9dd17d` (`adversarial-qa`) (`PairwiseOverlaps = 0`)

### 1. Five-Workstream Mutation-Proven Audit (`5/5 PASS`)
1. **`viewshed-los` (`crates/sim-compute-gpu` -- `5 passed; 0 failed`):**
   - Verified `ElevationDemGrid` bilinear DEM post sampling (`dem.rs`), `CpuReferenceViewshedEngine` radial `Wgs84GeodesicSolver` ray marching with `4/3`-Earth curvature + refraction drop `d^2 / (2 * (4/3) * R_earth)` and monotonic horizon occlusion (`cpu_viewshed.rs`), and 64-byte 16-byte-aligned `VIEWSHED_LOS_WGSL` shader contract (`shader_contract.rs`).
   - **`R-MUTATION-PROOF`:** Zeroing curvature drop and horizon slope updates exited `101` (`3 failed`); restoring exited `0`.
2. **`ai-analytics` (`crates/sim-ai-c2`, `crates/sim-analytics` -- `6 passed; 0 failed`):**
   - Verified `HtnDoctrinePlanner` (`planner.rs`) task decomposition, SKU salvo ceiling clamps, and mandatory `OrderValidator::validate_json` -> sealed `ValidatedOrder` minting (`4 passed`), plus `DuckDbTelemetryStore` OLAP `summarize_run_lethality`, `record_run_outcome`, and `summarize_monte_carlo_sweep` (`p50`/`p90` quantiles and loss-exchange ratios, `2 passed`).
   - **`R-MUTATION-PROOF`:** Bypassing `Hold` ROE / SKU ceilings in `sim-ai-c2` and perturbing `SUM`/`QUANTILE_CONT` in `sim-analytics` both exited `101`; restoring exited `0`.
3. **`c4isr-ui` (`packages/symbology-msdl`, `packages/ui-client` -- `View` + bundle gates `PASS`):**
   - Verified deterministic MIL-STD-2525E 20-digit SIDC validation and NATO SVG rendering (`symbology-msdl/src/index.ts`) and React 19 C4ISR console (`App.tsx`, `GatewayClient.ts`, `TrackTable.tsx`, `OrderConsole.tsx`, `cbmlValidation.ts`, `plwsWire.ts`, `tacticalRoster.ts`) with `SL-13` Fog-of-War wire inspection and symmetric unmount cleanup.
   - **`R-MUTATION-PROOF`:** Perturbing `FRIEND` fill (`#80E0FF -> #FF8080`) exited `1`; restoring exited `0`.
4. **`gateway-deploy` (`services/cloud-gateway`, `docker-compose.dev.yml`, `.env.example` -- `6 passed; 0 failed`):**
   - Verified fail-closed RBAC `GET /api/v1/status` (omitting `truth_entity_count` for non-White-Cell roles per `SL-13`) and `POST /api/v1/orders` (`400`/`403`/`422`/`409` error envelopes), loopback-only CORS (`cors.rs`), and non-root `UID 10001:10001` Compose orchestration (`POLEMOS_GATEWAY_PORT=18088`, `POLEMOS_PG_PORT=15432`).
   - **`R-MUTATION-PROOF`:** Leaking `truth_entity_count` to non-White-Cell sessions exited `101`; restoring exited `0`.
5. **`adversarial-qa` (`crates/sim-core/tests`, `apps/desktop-tauri/tests` -- `5 passed; 0 failed`):**
   - Verified antimeridian (`+179.95` to `-179.95`), polar (`85 deg N -> 88.5 deg N`), and near-antipodal fuel clamps, 60-tick multi-echelon disaggregation/salvo/re-aggregation MORS conservation (`< 1e-5 kg`) + SHA-256 replay lock, 12-vector ECS tamper rejection matrix, `polemos-asset://` traversal/null-byte/range fuzzing + 6-chunk PMTiles v3 `206` reassembly, and concurrent Tokio IPC isolation.
   - **`R-MUTATION-PROOF`:** Perturbing hull conservation (`+1`) and `403 FORBIDDEN` traversal expectation both exited `101`; restoring exited `0`.

### 2. Monotonic `D-H13` Ratchet Tightening & Enterprise CI/CD Sweep
- **Tightened `.quality/thresholds.json` (`node tools/check-ratchets.mjs` -> `0` violations):**
  - `Logic.max_lines`: `26` files, `T=300`, `N` tightened `435 -> 300`, `H=500`, `current_p75=278`, `files_over_N=5` (`services/cloud-gateway/src/lib.rs` `B_f` lowered `457 -> 455`; untouched pre-existing `packages/schemas/src/lib.rs` locked at `B_f=435`).
  - `View.max_lines`: `9` files, `T=250`, `N=250`, `H=400`, `current_p75=183`, `files_over_N=0`.
  - NFR ceilings: `ui_bundle_js_bytes = 248,810 / 250,000 B`, `workspace_rust_tests = 44 / 44` (floor raised `26 -> 44`), `handwritten_unsafe_files = 0`, `em_dash_tracked_files = 0`.
- **Enterprise CI/CD & DevSecOps Gates:**
  - `Test-InstructionDisplacement.ps1 -SkipMachineChecks` -> `0` repo findings (`Exit 0`; 2 host CLI `CLAUDE-TOO-OLD` version warnings mitigated by `@AGENTS.md` in `CLAUDE.md`).
  - `pnpm install --frozen-lockfile --offline`, `pnpm lint:boundaries`, `pnpm -r typecheck`, `pnpm -r build` -> `Exit 0`.
  - `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `wasm32-unknown-unknown` Ring 0/1 check -> `Exit 0`.
  - `cargo test --workspace` (debug) and `cargo test --workspace --release --locked` -> `44 passed; 0 failed` (`Exit 0`).
  - `rhysd/actionlint:1.7.7`, `ghcr.io/google/osv-scanner:v2.7.0`, and `zricethezav/gitleaks:v8.24.2` -> `Exit 0`.

### 3. Live Local Docker Compose Deployment (`127.0.0.1:18088`)
- **Active Containers:** `polemos-postgres-timescale` (`healthy`, `127.0.0.1:15432->5432/tcp`) and `polemos-cloud-gateway` (`healthy`, `127.0.0.1:18088->8080/tcp`, `uid=10001(polemos) gid=10001(polemos)`, `--healthcheck` `Exit 0`).
- **Live Endpoint Smoke Verification (`LIVE_GATEWAY_E2E_SMOKE_ALL_PASS`):**
  1. `GET /healthz` -> `200 OK` (`{"fow_enforcement":"strict_server_side","service":"polemos-cloud-gateway","status":"ok"}`).
  2. `GET /api/v1/status` (no role) -> `400 Bad Request` (`INVALID_ROLE`, fail-closed `SE-4`).
  3. `GET /api/v1/status?role=BlueCommand` -> `200 OK` (`filter_mode = "FactionSensorFiltered"`, `truth_entity_count` omitted per `SL-13`).
  4. `GET /api/v1/status?role=WhiteCellAdjudicator` -> `200 OK` (`filter_mode = "WhiteCellGroundTruth"`, `truth_entity_count = 0`).
  5. `POST /api/v1/orders?role=BlueCommand` (invalid C-BML JSON) -> `422 Unprocessable Entity` (`BAD_CBML`), `state_sha256_hex` verified unchanged (`7ab7093fd865731dacb6a53e6d790bd318ba1f7ca4e0fd07c3ab24987343268e`).
  6. `WS ws://127.0.0.1:18088/ws/sim/live-deploy?role=BlueCommand` -> `120`-byte binary FlatBuffers frame with `file_identifier = "PLWS"`.


---

# Project Polemos -- Live Demonstration COP & Seeded Theater Ledger (`D-013`)

## Demonstration Summary (`D-013`)
- **Status:** `PASS`
- **Decision Reference:** `D-013 / ADR-0013` (`memory/DECISION_LOG.md`)
- **Seeded Backend & UI Modules:** `services/cloud-gateway/src/theater_seed.rs` (`8 passed; 0 failed`, `R-MUTATION-PROOF`: `TheaterSeedMutationBrokenExit=101 -> 0`) and `packages/ui-client/src/TheaterMap.tsx` + live `/api/v1/status` / `PLWS` sync (`DEFAULT_GATEWAY_URL = "http://127.0.0.1:18088"`).
- **Tightened `D-H13` Ratchets (`node tools/check-ratchets.mjs` -> `0` violations):**
  - `services/cloud-gateway/src/lib.rs` `B_f`: lowered `455 -> 450`.
  - `View.max_lines.last_p75`: lowered `183 -> 157` (`files_over_N = 0`).
  - `ui_bundle_js_bytes`: `249,992 / 250,000 B`.
  - `workspace_rust_tests`: `46 / 46` (floor raised `44 -> 46`).


---

# Project Polemos -- Joint Multi-Domain Conventional Wargaming System Ledger (`D-014`)

## Wargaming System Summary (`D-014`)
- **Status:** `PASS`
- **Decision Reference:** `D-014 / ADR-0014` (`memory/DECISION_LOG.md`)
- **Playable Theaters (4 Real-World Multi-Domain Scenarios):**
  1. `suwalki_baltic` -- NATO vs Northern Coalition Joint Air, Maritime, Submarine, Mechanized Infantry, Armor, HIMARS & Patriot/S-400 Campaign (`20` units).
  2. `taiwan_strait` -- Carrier Strike Group, F-35C/J-20 Air Superiority, Attack Submarines, Coastal ASM & Amphibious Infantry Campaign (`18` units).
  3. `korean_peninsula` -- DMZ Combined Arms Mechanized Infantry, K2/T-72B3 Armor, MLRS Counter-Battery & AEGIS Naval Strike Campaign (`18` units).
  4. `eastern_med` -- Carrier Air Wing, FREMM/Admiral Gorshkov Surface Action Groups, Conventional Submarines & Airborne Expeditionary Campaign (`16` units).

### 1. Ring 1A Formal `NoWmdInvariant` (`crates/sim-invariants/src/wmd_gate.rs`)
- **Target Suites:**
  - `cargo test -p sim-invariants --test conservation_and_wmd_audit` (`3 passed; 0 failed`)
  - `cargo test -p cloud-gateway --test wargame_campaign_e2e` (`1 passed; 0 failed`)
- **Invariants Verified:**
  1. Nuclear, thermonuclear, biological, chemical, radiological, and strategic WMD identifiers (`SKU-B61-12-NUCLEAR`, `SKU-VX-CHEMICAL-WARHEAD`, `SKU-POSEIDON-THERMONUCLEAR`, `ICBM`, `SLBM`, `SARIN`, `NOVICHOK`, `ANTHRAX`, `DIRTY-BOMB`) are rejected deterministically across `EngageOrder`, `ResupplyOrder`, and `IndustrialProductionOrder` payloads with `InvariantError::ProhibitedWmdWeapon` -> `HTTP 422 WMD_PROHIBITED`, leaving `DeterministicWorldEcs` SHA-256 unchanged.
  2. Conventional Air Force, Navy, Submarine, Infantry, Armor, Artillery, and Air Defense weapons (`SKU-AIM120D`, `SKU-AGM158B-JASSM`, `SKU-LRASM`, `SKU-TOMAHAWK-BLK5`, `SKU-MK48-ADCAP`, `SKU-GMLRS-M31`, `SKU-155MM-EXCALIBUR`, `SKU-120MM-APFSDS`, `SKU-SM6-PAC3`) pass without false positives.
  3. **`R-MUTATION-PROOF`:** Bypassing `enforce_conventional_only_order` in `crates/sim-invariants/src/wmd_gate.rs` and remapping `ProhibitedWmdWeapon` in `services/cloud-gateway/src/api.rs` both exited `101` (`WmdMutationBrokenExit=101`, `GatewayWmdMutationBrokenExit=101`); restoring exited `0`.
- **Verdict:** `PASS`

### 2. Multi-Theater Campaign Engine, Dynamic Radar/Sonar FoW & Playable Map UI
- **Target Suites & Gates:**
  - `cargo test -p cloud-gateway` (`9 passed; 0 failed`)
  - `pnpm lint:boundaries`, `pnpm -r typecheck`, `pnpm -r build` (`Exit 0`)
  - `node tools/check-ratchets.mjs` (`Exit 0`, `0` violations)
- **Invariants Verified:**
  1. `GET /api/v1/cop?role=BlueCommand` returns friendly truth units + noisy radar/sonar `ChaCha8Rng` CEP tracks (`Wgs84GeodesicSolver`) while omitting all opposing `EntityTruthRecord` units (`SL-13`).
  2. `POST /api/v1/step` advances `DeterministicWorldEcs` ticks, invokes `HtnDoctrinePlanner` for conventional AI opponent counter-maneuvers/salvos, and records Vincenty `geodesic_range_m` BDA engagements.
  3. `POST /api/v1/deploy` spawns Air Force, Navy, Submarine, Infantry, Armor, Artillery, and SAM reserves; `POST /api/v1/scenario` hot-swaps any of the 4 theaters cleanly.
  4. Interactive Web Mercator slippy + air-gapped vector geographic map (`WorldMapViewport.tsx`), branch-filtered Joint ORBAT (`OrbatPanel.tsx`), and Conventional Launcher HUD (`CommandHud.tsx`) compile within `249,852 / 250,000 B` (`View p75 = 217 <= 250`, all 11 `services/cloud-gateway/src/*.rs` files `<= 299` lines, removing `services/cloud-gateway/src/lib.rs` `B_f=450` completely, and raising `workspace_test_pass_floor` from `46` to `48`).
- **Verdict:** `PASS`


---

# Project Polemos -- Phase 9 Global Coalition Wargaming on Open-Source Force Data Ledger (`D-015`..`D-025`)

## Phase 9 Summary (`GW-T00`..`GW-T08`)
- **Status:** `PASS`
- **Decision References:** `D-015` through `D-025` (`memory/DECISION_LOG.md`)
- **Hash-Pinned Execution Prompt:** `docs/PHASE_9_EXECUTION_PROMPT.md` (`SHA-256: 39C9340E6988644C7F8A0C93EEB7A1625ABE4FECC1BA527DA741390D3BDE58BE`)

### 1. Atomic Task & Mutation-Proof Ledger (`GW-T00`..`GW-T08`)
1. **`GW-T00` (`c8fdd6e` on `spike/osint-sources`, unmerged spike):** Live HTTP verification of COW, SIPRI, UCDP, ATOP, CIA World Factbook sunset & Wayback archive, Natural Earth, World Bank WDI (`MS.MIL.*` carve-out), RAND Crossref DOIs, GFP (`HTTP 403` -> `CITE_ONLY`), and 20/20 country coverage (`docs/DATA_SOURCES.md`).
2. **`GW-T01` (`52e4369`):** Draft 2020-12 JSON Schemas (`country_profile`, `force_inventory`, `coalition_scenario`, `data_manifest`), triple-engine SQL `0002_provenance_redistribution.sql` (`chk_redistribution_gate`), and `polemos-schemas` `SourcedValue` + `D-023` multi-source precedence resolver (`R-MUTATION-PROOF`: inverted `low > high` bound guard failed then passed).
3. **`GW-T02` (`21b46e5`, `57fb79d`):** Ring 1A sealed `ValidatedCoalition` & `ValidatedForcePackage` (Hamilton largest-remainder conservation across 256 `proptest` cases) and `NoWmdInvariant` verification proving nuclear-powered conventionally armed `CLS-SSN` with Mk-48 torpedoes passes while strategic `SSBN` is rejected (`R-MUTATION-PROOF` verified).
4. **`GW-T03` (`d726678`):** Embedded & directory-verified 45-country `2025` baseline + `2021` backcast `FrozenForceSnapshot` (`SHA-256` canonical digest) and DuckDB `read_csv_auto` local importers for COW `NMC`, SIPRI `MILEX`, and `ATOP` (`R-MUTATION-PROOF` verified).
5. **`GW-T04` (`6def78b`):** `sim-analytics` COW CINC 6-indicator shares, transparent user-weighted Open Composite Index, Tellis (`MR-1110`) 3-realm contrast, Boulding (`1962`) Vincenty `LSG`, `D-019` (`RAND RR-3144`) `ExistentialDeterrenceStandoff` + `ChaCha8Rng` Monte Carlo + Tornado + Lempert (`MR-1626`) `RDM` regret matrix, and DuckDB CSV/Parquet export (`R-MUTATION-PROOF` verified).
6. **`GW-T05a` (`bd89e31`, `BP` ONLY):** Extracted provenance-tagged catalog tables (`catalog_provenance_data.rs`) with bit-identical ECS `state_sha256_hex` parity across `GatewayAppState::default()` and all 4 joint theaters.
7. **`GW-T05b` (`5d62a7b`, `BC`):** Added `/api/v1/countries`, `/api/v1/countries/:iso3`, `/api/v1/sources`, `/api/v1/ledger`, `/api/v1/runs/:run_id`, `/api/v1/coalitions/validate`, `/api/v1/scenarios/coalition`, and White-Cell `/api/v1/adjudication/override`, attached `SourcedValue` provenance to all 15 conventional weapons (`OBS-1`), and calibrated `SKU-152MM-KRASNOPOL` `max_range_m` from `260,000 m` to `20,000 m` (`OBS-2`, `R-MUTATION-PROOF`: removing `role.is_white_cell()` check failed with `200 != 403` then passed).
8. **`GW-T06` (`e3122d4`, `BC`):** Refactored `packages/ui-client` via `React.lazy` code-splitting (`CoalitionLabView.tsx` + `TacticalCopView.tsx`) with WCAG 2.1 AA keyboard navigation, semantic `<table>` captions/headers, clickable `SourceDrawerModal.tsx` provenance drawer, and dual JS bundle ratchets (`ui_initial_js_bytes = 232,701 / 250,000 B`, `ui_total_js_bytes = 285,695 / 400,000 B`, `R-MUTATION-PROOF`: setting ceiling to `100,000 B` exited `1` then `0`).
9. **`GW-T07` (`30ed471`, `BC`):** Added `/api/v1/runs/:run_id/replication-package` and `/api/v1/runs/replicate` reproducing exact ECS `SHA-256` on a clean peer host with zero Tier L raw row bytes (`canary 77889911` absent, `422 LICENSE_TIER_LEAK_BLOCKED` on smuggled `LOCAL_IMPORT`), verified `2021` historical backcast (`RAND RR-A2031-1`), and authored `docs/ACADEMIC_METHODOLOGY.md` and `docs/INSTRUCTOR_AND_STUDENT_GUIDE.md` (`R-MUTATION-PROOF`: `master_seed ^ 1` exited `1` then `0`).
10. **`GW-T08` (Final Gate & Lock):** Authored `tools/check-license-leaks.mjs` (`LicenseLeakMutationExit=1 -> 0`) and `services/cloud-gateway/tests/phase9_rand_face_validity.rs` verifying qualitative directional agreement with RAND `RR-1253-A`, `RR-2402`, `MG-888-SRF`, and `RR-3144` (`D-019`).

### 2. Persona 6: Academic Methods and Data-Licensing Reviewer (`D-022`)
- **Target Suites & Gates:**
  - `node tools/check-license-leaks.mjs` (`pnpm check:licenses`)
  - `cargo test -p polemos-schemas --test coalition_schema_audit`
  - `cargo test -p data-ingest --test osint_ingest_audit`
  - `cargo test -p sim-analytics --test phase9_cinc_deterrence_rdm`
  - `cargo test -p cloud-gateway --test phase9_replication_and_backcast`
  - `cargo test -p cloud-gateway --test phase9_rand_face_validity`
- **Invariants Verified:**
  1. **Strict Redistribution & Non-Commercial Gate (`GWS-2` / `SL-15` / `D-016` / `D-023`):** Zero files tracked under `data/local/`; all Tier B bundled files match `data/bundled/manifest.json` SHA-256 digests under `PUBLIC_DOMAIN` or `CC_BY` with `commercial_build_allowed = false`; WDI `MS.MIL.*` excluded; portable replication packages omit all Tier L raw data rows while preserving SHA-256 audit receipts.
  2. **Complete Provenance & No Silent Averaging (`GWS-5` / `GWS-8`):** Every country attribute, equipment inventory entry, and weapon profile carries `SourcedValue` (`low <= value <= high`, `source_id`, `locator`, `retrieved_on`), and competing estimates resolve deterministically without silent averaging.
  3. **Strategic Nuclear Deterrence in Conventional War (`D-019` / `RAND RR-3144`):** `NoWmdInvariant` remains 100% enforced (`0` WMD weapons or `ICBM`/`SLBM`/`SSBN` playable), while nuclear-backed states crossing `existential_threat_threshold` refuse unconditional conventional capitulation and enter `ExistentialDeterrenceStandoff` with quantified `escalation_shadow_index`.
  4. **Exploratory Rigor, Face-Validity & Zero Student PII (`Guardrail 5` / `D-021` / `GWS-9`):** Outputs present Monte Carlo distributions, sensitivity tornados, and Lempert `RDM` minimax regret tables (`MR-1626`); directional behavior matches RAND Baltic (`RR-1253-A` / `RR-2402`) and Taiwan Strait (`MG-888-SRF`) benchmarks; classroom sessions store zero student PII.
- **Verdict:** `PASS`


---

# Project Polemos -- Phase 10 & Phase 11 Global Guided Wargame Studio & Core/Periphery Theater Ledger (`D-026`..`D-030`)

## Phase 10 & Phase 11 Summary (`GW-T09`..`GW-T17`)
- **Status:** `PASS`
- **Decision References:** `D-026` (`60b09c1`), `D-027`, `D-028`, `D-029`, `D-030` (`memory/DECISION_LOG.md`)

### 1. Stage 2 Native Desktop, Ring 1B Formations & Any-Dyad Geodesic Theaters (`GW-T09`..`GW-T12`, `D-026`)
- **Target Suites:**
  - `cargo test -p sim-core` (`coalition_formations.rs` + `wasm32-unknown-unknown` portability)
  - `cargo test -p cloud-gateway --test phase10_dyad_theaters_and_local_verify` (`2 passed; 0 failed`)
- **Invariants Verified:**
  1. Native Tauri desktop shell (`apps/desktop-tauri`) ships multi-resolution C4ISR RGBA icons, loopback CSP, automatic sibling `cloud-gateway` sidecar launch (`gateway_sidecar.rs`), and Windows Desktop shortcut `Polemos.lnk`.
  2. `POST /api/v1/theaters/generate` (`auto_dyad` / `dyad:*`) deterministically constructs WGS-84 Vincenty border/frontline theaters for any sovereign dyad and reproduces bit-identically via `/api/v1/runs/replicate` (`R-MUTATION-PROOF`: removing `dyad:*` branch in `replication_api.rs` failed then passed).
  3. `POST /api/v1/sources/verify-local` returns SHA-256 `LocalDatasetReceipt` records with zero raw Tier L row leakage (`GWS-2`), and `POST /api/v1/adjudication/inject` enforces White-Cell-only RBAC (`403` for non-White-Cell).

### 2. Phase 11: 20-Class 4-Branch Taxonomy, 171 Sovereign States, 16 OSINT Sources & 24 Global Core/Periphery Theaters (`GW-T13`..`GW-T17`, `D-027`..`D-030`)
- **Target Suites & Gates:**
  - `node tools/check-license-leaks.mjs` (`[LICENSE-GATE PASS]`)
  - `cargo test -p data-ingest` (`12 passed; 0 failed`, including `contiguity_mid_importers.rs`)
  - `cargo test -p cloud-gateway --test phase11_global_theaters_and_periphery` (`1 passed; 0 failed`)
  - `pnpm lint:boundaries`, `pnpm -r typecheck`, `pnpm -r build`, `node tools/check-ratchets.mjs` (`Exit 0`)
- **Invariants Verified:**
  1. **20-Class 4-Branch Force Taxonomy (`D-027`):** Every equipment class maps deterministically to `GroundForces` (5), `AirForce` (6), `NavalForces` (6), or `JointEnablers` (3), enforcing Ring 1A `NoWmdInvariant` and Hamilton largest-remainder conservation.
  2. **171 Sovereign States & 16 Diverse Sources (`D-028`):** `FrozenForceSnapshot` embeds 171 states across 12 world regions (`2025` & `2021` vintages = `342` profiles & `342` inventories) with 10 license-verified Tier B open sources (`manifest.json` `v2.0.0`) and 6 Tier L DuckDB CSV importers (`COW NMC`, `COW Contiguity`, `COW MIDs`, `SIPRI MILEX`, `SIPRI TIV`, `ATOP`) with zero restricted row leaks.
  3. **24 Global Regional Theaters & Core vs Periphery Mechanics (`D-029`):** Dyads automatically default to their primary `CoreSecurityCompetition` theater (`IND` vs `CHN` -> `himalayan_lac`; `FRA` vs `RUS` -> European core), while selecting a distant third-region theater (`FRA` vs `RUS` in `sahel_west_africa`, or `IND` vs `CHN` in `southern_cone_atlantic`) activates `PeripheryExpeditionary`, capping distant heavy continental ground units (`MainBattleTank`, `InfantryFightingVehicleApc`, `SelfPropelledArtillery`, `MultipleLaunchRocketSystem`) by airlift/sealift capacity, steepening Boulding `LSG` (`alpha = 0.085`), tightening breakpoints (`* 0.72`), and scoping `D-019` homeland nuclear deterrence strictly to local states (`R-MUTATION-PROOF`: disabling periphery heavy-ground lift cap in `periphery_lift_caps.rs` failed `phase11_global_theaters_and_periphery` with `Exit 1`, and passed with `Exit 0` when restored).
  4. **Unified 4-Step Guided Wargame Studio & Monotonic Ratchets (`D-030` / `D-H13`):** `WargameStudioView.tsx` compiles with zero ESLint/TS errors, zero files exceeding `Logic <= 300` (`p75 = 277`) or `View <= 250` (`p75 = 225`), `ui_initial_js_bytes = 232,095 / 250,000 B`, `ui_total_js_bytes = 325,271 / 400,000 B`, and `workspace_rust_tests = 72 / 72`.


---

# Project Polemos -- Phase 12 Unified Executive Command Center, Live `T+0` Unfolding & Coherent Auto-Select Ledger (`D-031`)

## Phase 12 Summary (`GW-T18`..`GW-T20`)
- **Status:** `PASS`
- **Decision Reference:** `D-031 / ADR-0031` (`memory/DECISION_LOG.md`, Phase 11 commit `37cbcae`)
- **Target Suites & Gates:**
  - `cargo test -p cloud-gateway --test phase12_command_center_auto_plan` (`1 passed; 0 failed`)
  - `pnpm lint:boundaries`, `pnpm -r typecheck`, `pnpm -r build`, `node tools/check-license-leaks.mjs`, `node tools/check-ratchets.mjs` (`Exit 0`)
- **Invariants Verified:**
  1. **Coherent Multi-Axis Auto-Select Solver (`GW-T18` / `POST /api/v1/coalitions/auto-plan`):** Given any focus state among all 171 sovereign nations (flashpoint or non-flashpoint) and independent `[AUTO / MANUAL]` switches on Belligerents, Theater, 4 Service Branches, and Sweep Parameters, `coherent_auto_plan.rs` + `coherent_force_doctrine.rs` deterministically resolves disjoint Side A / Side B / Neutral coalitions, `CoreSecurityCompetition` vs `PeripheryExpeditionary` posture, terrain-archetype 20-class shares, and `D-029` airlift/sealift-bounded heavy continental ground shares (`pre_cap_heavy_ground_units <= expeditionary_lift_capacity`), plus extended nuclear umbrella eligibility and FNV-1a scenario seed.
  2. **`R-MUTATION-PROOF` (`AutoPlanLiftMutationBrokenExit = 101 -> 0`):** Disabling the `cap_share` periphery heavy-ground lift clamp in `services/cloud-gateway/src/coherent_force_doctrine.rs` caused `cargo test -p cloud-gateway --test phase12_command_center_auto_plan` to fail (`pre_cap_heavy_ground_units = 646 > expeditionary_lift_capacity = 476`, `Exit 1`); restoring `cur.min(cap_share)` passed all `cloud-gateway` suites (`Exit 0`).
  3. **`T+0` Coalition Deployment, Live Tick-by-Tick Unfolding & Bit-Exact Replication (`A2`):** Launching `/api/v1/scenarios/coalition` with `campaign_ticks = 0` deploys validated coalition formations at `Tick 0` on `DeterministicWorldEcs`, unfolds live tick-by-tick via `POST /api/v1/step` + `GET /api/v1/cop`, and reproduces `bit_identical == true` on an isolated peer gateway via `/api/v1/runs/replicate`.
  4. **Unified Single-Screen Command Center Dashboard & Monotonic `D-H13` Ratchets (`GW-T19`..`GW-T20`):** `CommandCenterView.tsx`, `CommandSetupRail.tsx`, `CommandBranchesAndParamsBox.tsx`, `CommandLaunchAndMapDeck.tsx`, `CommandOutcomesDeck.tsx`, `CommandDrilldownModals.tsx`, `useCommandCenterController.ts`, and `commandCenterUtils.ts` satisfy `View <= 250` lines (`0` violations), `Logic <= 300` lines (`0` new violations), `ui_initial_js_bytes = 231,827 / 250,000 B`, `ui_total_js_bytes = 340,785 / 400,000 B`, and `workspace_test_pass_floor` tightened monotonically `72 -> 73`.


---

# Project Polemos -- Phase 13 Multi-Domain 12-Basemap Cartography Suite, Global Natural Earth Vector Atlas & Strategic GIS Overlays Ledger (`D-032`)

## Phase 13 Summary (`GW-T21`..`GW-T23`)
- **Status:** `PASS`
- **Decision Reference:** `D-032 / ADR-0032` (`memory/DECISION_LOG.md`, Phase 12 commit `77db50e`)
- **Target Suites & Gates:**
  - `cargo test -p desktop-tauri --test desktop_shell_and_sidecar` (`3 passed; 0 failed`)
  - `pnpm lint:boundaries`, `pnpm -r typecheck`, `pnpm -r build`, `node tools/check-license-leaks.mjs`, `node tools/check-ratchets.mjs` (`Exit 0`)
- **Invariants Verified:**
  1. **12 Live-Verified Multi-Domain Basemaps & 3 Stacked Raster Overlays (`A1` / `A2`):** Verified HTTP `200 OK` image responses across all 16 tile endpoints (`CARTO Dark @2x`, `CARTO Dark No-Labels @2x`, `Esri World Imagery`, `EOX Copernicus Sentinel-2 Cloudless`, `OpenTopoMap SRTM`, `Esri World Topo`, `USGS National Topo`, `Esri World Ocean Bathymetry`, `CARTO Voyager @2x`, `CARTO Positron @2x`, `OpenStreetMap Standard`, plus `Esri World Boundaries & Places`, `CARTO Dark Labels @2x`, `Esri World Hillshade`, and `OpenSeaMap Nautical Seamarks`), with automatic native-zoom clamping and crisp overzoom scaling across `z = 2..16`.
  2. **Air-Gapped Global Natural Earth 1:110m CC0 Sovereign Vector Atlas (`GW-T21`):** Upgraded `packages/ui-client/public/wargame-geo.json` (`SRC-NE-110M`, `PUBLIC_DOMAIN_CC0`) from 19 4-theater polygons to `287` antimeridian-sanitized sovereign polygons (`max_lon_step = 9.03 deg`) covering `176` ISO3 territories across all inhabited continents plus tactical archipelagos, adding `0 B` to the JavaScript bundle.
  3. **Tauri Desktop CSP `img-src` Allowlist & `R-MUTATION-PROOF` (`CartographyCspMutationBrokenExit = 101 -> 0`):** Allowlisted the 8 verified HTTPS tile host patterns in `apps/desktop-tauri/tauri.conf.json` while keeping `connect-src` loopback-only. Injecting a cleartext `http://insecure-tiles.example.org` token into `img-src` failed `multi_domain_cartography_img_src_csp_allowlist_and_atlas_hold` with `Exit 101`; restoring passed all 3 `desktop_shell_and_sidecar` tests (`Exit 0`).
  4. **Wargaming GIS Overlay Pack & Monotonic `D-H13` Ratchets (`GW-T22`..`GW-T23`):** Delivered Coalition Sovereignty Polygon & Capital Allegiance (`[SIDE A]`, `[SIDE B]`, `[NEUTRAL]`), Great-Circle Geodesic Boulding `LSG` Supply/Power-Projection Arcs, 14 Strategic Chokepoints, Lat/Lon Graticule Grid, Dual `km`/`nm` Scale Bar, 2-Click Geodesic Range & Bearing Ruler, and Clickable World Mini-Map Inset with zero external npm dependencies (`View <= 250` lines across all files, `ui_initial_js_bytes = 232,051 / 250,000 B`, `ui_total_js_bytes = 358,502 / 400,000 B`, `workspace_test_pass_floor` tightened monotonically `73 -> 74`).


---

# Project Polemos -- Phase 14 Parties Picker, Auto-Select Safeguards (`SG-1`..`SG-9`), Watermark-Free Cartography & Accessible Command Center Ledger (`D-033`)

## Phase 14 Summary (`UX-T01`..`UX-T07`)
- **Status:** `PASS`
- **Decision Reference:** `D-033 / ADR-0033` (`memory/DECISION_LOG.md`, `UX-T01` `BP` commit `054cef7` strictly separated from `UX-T02`..`UX-T07` `BC` commit per `R-BP-BC-SEPARATION`)
- **Target Suites & Gates:**
  - `node tools/test-roster-reducer.mjs` (`SG-1`, `SG-2`, `SG-3` 32-step undo, `SG-6` union bloc + 400-step disjointness property fuzz, `SG-7` stale-seq & pending-confirm guard, `SG-9` pinned-ally provenance -> `Exit 0`)
  - `node tools/verify-map-tiles.mjs` (`16 / 16` live raster endpoints verified as genuine 256x256 PNG/JPEG images + `VECTOR` Offline Atlas default -> `Exit 0`)
  - `cargo test -p cloud-gateway --test phase14_roster_safeguards_auto_plan --test phase12_command_center_auto_plan` (`2 passed; 0 failed`)
  - `cargo test -p desktop-tauri --test desktop_shell_and_sidecar` (`3 passed; 0 failed`)
  - `pnpm lint:boundaries`, `pnpm -r typecheck`, `pnpm -r build`, `node tools/check-license-leaks.mjs`, `node tools/check-ratchets.mjs` (`Exit 0`)
- **Invariants & `R-MUTATION-PROOF` Verified:**
  1. **`R-BP-BC-SEPARATION` (`UX-T01` -> `UX-T02`):** Extracted pure `rosterReducer.ts` in `054cef7` (`BP`), then upgraded `rosterReducer.ts` in `UX-T02` (`BC`) where legacy bug-pinning tests exited `1` (`LegacyBpTestsAgainstNewReducerExit = 1`) and `SG-1..SG-9` tests passed (`Exit 0`); bypassing `gateOrApplySuggestion` exited `1` (`Sg1MutationBrokenExit = 1 -> 0`).
  2. **Backend `ROSTER_INCOMPLETE` (`SG-5`), Order-Independent Seed (`SG-8`), and Pin-Preserving Ally Completion (`SG-9`):** `POST /api/v1/coalitions/auto-plan` returns `HTTP 422 ROSTER_INCOMPLETE` instead of silently substituting server-solved sides when `auto_belligerents = false` and a side is empty (`Sg5MutationBrokenExit = 101 -> 0`); `canonical_side_seed_key` hashes `lead + sorted(rest)` so non-lead permutations yield identical `master_seed` values; `complete_allies = true` adds treaty allies and buffer neutrals without moving, demoting, or dropping pinned countries.
  3. **Watermark-Free Cartography & Content-Aware Tile Verifier (`UX-T04`, supersedes CARTO URLs in `D-032`):** Default basemap switched to bundled **Offline Global Atlas (`VECTOR`, Natural Earth CC0)**; all watermarked keyless CARTO URLs replaced with verified free Esri Dark Gray Canvas, Esri Light Gray Canvas, and Esri World Street Map; `*.basemaps.cartocdn.com` removed from `tauri.conf.json`; `tools/verify-map-tiles.mjs --verify-file carto-tile.png` rejected the 2,513-byte CARTO placeholder (`SHA-256 cc3f31364a735d9a8179af36b3db7617cdff8bdb0248654ebcc3df91607abedc`, `TileGateCartoPlaceholderExit = 1 -> 0`).
  4. **Phase-Aware Layout, Map Declutter, Session Standby Isolation, Readable Sans Typography & WCAG 2.1 AA (`UX-T05`, `UX-T06`, `UX-T07`):** `PartiesPickerPanel.tsx` + `CountryCombobox.tsx` + `useDialogFocusTrap` deliver WAI-ARIA 1.2 comboboxes, `aria-pressed` across all toggle buttons, `role="status"` live toast, modal focus trapping (`< 220` dialog buttons, zero stale `"STEP 1 OF 4"` wizard copy), unit clustering below `z < 8`, standby preview isolation (`0` shared-world units before launch), and tightened `D-H13` ratchets (`View <= 250` lines across all 37 files, `Logic <= 300` lines on all new modules, `ui_initial_js_bytes = 232,320 / 250,000 B`, `ui_total_js_bytes = 381,542 / 400,000 B`, `workspace_test_pass_floor` raised `74 -> 75`, `em_dash_tracked_files = 0`).


---

# Project Polemos -- Phase 15 Explicit Conventional Victory Odds, Concrete Force Losses & Center-Stage Campaign Results Board Ledger (`D-034`)

## Phase 15 Summary (`UX-T08`..`UX-T09`)
- **Status:** `PASS`
- **Decision Reference:** `D-034 / ADR-0034` (`memory/DECISION_LOG.md`, Phase 14 commits `054cef7` `BP` + `143dc3f` `BC`)
- **Target Suites & Gates:**
  - `cargo test -p cloud-gateway --test phase15_results_and_losses` (`1 passed; 0 failed`)
  - `cargo test --workspace` (`76` workspace Rust `#[test]` functions passing)
  - `pnpm lint:boundaries`, `pnpm -r typecheck`, `pnpm -r build`, `node tools/check-license-leaks.mjs`, `node tools/check-ratchets.mjs` (`Exit 0`)
- **Invariants & `R-MUTATION-PROOF` Verified:**
  1. **Unmasked Conventional Victory / Advantage Probabilities Alongside `D-019` Escalation Standoff (`UX-T08`, `crates/sim-analytics/src/deterrence_and_rdm.rs`):** `classify_conventional_outcome` populates `conventional_outcome_probabilities` (`SideAConventionalAdvantage`, `OperationalStalemate`, `SideBConventionalAdvantage` summing to `1.0`) and modal effective combat power (`side_a_combat_power_mode`, `side_b_combat_power_mode`) without altering `ChaCha8Rng` stream draws or `D-019` `regime_probabilities`. **`R-MUTATION-PROOF`:** Emptying `conventional_outcome_probabilities` caused `phase15_results_and_losses` to fail (`Exit 1`, `got -0`); restoring `conv_probs` passed (`Exit 0`).
  2. **`WhiteCellAdjudicator` Live Hull Losses & Enriched AAR (`UX-T08`, `services/cloud-gateway/src/wargame_api.rs`, `coalition_aar.rs`):** `own_losses` now aggregates hull attrition across `truth_units` for `WhiteCellAdjudicator` while keeping `FactionSensorFiltered` strictly limited to own-faction units (`SL-13` `BlueCommand` `truth_units == null` verified over TCP socket), and `build_coalition_aar_markdown` includes unmasked conventional victory probabilities and `P10 / P50 / P90` loss quantiles.
  3. **Top-of-Rail Victory/Losses Cards & Center-Stage `CampaignResultsBoard` (`UX-T09`, `packages/ui-client/src/`):** Promoted `Victory odds & outcome` and `Force losses & live attrition` to the top of `CommandOutcomesDeck.tsx`, added the segmented `[Operational map | Results & losses]` view switcher in `CommandLaunchAndMapDeck.tsx` (auto-opening `CampaignResultsBoard.tsx` on `Fast-forward` and rendering 4 KPI cards, 3-way victory bar, `P10..P90` unit & `%` losses + live hulls, 4-branch `Ground / Air / Naval / Air Defense` loss breakdown, per-country commitment/LSG/loss table, and sensitivity/regret panels), within `View <= 250` lines across all 39 files, `Logic <= 300` lines on all modified modules, `ui_initial_js_bytes <= 250,000 B`, `ui_total_js_bytes <= 400,000 B`, `workspace_test_pass_floor = 76`, and `em_dash_tracked_files = 0`.


---

# Project Polemos -- Phase 17 Staff-Estimate Results, H-Hour Time Base, Observed Branch Attrition & Reader's Guide Ledger (`D-036`, `D-037`)

## Phase 17 Summary (`UX-T10`..`UX-T13`)
- **Status:** `PASS` on the working tree, **not committed**. The tree also carries another session's uncommitted `D-035` work, which these gates exercised but which this phase did not modify. `D-036` depends on `D-035` (`D-037` item 2).
- **Decision Reference:** `D-036 / ADR-0036`, `D-037 / ADR-0037` (`memory/DECISION_LOG.md`).
- **Target Suites & Gates (2026-11-19, all via `.polemos-ops/run-logged.mjs UX-T13`):**
  - `node tools/test-staff-brief.mjs` (`16` checks passed)
  - `pnpm lint:boundaries`, `pnpm -r typecheck`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo check -p polemos-schemas -p sim-geodesy -p sim-invariants -p sim-core --target wasm32-unknown-unknown` (`Exit 0`)
  - `cargo test --workspace` (`Exit 0`, `80` passed)
  - `pnpm -r build`, `node tools/check-ratchets.mjs` (`[RATCHET PASS]`: `View files_over_N = 0`, `ui_initial_js_bytes = 232,634 / 250,000`, `ui_total_js_bytes` under `400,000`, `workspace_rust_tests = 80 / floor 76`, `em_dash_tracked_files = 0`)
  - `node tools/test-roster-reducer.mjs`, `node tools/check-license-leaks.mjs` (`Exit 0`)
- **Invariants & `R-MUTATION-PROOF` Verified:**
  1. **H-hour clock and step alignment (`UX-T10`):** `fmtHPlus(3600) == "H+1:00"`. Planted fault `seconds / 600` failed the harness (`actual: 'H+0:06', expected: 'H+1:00'`, `Exit 1`) and passed after restore. Live play and fast-forward on the Baltic default both ended at `H+1:00` with Side A `14,780` and Side B `6,968` platforms (scripted headless Edge run).
  2. **No false certainty (`UX-T10`):** `wilson95(140, 140)` lower bound near `97.3%`; `describeOdds(1, 140)` reads `140 of 140 runs (95% confidence 97% to 100%)`; no `100.0%` string anywhere in the brief.
  3. **Escalation censors the conventional result in the BLUF (`UX-T11`):** with 134 of 140 standoff runs the BLUF states the standoff is the likely end state and the tone is amber. Two planted faults (majority-escalation sentence disabled; escalation tone disabled) each failed with `Exit 1`. The first demo run did not catch the sentence fault, which exposed a loose assertion that was then tightened.
  4. **Fog of war (`SL-13`) in the new panels:** a side the gateway marks `SENSOR_FOW_REDACTED` is shown as hidden, never as a ratio against a redacted total (harness check). Under Blue Cell the page showed no Side B doctrine and 8 "hidden by fog of war" notes (scripted run). The client displays only what the gateway returns for the role.
  5. **Dialog focus during live play (`D-037`):** before `stillFocused: false, activeNow: "Close"`; after `stillFocused: true, activeNow: "INPUT"`. Regression protection is `UNVERIFIED (no tooling)`: the repo has no DOM test harness.
  6. **Accessibility (`P-8`) on the results board:** 4 tables, 4 with captions, 0 header cells without `scope`, 0 buttons without `type` or accessible name; no horizontal overflow at 1,000 px; print stylesheet verified by media emulation (rails hidden, text black). An automated accessibility threshold tool is not in the `P-10` registry, so the WCAG 2.1 AA claim rests on these manual checks: `UNVERIFIED (no tooling)`.
  7. **Citations:** 13 RAND identifiers compared with the publisher's catalogue pages on 2026-11-19 (`docs/ACADEMIC_METHODOLOGY.md` Section 8).

## Observations for the owner (`R-SCOPE-LOCK`: reported, not changed)
| ID | Finding | Location |
|---|---|---|
| `OBS-17-1` | The statistical estimate and the playthrough disagree on the Baltic default (Side A advantage in 140 of 140 runs against a playthrough assessment of defense in depth hold at `H+1:00`). The client now labels both; the engine does not reconcile them. | `crates/sim-analytics/src/deterrence_and_rdm.rs:146-181`, `services/cloud-gateway/src/live_outcome.rs:214-232` |
| `OBS-17-2` | The campaign model behind the outcome odds compares two scalars with a square-law share (`0.72 * p_enemy^2 / (p_a^2 + p_b^2)`, clamped `0.02..0.96`). It has no time, terrain or logistics and resolves no loss by branch or country. | `crates/sim-analytics/src/deterrence_and_rdm.rs:150-154` |
| `OBS-17-3` | `confirmed_enemy_kills`, and the opposing side's `lost_hulls` under fog of war, are sums over a 48-entry rolling log, so they undercount cumulative kills. The client now labels them as recent. | `services/cloud-gateway/src/wargame_engine.rs:182-184`, `services/cloud-gateway/src/wargame_api.rs:133-137`, `services/cloud-gateway/src/live_outcome.rs:237-249` |
| `OBS-17-4` | Engine strings and the exported after-action report carry citations that do not match the publisher's catalogue (`RR-3144` title, `MR-1750` attributed to Dewar). The `MG-888` salvo calibration claim is `UNVERIFIED`. | `crates/sim-analytics/src/deterrence_and_rdm.rs:1,278,294`, `services/cloud-gateway/src/classroom_injects_api.rs:81`, `services/cloud-gateway/src/weapons_catalog.rs:83` |
| `OBS-17-5` | The engagement window tops out at 30 steps (`H+2:30`) in the client while the gateway accepts up to 2,000. Campaign-length play in days is not offered and its run time is unmeasured. | `packages/ui-client/src/CommandBranchesAndParamsBox.tsx` (window slider), `services/cloud-gateway/src/coalition_engine.rs:148` |
| `OBS-17-6` | After a White Cell launch, switching the same browser to Blue or Red Cell keeps the run record on screen, including the other side's committed platforms. Whether the gateway filters the coalition run record by role was not checked: `UNVERIFIED`. | `packages/ui-client/src/useCommandCenterController.ts` (`run` state), `services/cloud-gateway/src/coalition_api.rs` |
| `OBS-17-7` | Eight view files are unreachable from `App.tsx` yet still typechecked and counted in the ratchet: `CoalitionLabView`, `WargameStudioView`, `TacticalCopView`, `CommandHud`, `OrbatPanel`, `StepBattleAndResultsView`, `StepTheaterPanel`, `CoalitionBuilderPanel`. The architecture diagram still draws `UiClientShell` owning `WargameStudioView`. | `packages/ui-client/src/`, `docs/ARCHITECTURE.md` (Section 3 relations) |
| `OBS-17-8` | The instructor guide's Sections 1 and 3 describe header workspaces and button names removed in `D-031`, and cite `TL-301` for model-game-model. An addendum (Section 5) maps the labels; the older text was left as written. | `docs/INSTRUCTOR_AND_STUDENT_GUIDE.md` |
| `OBS-17-9` | The theater posture rationale shown in the right rail is a gateway string with internal codes ("Boulding alpha=0.045", "D-019"). | `services/cloud-gateway/src/security_competition.rs:237` |
| `OBS-17-10` | `mean_readiness_pct` is a fraction between 0 and 1 despite its name; fog-of-war redaction is signalled by the sentinel string `SENSOR_FOW_REDACTED`, not a typed flag. | `services/cloud-gateway/src/live_outcome.rs:154,179` |
| `OBS-17-11` | No DOM or browser test harness exists in the repo. The checks in items 1, 4, 5 and 6 above were scripted against headless Edge from outside the repo. | `AGENTS.md` `P-10` (tool not registered) |
