# Project Polemos -- Progress & Resumption Log

## Checkpoint: 2026-11-10T09:24:45-05:00 (Pre-Reboot Save)

### 1. Completed & Verified Before Reboot
- **Toolchains Provisioned:**
  - Rust `1.99.1` (`stable-x86_64-pc-windows-msvc`) + `wasm32-unknown-unknown` target + `clippy` + `rustfmt` installed under `%USERPROFILE%\.cargo\bin`.
  - `pnpm` `12.18.0` installed under `%APPDATA%\npm`.
  - `flatc` `24.3.25` downloaded to `c:/AI Projects/WarGames/.tools/bin/flatc.exe`.
- **Task `P1-T01` (DONE - Commit `ce4aa7c`):**
  - Initialized `git init -b main`, `.gitignore`, `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `memory/DECISION_LOG.md` (`D-001`..`D-004` / `ADR-0001`..`ADR-0004`), `.polemos-ops/state.json`, `.polemos-ops/run-logged.mjs`, and `tools/mission-control.mjs`.
  - Verified `Test-InstructionDisplacement.ps1` exits `0` (`OK - no displacement findings.`).
  - Verified `http://127.0.0.1:4400/api/snapshot` returns HTTP `200`.
- **Tasks `P1-T02` through `P1-T05` (All Source Files & Schemas Authored and Committed):**
  - Generated and committed Rust (`packages/schemas/src/generated/`) and TypeScript (`packages/schemas/ts/generated/`) FlatBuffers bindings from `common.fbs`, `state_delta.fbs`, and `cbml_orders.fbs`.
  - Authored Draft 2020-12 JSON schemas (`cbml_order.schema.json`, `msdl_scenario.schema.json`).
  - Authored triple-engine SQL DDL migrations (`postgres/0001_init.sql`, `sqlite/0001_init.sql`, `duckdb/0001_telemetry_olap.sql`) and `docker-compose.dev.yml`.
  - Authored all 10 Rust workspace crates (`polemos-schemas`, `sim-geodesy`, `sim-invariants`, `sim-core`, `sim-compute-gpu`, `sim-ai-c2`, `sim-analytics`, `data-ingest`, `desktop-tauri`, `cloud-gateway`) and 3 TypeScript packages (`@polemos/schemas`, `@polemos/symbology-msdl`, `@polemos/ui-client`).
  - Generated Tauri icons (`node tools/generate-icons.mjs`) and built `packages/ui-client/dist/index.html`.
- **Verification Gates Already Passed (`VERIFIED`):**
  - `pnpm lint:boundaries` -> `PASS` (exit 0)
  - `pnpm -r typecheck` -> `PASS` (exit 0)
  - `cargo test -p sim-core --test architecture_dag` -> `PASS` (1 passed)
  - `cargo check -p polemos-schemas -p sim-geodesy -p sim-invariants -p sim-core --target wasm32-unknown-unknown` -> `PASS` (exit 0)
  - `cargo test -p polemos-schemas --test cbml_fuzz_validation` -> `PASS` (2 passed, 1,000 adversarial `proptest` cases rejected with zero panics)
  - `cargo test -p sim-core` -> `PASS` (1,000-tuple `ChaCha8Rng` determinism verified)
  - `cargo test -p cloud-gateway` -> `PASS` (`BlueCommand` byte-level `EntityTruthRecord` / Red coordinate stripping verified)

---

### 2. Exact Resumption Point (`P1-T06` -> `P1-T07`)
After restarting the computer, resume immediately at **Task `P1-T06`** by running the following commands from `c:/AI Projects/WarGames`:

1. Restart Mission Control daemon:
   ```powershell
   node tools/mission-control.mjs
   ```
2. Complete the remaining `P1-T06` Persona verification suites (bundled `rusqlite` and `duckdb` C++ compilation was interrupted for reboot):
   ```powershell
   node .polemos-ops/run-logged.mjs P1-T06 cargo test -p data-ingest --test mors_schema_constraints
   node .polemos-ops/run-logged.mjs P1-T06 cargo test -p data-ingest --test geo_sql_and_msdl_audit
   node .polemos-ops/run-logged.mjs P1-T06 cargo test -p desktop-tauri
   node .polemos-ops/run-logged.mjs P1-T06 cargo clippy --workspace --all-targets -- -D warnings
   ```
3. Execute **`P1-T07` Final Clean-Tree Lock**:
   ```powershell
   node .polemos-ops/run-logged.mjs P1-T07 pnpm lint:boundaries
   node .polemos-ops/run-logged.mjs P1-T07 pnpm -r typecheck
   node .polemos-ops/run-logged.mjs P1-T07 cargo test --workspace
   ```
4. Mark `P1-T06` and `P1-T07` `DONE` and all 5 Personas `PASS` in `.polemos-ops/state.json`, commit atomically, and verify `git status --porcelain` is empty.

---

## Checkpoint: 2026-11-10T14:35:00-05:00 (Second Pre-Reboot Save)

### 1. Post-Reboot Verification Completed & Saved
- **Full Workspace Test Suite (`cargo test --workspace` -> `PASS`, exit 0):**
  - `crates/data-ingest/tests/mors_schema_constraints.rs` (Persona 1 & Persona 5): `2 passed; 0 failed` (`libduckdb-sys` and `rusqlite` compiled and cached in `target/debug`).
  - `crates/data-ingest/tests/geo_sql_and_msdl_audit.rs` (Persona 3): `3 passed; 0 failed`.
  - `apps/desktop-tauri/src/asset_protocol.rs` (Persona 2 & Persona 5): `1 passed; 0 failed` (`serves_http_206_partial_content_and_blocks_path_traversal`).
  - `packages/schemas/tests/cbml_fuzz_validation.rs` (Persona 4): `2 passed; 0 failed` (1,000 `proptest` adversarial cases).
  - `services/cloud-gateway/src/lib.rs` (Persona 5): `1 passed; 0 failed` (`BlueCommand` byte-level Fog-of-War strip).
  - `crates/sim-core` (`architecture_dag` + 1,000-tuple `ChaCha8Rng`) & `crates/sim-geodesy`: `4 passed; 0 failed`.
- **Idiomatic Clippy Refactors Applied (Zero Lint Weakening):**
  - `crates/sim-invariants/src/lib.rs`: Replaced `iter().any(|&id| id == 0)` with `contains(&0)`.
  - `crates/sim-core/src/lib.rs`: Introduced `UnitInitSpec` struct so `UnitEcsComponent::new` takes 1 struct parameter instead of 9 positional arguments.

### 2. Exact Resumption Point After System Restart (`STOP (S-4 / S-6)` -> `P1-T06` / `P1-T07`)
1. **Pending Owner Decision (`D-005`):**
   - Approve Option A (`D-005` overriding `R-NO-WEAKENING-CHECKS` solely for the upstream `tauri::generate_context!()` proc-macro expansion at `apps/desktop-tauri/src/main.rs:12`, where `tauri-utils-2.10.2/src/config.rs:4968` expands an internal `::std::collections::HashMap`).
2. **Remaining Execution Steps Once `D-005` Is Approved (~1 Minute Warm Build):**
   - Log `D-005` in `memory/DECISION_LOG.md` and `AGENTS.md` (with `R-BACKUP-FIRST`).
   - Isolate `tauri::generate_context!()` inside a 3-line helper carrying `#[allow(clippy::disallowed_types)]` in `apps/desktop-tauri/src/main.rs`.
   - Restart `node tools/mission-control.mjs` on `127.0.0.1:4400`.
   - Run `node .polemos-ops/run-logged.mjs P1-T06 cargo clippy --workspace --all-targets -- -D warnings`.
   - Run `P1-T07` clean-tree lock (`pnpm lint:boundaries`, `pnpm -r typecheck`, `cargo test --workspace`, `cargo check -p polemos-schemas -p sim-geodesy -p sim-invariants -p sim-core --target wasm32-unknown-unknown`) and commit final `DONE` state on `main`.

---

## Checkpoint: 2026-11-10T23:16:00-05:00 (Phase 1 Complete & Enterprise CI/CD Cycle Locked)

### 1. Governance & Separation-of-Concerns Commits
- **Commit 1 (`8b7866c`, `BP`):** Added `#[rustfmt::skip]` to generated FlatBuffers `include!` modules in `packages/schemas/src/lib.rs` and ran `cargo fmt --all` (`cargo fmt --all -- --check` exits `0`).
- **Commit 2 (`BC`, `P1-T06` + `P1-T07` Lock):**
  - Logged `D-005`, `D-006`, and `D-007` in `memory/DECISION_LOG.md` after SHA-256 backups outside the repo (`R-BACKUP-FIRST`).
  - Isolated upstream `tauri::generate_context!()` inside `load_tauri_context()` in `apps/desktop-tauri/src/main.rs` (`cargo clippy --workspace --all-targets -- -D warnings` exits `0`).
  - Configured `allowBuilds: { esbuild: true }` in `pnpm-workspace.yaml` (`pnpm install --frozen-lockfile --offline` exits `0`), updated `deny.toml` (`MIT-0`, `CDLA-Permissive-2.0`, `private = { ignore = true }`) and `Cargo.toml` (`rust-version = "1.90"`).
  - Hardened `WsSessionQuery::parse_role` in `services/cloud-gateway/src/lib.rs` to fail closed (`400 Bad Request`, verified via `R-MUTATION-PROOF` failure-then-pass) and authored `.github/workflows/ci.yml`.
  - Marked `P1-T06`, `P1-T07`, `ring_3`, `PERSONA-1..5`, and Milestone `Phase 1` as `DONE`/`PASS` in `.polemos-ops/state.json`.


---

## Checkpoint: 2026-11-11T17:45:00-05:00 (Phase 2 Complete & 19-Gate Enterprise CI/CD Locked)

### 1. Governance & Backups (`G-LOG-DECISIONS`, `R-BACKUP-FIRST`)
- Backed up `AGENTS.md`, `memory/DECISION_LOG.md`, `memory/PROGRESS_LOG.md`, `docs/ARCHITECTURE.md`, `docs/VALIDATION_LEDGER.md`, and `.polemos-ops/state.json` outside the repository with verified SHA-256 hashes before Phase 2 edits.
- Logged `D-008 / ADR-0008` in `memory/DECISION_LOG.md` covering Phase 2 (`P2-T01`..`P2-T05`) with zero new external dependencies (`SE-6`).

### 2. Phase 2 Deliverables Completed (`P2-T01`..`P2-T05`)
- **`P2-T01` (`crates/sim-geodesy`):** Implemented 5-step Newton-Bowring `Wgs84Coord::from_ecef` and `Wgs84GeodesicSolver` (iterative Vincenty 1975 direct/inverse ellipsoid solver with exact meridian-antipodal and spherical-authalic near-antipodal fallback; `5 passed` including Flinders Peak -> Buninyong benchmark and 500 `proptest` reciprocity cases).
- **`P2-T02` (`crates/sim-invariants`):** Sealed `ValidatedDisaggregation` and `ValidatedReaggregation` capability tokens with largest-remainder hull and munition partitioning (`2 passed`, `R-MUTATION-PROOF` verified).
- **`P2-T03` (`crates/sim-core`):** Authored `kinematics.rs` (`SimulationScaleTier`, `advance_geodesic_waypoints`), `combat.rs` (`resolve_tactical_salvo`, `solve_lanchester_rk4` with exact conservation-boundary projection), `scale.rs` (`disaggregate_positions_around_centroid`, chord-sag-free `hull_weighted_wgs84_centroid`), and wired multi-scale orchestration into `DeterministicWorldEcs`.
- **`P2-T04` (`services/cloud-gateway`, `crates/data-ingest`):** Wired `scale_tier`, `suppression_pct`, `parent_formation_id`, and inactive-container filtering into `serialize_world_state_frame_for_role` while preserving strict byte-level Perceptual Fog-of-War (`R-MUTATION-PROOF` verified), and verified end-to-end Vincenty `geodesic_range_m` persistence into `DuckDbTelemetryStore`.
- **`P2-T05` (`crates/sim-core/tests/phase2_multiscale_simulation.rs`):** Authored 4 multi-persona Phase 2 integration tests (`R-MUTATION-PROOF` verified), updated architecture/validation ledgers, and locked all 19 Enterprise CI/CD gates on local `main`.


---

## Checkpoint: 2026-11-12T00:15:00-05:00 (Stage 2 Enterprise CI/CD, DevSecOps & Release Promotion Locked)

### 1. Governance & SHA-256 Backups (`G-LOG-DECISIONS`, `R-BACKUP-FIRST`)
- Backed up all 14 governance, manifest, compose, and workflow files plus planning artifacts outside the repository with verified SHA-256 parity prior to Stage 2 edits.
- Appended `D-009`, `D-010`, and `D-011` (`ADR-0009`..`ADR-0011`) to `memory/DECISION_LOG.md` following owner approval of `cicd_stage2_audit_and_plan.md`.

### 2. Stage 2 Deliverables & Mutation Proofs Completed
- **Supply-Chain CVE & Secret Hardening (`D-009`, `D-010`):** Upgraded `rusqlite` `0.32 -> 0.42` (`libsqlite3-sys 0.40.0`) in `Cargo.toml`/`Cargo.lock` and added `handlebars >= 4.7.10` + `minimatch >= 11.0.1` overrides in `pnpm-workspace.yaml`/`pnpm-lock.yaml` (`OsvScannerExit=0`). Renamed `secret_red_*` -> `hidden_red_*` in `services/cloud-gateway/src/lib.rs` and configured `.gitleaks.toml` + `.gitleaksignore` (`GitleaksDetectExit=0`).
- **Dynamic Ratchets & `SE-3` Diagrams (`D-011`, `D-H13`):** Authored `.quality/thresholds.json` and `tools/check-ratchets.mjs` (`RatchetLineMutationBrokenExit=1 -> RatchetPassExit=0`) and added `Test-Path`-verified `classDiagram` and `sequenceDiagram` models to `docs/ARCHITECTURE.md`.
- **Non-Root Containerization, Compose & Release Promotion (`D-011`, `R-VERSIONED`):** Added `services/cloud-gateway/src/config.rs` (`ConfigMutationBrokenExit=101 -> 0`), `services/cloud-gateway/Dockerfile` (`polemos-cloud-gateway:stage2`, `30.48 MB`, `UID 10001`, live `PLWS` smoke `PASS`), parameterized `docker-compose.dev.yml` (`ComposeMissingPasswordExit=1 -> ComposeValidExit=0` on `:55432`) + `.env.example`, exposed `desktop-tauri/custom-protocol` + `[profile.release]`, authored `tools/package-release.mjs` (`PackageReleaseMissingBinsExit=1 -> PackageReleasePassExit=0`), and verified `.github/workflows/ci.yml` + `.github/workflows/cd-release.yml` via `rhysd/actionlint:1.7.7` (`ActionlintExit=0`).



---

## Checkpoint: 2026-11-12T03:50:00-05:00 (5-Workstream Swarm Integration, Ratchet Tightening & Live Compose Deployment Locked)

### 1. Governance, SHA-256 Backups & Linear Swarm Integration (`D-012`, `R-BACKUP-FIRST`)
- Backed up `AGENTS.md`, `memory/DECISION_LOG.md`, `memory/PROGRESS_LOG.md`, `docs/ARCHITECTURE.md`, `docs/VALIDATION_LEDGER.md`, `.polemos-ops/state.json`, `.quality/thresholds.json`, `docker-compose.dev.yml`, and `.env.example` outside the repository with verified SHA-256 parity prior to integration edits.
- Cherry-picked all 5 `verifier`-approved disjoint workstreams linearly onto `main` (`cc974f8` `viewshed-los`, `973a124` `ai-analytics`, `6652409` `c4isr-ui`, `47470de` `gateway-deploy`, `e9dd17d` `adversarial-qa`) with zero merge commits and zero file overlaps.
- Appended `D-012 / ADR-0012` to `memory/DECISION_LOG.md`, updated `docs/ARCHITECTURE.md` (`16` `Test-Path`-verified `SE-3` components in `classDiagram` and `sequenceDiagram`), and updated `.polemos-ops/state.json`.

### 2. Monotonic `D-H13` Ratchet Tightening, Release Promotion & Live `127.0.0.1:18088` Deployment
- Tightened `.quality/thresholds.json` (`Logic.max_lines.N`: `435 -> 300` at `current_p75 = 278`, `services/cloud-gateway/src/lib.rs` `B_f`: `457 -> 455`, untouched `packages/schemas/src/lib.rs` `B_f = 435`, `View` `last_p75 = 183`, `workspace_test_pass_floor`: `26 -> 44`) and synchronized `AGENTS.md` `P-5`/`P-12` (`node tools/check-ratchets.mjs` -> `0` violations).
- Verified full CI/CD and DevSecOps sweep: `pnpm lint:boundaries`, `pnpm -r typecheck`, `pnpm -r build` (`248,810 B` UI JS bundle), `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `wasm32-unknown-unknown` Ring 0/1 check, `cargo test --workspace` + `cargo test --workspace --release --locked` (`44 passed; 0 failed`), LTO `--release --locked --features desktop-tauri/custom-protocol` build + `node tools/package-release.mjs` (`11` artifacts), `actionlint` (`Exit 0`), `osv-scanner` (`Exit 0`), and `gitleaks` (`Exit 0`).
- Deployed live local Docker Compose stack (`polemos-postgres-timescale` healthy on `127.0.0.1:15432` avoiding Windows `winnat` `55391..55490` port exclusion, and `polemos-cloud-gateway` healthy on `127.0.0.1:18088` as `uid=10001`) and verified `/healthz` (`200`), fail-closed `/api/v1/status` (`400`), `SL-13` `BlueCommand` vs `WhiteCellAdjudicator` status filtering (`200`), invalid `POST /api/v1/orders` (`422`, SHA-256 unchanged), and binary `PLWS` WebSocket stream (`120 B`).


---

## Checkpoint: 2026-11-12T04:10:00-05:00 (Seeded Suwalki/Baltic Live Theater & Interactive C4ISR COP Ready -- `D-013`)

### 1. Governance & SHA-256 Backups (`R-BACKUP-FIRST`)
- Backed up `AGENTS.md`, `memory/DECISION_LOG.md`, `memory/PROGRESS_LOG.md`, `docs/ARCHITECTURE.md`, `docs/VALIDATION_LEDGER.md`, `.polemos-ops/state.json`, and `.quality/thresholds.json` outside the repository with verified SHA-256 parity prior to `D-013` edits.
- Appended `D-013 / ADR-0013` to `memory/DECISION_LOG.md`.

### 2. Backend Theater Seed & Interactive WGS-84 COP (`D-013`)
- Authored `services/cloud-gateway/src/theater_seed.rs` seeding `GatewayAppState::default()` with 6 multi-domain units (`101`, `102`, `401` Blue; `7001`, `201` Red; `301` GreenNeutral), calibrated weapon profiles (`SKU-120MM-APFSDS`, `SKU-152MM-KRASNOPOL`, `SKU-AIM120D`), and 4 noisy sensor tracks distinct from opposing ground-truth coordinates (`TheaterSeedMutationBrokenExit=101 -> 0`).
- Added zero-dependency interactive WGS-84 Baltic/Suwalki Tactical COP SVG (`packages/ui-client/src/TheaterMap.tsx`), aligned `DEFAULT_GATEWAY_URL` to `http://127.0.0.1:18088`, wired live `/api/v1/status` SHA-256 + `truth_entity_count` inspection and post-adjudication auto-refresh, and tightened `.quality/thresholds.json` (`services/cloud-gateway/src/lib.rs` `B_f: 455 -> 450`, `View last_p75: 183 -> 157`, `workspace_test_pass_floor: 44 -> 46`, `ui_bundle_js_bytes = 249,992 / 250,000 B`).


---

## Checkpoint: 2026-11-12T10:42:00-05:00 (Joint Multi-Domain Conventional Wargaming System & Ring 1A `NoWmdInvariant` Locked -- `D-014`)

### 1. Governance & SHA-256 Backups (`R-BACKUP-FIRST`)
- Backed up `AGENTS.md`, `memory/DECISION_LOG.md`, `memory/PROGRESS_LOG.md`, `docs/ARCHITECTURE.md`, `docs/VALIDATION_LEDGER.md`, `.polemos-ops/state.json`, `.quality/thresholds.json`, `docker-compose.dev.yml`, and `.env.example` outside the repository with verified SHA-256 parity prior to `D-014` edits.
- Appended `D-014 / ADR-0014` to `memory/DECISION_LOG.md`.

### 2. Ring 1A `NoWmdInvariant`, 4-Theater Joint Engine & Interactive Geographic Map UI (`D-014`)
- Authored `crates/sim-invariants/src/wmd_gate.rs` + `crates/sim-invariants/tests/conservation_and_wmd_audit.rs` rejecting nuclear, thermonuclear, biological, chemical, radiological, and strategic WMD SKUs across all C-BML orders (`ProhibitedWmdWeapon` -> `HTTP 422 WMD_PROHIBITED`, `WmdMutationBrokenExit=101 -> 0`, lowering `crates/sim-invariants/src/lib.rs` `B_f` from `614` to `527`).
- Modularized `services/cloud-gateway/src/` (`weapons_catalog.rs`, `theater_catalog.rs`, `wargame_types.rs`, `wargame_engine.rs`, `wargame_api.rs`, `lib.rs` lowered from `450` to `292` lines -- removing its `B_f` baseline completely!) delivering 4 real-world Air/Navy/Ground theaters (`suwalki_baltic`, `taiwan_strait`, `korean_peninsula`, `eastern_med`), 15 conventional weapons, 14 reserve templates, dynamic Vincenty radar/sonar CEP Fog-of-War (`SL-13`), and `HtnDoctrinePlanner` conventional AI opponent (`9 passed; 0 failed` in `cloud-gateway`, `GatewayWmdMutationBrokenExit=101 -> 0`).
- Replaced schematic debug views in `packages/ui-client` with pan/zoom Web Mercator slippy + air-gapped vector coastline map (`WorldMapViewport.tsx` + `public/wargame-geo.json`), branch-filtered Joint ORBAT (`OrbatPanel.tsx`), and Conventional Fires / No-WMD Command HUD (`CommandHud.tsx`) plus NATO MIL-STD-2525E branch icons (`packages/symbology-msdl/src/index.ts`), meeting `ui_bundle_js_bytes = 249,852 / 250,000 B` and `workspace_test_pass_floor = 48`.


---

## Checkpoint: 2026-11-12T23:55:00-05:00 (Phase 9 Global Coalition Wargaming on Open-Source Force Data Complete -- `D-015`..`D-025`)

### 1. Governance, OSINT Audit & SHA-256 Backups (`G-LOG-DECISIONS`, `R-BACKUP-FIRST`, `R-BP-BC-SEPARATION`)
- Executed `GW-T00` OSINT licensing & RAND verification spike on unmerged branch `spike/osint-sources` (`c8fdd6e`), backed up all governance/config files outside the repository with verified SHA-256 parity prior to edits, hash-pinned `docs/PHASE_9_EXECUTION_PROMPT.md` (`SHA-256: 39C9340E6988644C7F8A0C93EEB7A1625ABE4FECC1BA527DA741390D3BDE58BE`), and recorded owner-approved decisions `D-015` through `D-025` in `memory/DECISION_LOG.md` (`c794411`).
- Enforced strict `R-BP-BC-SEPARATION` between `GW-T05a` (`bd89e31`, `BP` catalog extraction with exact ECS `state_sha256_hex` parity) and `GW-T05b` (`5d62a7b`, `BC` `OBS-1`/`OBS-2` weapon citations, Krasnopol `20,000 m` calibration, and coalition/RFLEX endpoints).

### 2. Phase 9 Multi-Ring Deliverables & Final Gate Lock (`GW-T01`..`GW-T08`)
- **Ring 0 & Ring 1A (`GW-T01` `52e4369`, `GW-T02` `57fb79d`):** Added Draft 2020-12 Coalition/Provenance JSON Schemas, triple-engine SQL `0002_provenance_redistribution.sql` (`chk_redistribution_gate`), `SourcedValue` + `D-023` precedence resolver, sealed `ValidatedCoalition` & Hamilton largest-remainder `ValidatedForcePackage` capability tokens, and `SSN`-passes / `SSBN`-rejected `NoWmdInvariant` verification.
- **Ring 2 (`GW-T03` `d726678`, `GW-T04` `6def78b`):** Delivered 45-country `2025` baseline + `2021` historical backcast `FrozenForceSnapshot`, DuckDB local CSV importers (`COW NMC`, `SIPRI MILEX`, `ATOP`), COW CINC 6-share calculator, transparent Open Composite Index, Tellis (`MR-1110`) 3-realm contrast, Boulding (`1962`) WGS-84 `LSG`, `D-019` (`RAND RR-3144`) `ExistentialDeterrenceStandoff` war-termination engine, `ChaCha8Rng` Monte Carlo + Sensitivity Tornado + Lempert (`MR-1626`) `RDM` regret matrix, and DuckDB CSV/Parquet export.
- **Ring 3 & Academic Gate Lock (`GW-T05a` `bd89e31`, `GW-T05b` `5d62a7b`, `GW-T06` `e3122d4`, `GW-T07` `30ed471`, `GW-T08`):** Shipped multi-country coalition/RFLEX/replication REST endpoints (`bit_identical == true`, zero Tier L raw row bytes), `React.lazy` code-split Coalition & Deterrence Lab (`ui_initial_js_bytes = 232,701 / 250,000 B`, `ui_total_js_bytes = 285,695 / 400,000 B`), `docs/ACADEMIC_METHODOLOGY.md`, `docs/INSTRUCTOR_AND_STUDENT_GUIDE.md`, `tools/check-license-leaks.mjs`, `phase9_rand_face_validity.rs`, Persona 6 sign-off (`D-022`), and monotonic ratchet tightening (`Logic last_p75 = 278`, `workspace_test_pass_floor = 64`).


---

## Checkpoint: 2026-11-13T20:00:00-05:00 (Stage 2 Desktop Icon, Ring 1B Coalition Formations, Dynamic Any-Dyad Theater & Tier A Student Workflow -- `D-026`)

### 1. Governance & SHA-256 Backups (`R-BACKUP-FIRST`)
- Backed up `AGENTS.md`, `memory/DECISION_LOG.md`, `memory/PROGRESS_LOG.md`, `docs/ARCHITECTURE.md`, `docs/VALIDATION_LEDGER.md`, `.polemos-ops/state.json`, `.quality/thresholds.json`, and `apps/desktop-tauri/tauri.conf.json` outside the repository with verified SHA-256 parity prior to edits, and appended `D-026 / ADR-0026` to `memory/DECISION_LOG.md`.

### 2. Stage 2 Deliverables (`GW-T09`..`GW-T12`)
- **Desktop Icon, Loopback CSP & Gateway Sidecar (`GW-T09`):** Generated multi-resolution C4ISR RGBA icons (`32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.png`, 4-frame `icon.ico`) via `tools/generate-polemos-icons.mjs`, updated `apps/desktop-tauri/tauri.conf.json` loopback CSP, added `apps/desktop-tauri/src/gateway_sidecar.rs` (`GatewaySidecarGuard`), and authored `tools/install-desktop-shortcut.ps1` (`C:\Users\SenanSumrein\Desktop\Polemos.lnk`).
- **Ring 1B `sim-core` Coalition Formation Instantiator (`GW-T10`):** Added `crates/sim-core/src/coalition_formations.rs` (`SUBSYSTEM_COALITION_UNCERTAINTY = 6`, `sample_sourced_value_chacha8`, `instantiate_validated_force_package` taking sealed `&ValidatedForcePackage`) and refactored `services/cloud-gateway/src/coalition_spawn.rs` to delegate directly to Ring 1B (`wasm32-unknown-unknown` clean).
- **Dynamic Any-Dyad Geodesic Theater, Tier L Receipt Verifier & Classroom Injects (`GW-T11`):** Shipped `services/cloud-gateway/src/dyad_theater_gen.rs` (`auto_dyad` / `dyad:*` WGS-84 Vincenty frontline theater generator with Boulding `LSG` and peer replication parity), `POST /api/v1/sources/verify-local` (`data/local` receipt verifier with zero raw Tier L leakage), and White-Cell `POST /api/v1/adjudication/inject` (`UC-4` seminar injects).
- **Guided Tier A Student Builder, CSV Template & Alliance Hints (`GW-T12`):** Added `TierAAndInjectsModal.tsx`, UCDP flashpoint quick-load chips, ATOP alliance badges, `auto_dyad` theater selector, and continental zoom `3..7` support in `packages/ui-client`, passing all `D-H13` code-health & NFR ratchets (`ui_initial_js_bytes = 232,701 / 250,000 B`, `ui_total_js_bytes = 298,226 / 400,000 B`, `workspace_rust_tests = 71`).


---

## Checkpoint: 2026-11-14T02:35:00-05:00 (Phase 11 Guided 4-Step Wargame Studio, 171 Sovereign States, 16 OSINT Sources & 24 Global Core/Periphery Theaters Locked -- `D-027`..`D-030`)

### 1. Governance & SHA-256 Backups (`G-LOG-DECISIONS`, `R-BACKUP-FIRST`)
- Committed Stage 2 (`D-026`) locally (`60b09c1` on `main`), backed up all governance/config and bundled data files outside the repository with verified SHA-256 parity prior to Phase 11 edits, and appended owner-approved decisions `D-027` through `D-030` (`ADR-0027`..`ADR-0030`) to `memory/DECISION_LOG.md`.

### 2. Phase 11 Multi-Ring Deliverables (`GW-T13`..`GW-T17`)
- **20-Class 4-Branch Force Taxonomy (`GW-T13` / `D-027`):** Expanded `AggregateEquipmentClass` to 20 conventional classes grouped across `ServiceBranchKind` (`GroundForces` [5], `AirForce` [6], `NavalForces` [6], `JointEnablers` [3], adding `MotorizedLightInfantry`, `ArmedUcavDroneWing`, `AmphibiousSealiftShip`, and `ConventionalTheaterMissileEw`), and added sealed `ValidatedForcePackage::with_expeditionary_unit_caps` in `sim-invariants` + SIDC/formation instantiation in `sim-core`.
- **171 Sovereign States & 16 Diverse OSINT Sources (`GW-T14` / `D-028`):** Generated `2025` baseline and `2021` historical backcast profiles and 20-class inventories for 171 recognized sovereign states across 12 world regions (`342` profiles, `342` inventories, `24` global flashpoints), backed by 10 Tier B open sources (`manifest.json` `v2.0.0`) and 6 Tier L DuckDB local CSV importers (`contiguity_mid_importers.rs`: `SRC-COW-CONTIGUITY-V32`, `SRC-COW-MID-V5`, `SRC-SIPRI-ARMS-TIV` alongside `COW NMC`, `SIPRI MILEX`, and `ATOP`), verified by `check-license-leaks.mjs` (`0` Tier L leaks).
- **24 Global Regional Theaters & Core Security-Competition vs Periphery Mechanics (`GW-T15` / `D-029`):** Authored `global_theaters_data.rs` (24 world theaters across all continents) and `security_competition.rs` + `periphery_lift_caps.rs` (`POST /api/v1/theaters/resolve-posture`). Any selected dyad/coalition auto-defaults to its primary `CoreSecurityCompetition` theater, while selecting another region activates `PeripheryExpeditionary` posture (capping distant heavy continental ground units by `TankerTransportAircraft` + `AmphibiousSealiftShip` lift capacity, steepening Boulding `LSG` `alpha = 0.085`, tightening expeditionary breakpoints `* 0.72`, and scoping `D-019` homeland existential deterrence to local states; `R-MUTATION-PROOF` verified).
- **Unified 4-Step Guided Wargame Studio UI (`GW-T16`..`GW-T17` / `D-030`):** Delivered `WargameStudioView.tsx`, `StepActorsPanel.tsx`, `StepTheaterPanel.tsx`, `StepForcesPanel.tsx`, `StepBattleAndResultsView.tsx`, `forceBranchCatalog.ts`, and `AcademicDrawerModal.tsx` with per-branch & per-unit sliders, 4 doctrine presets, world Core/Periphery map pin selector, embedded Live Tactical Map COP + Campaign/Deterrence/RDM sweep, and monotonic `D-H13` ratchet tightening (`Logic last_p75 = 277`, `ui_initial_js_bytes = 232,095 / 250,000 B`, `ui_total_js_bytes = 325,271 / 400,000 B`, `workspace_test_pass_floor = 72`).


---

## Checkpoint: 2026-11-14T12:20:00-05:00 (Phase 12 Unified Executive Command Center Dashboard, Live `T+0` Unfolding & Coherent Auto-Select Locked -- `D-031`)

### 1. Governance & SHA-256 Backups (`G-LOG-DECISIONS`, `R-BACKUP-FIRST`)
- Backed up `AGENTS.md`, `memory/DECISION_LOG.md`, `memory/PROGRESS_LOG.md`, `docs/ARCHITECTURE.md`, `docs/VALIDATION_LEDGER.md`, `.polemos-ops/state.json`, and `.quality/thresholds.json` outside the repository with verified SHA-256 parity prior to Phase 12 edits, and appended owner-approved `D-031 / ADR-0031` (`A1`, `A2`, `A3`) to `memory/DECISION_LOG.md`.

### 2. Phase 12 Deliverables (`GW-T18`..`GW-T20`)
- **Coherent Multi-Axis Auto-Plan Solver & `T+0` Unfolding Backend (`GW-T18`):** Added `services/cloud-gateway/src/coherent_auto_plan.rs` and `coherent_force_doctrine.rs` (`POST /api/v1/coalitions/auto-plan`), updated `coalition_engine.rs` and `replication_api.rs` so `campaign_ticks = 0` deploys validated multi-nation formations at `T+0` with bit-identical replication parity, and verified `phase12_command_center_auto_plan.rs` + `R-MUTATION-PROOF` (`AutoPlanLiftMutationBrokenExit = 101 -> 0`).
- **Unified Single-Screen Command Center Management Dashboard (`GW-T19`):** Authored `CommandCenterView.tsx`, `useCommandCenterController.ts`, `CommandSetupRail.tsx`, `CommandBranchesAndParamsBox.tsx`, `CommandLaunchAndMapDeck.tsx`, `CommandOutcomesDeck.tsx`, `CommandDrilldownModals.tsx`, and `commandCenterUtils.ts` with Master Coherent Auto-Configure + independent `[AUTO / MANUAL]` toggles on Belligerents, Theater, all 4 Military Branches (`GroundForces`, `AirForce`, `NavalForces`, `JointEnablers`), and Deterrence/Sweep parameters, plus prominent `LAUNCH & UNFOLD SIMULATION`, `FAST-FORWARD`, `PAUSE / PLAY`, `STEP +1 (+30s)`, `1x/2x/4x`, live geographic `WorldMapViewport` COP, real-time Salvo/BDA ticker, and tick-by-tick attrition telemetry.
- **Monotonic `D-H13` Ratchet Lock (`GW-T20`):** Passed all `P-9` QA gates + `check-license-leaks.mjs` + `check-ratchets.mjs` (`ui_initial_js_bytes = 231,827 / 250,000 B`, `ui_total_js_bytes = 340,785 / 400,000 B`, `workspace_test_pass_floor` tightened `72 -> 73`, `em_dash_tracked_files = 0`).


---

## Checkpoint: 2026-11-14T13:00:00-05:00 (Phase 13 Multi-Domain 12-Basemap Cartography Suite, Global Natural Earth Vector Atlas & Strategic GIS Overlays Locked -- `D-032`)

### 1. Governance & SHA-256 Backups (`G-LOG-DECISIONS`, `R-BACKUP-FIRST`)
- Backed up `AGENTS.md`, `memory/DECISION_LOG.md`, `memory/PROGRESS_LOG.md`, `docs/ARCHITECTURE.md`, `docs/VALIDATION_LEDGER.md`, `.polemos-ops/state.json`, `.quality/thresholds.json`, `apps/desktop-tauri/tauri.conf.json`, and `packages/ui-client/public/wargame-geo.json` outside the repository with verified SHA-256 parity prior to Phase 13 edits, and appended owner-approved `D-032 / ADR-0032` (`A1`, `A2`, `A3`) to `memory/DECISION_LOG.md`.

### 2. Phase 13 Deliverables (`GW-T21`..`GW-T23`)
- **Global Natural Earth 1:110m CC0 Sovereign Vector Atlas & Tauri CSP Allowlist (`GW-T21`):** Upgraded `packages/ui-client/public/wargame-geo.json` (`SRC-NE-110M`) from 19 4-theater polygons to `287` antimeridian-sanitized sovereign polygons covering `176` ISO3 territories (`160,496 B` static asset, `0 B` JS bundle overhead), verified live HTTP `200 OK` responses across all 16 tile endpoints, allowlisted the 8 verified HTTPS tile host patterns in `apps/desktop-tauri/tauri.conf.json`, and verified `multi_domain_cartography_img_src_csp_allowlist_and_atlas_hold` + `R-MUTATION-PROOF` (`CartographyCspMutationBrokenExit = 101 -> 0`).
- **12-Basemap Multi-Domain Cartography Engine & Wargaming GIS Overlay Pack (`GW-T22`):** Authored `mapCatalog.ts`, `MapStrategicOverlays.tsx`, and `MapHudControls.tsx`, and upgraded `WorldMapViewport.tsx` (`z = 2..16`, `@2x` Retina + native-zoom clamping/overzoom) with 12 basemaps (`DARK`, `DARK_CLEAN`, `ESRI_SAT`, `EOX_S2`, `OPENTOPO`, `ESRI_TOPO`, `USGS_TOPO`, `ESRI_OCEAN`, `CARTO_VOYAGER`, `CARTO_LIGHT`, `OSM`, `VECTOR`), 3 stacked raster overlays (`Hybrid Borders & Labels`, `3D Terrain Hillshade`, `OpenSeaMap Nautical Sea Lanes`), and 5 vector GIS tools (`Coalition States & Capitals`, `Great-Circle Boulding LSG Supply Arcs`, `14 Strategic Chokepoints`, `Lat/Lon Graticule + km/nm Scale Bar + 2-Click Geodesic Ruler`, and `Clickable World Mini-Map Inset`).
- **Monotonic `D-H13` Ratchet Lock (`GW-T23`):** Passed all `P-9` QA gates + `check-license-leaks.mjs` + `check-ratchets.mjs` (`View <= 250` lines across all 34 files, `ui_initial_js_bytes <= 250,000 B`, `ui_total_js_bytes <= 400,000 B`, `workspace_test_pass_floor` tightened monotonically `73 -> 74`, `em_dash_tracked_files = 0`).


---

## Checkpoint: 2026-11-14T14:20:00-05:00 (Phase 14 Parties Picker, Auto-Select Safeguards `SG-1`..`SG-9`, Watermark-Free Cartography & Accessible Command Center Locked -- `D-033`)

### 1. Governance, SHA-256 Backups & `R-BP-BC-SEPARATION` (`G-LOG-DECISIONS`, `R-BACKUP-FIRST`)
- Verified SHA-256 backups of `AGENTS.md`, `GEMINI.md`, `memory/DECISION_LOG.md`, `memory/PROGRESS_LOG.md`, `docs/ARCHITECTURE.md`, `docs/VALIDATION_LEDGER.md`, `.polemos-ops/state.json`, `.quality/thresholds.json`, and `apps/desktop-tauri/tauri.conf.json` outside the repository prior to edits.
- Committed `UX-T01` (`BP` pure `rosterReducer.ts` extraction) atomically as `054cef7` before authoring `D-033 / ADR-0033` and `UX-T02`..`UX-T07` (`BC`).

### 2. Phase 14 Deliverables (`UX-T01`..`UX-T07`)
- **`Who is fighting?` Parties Picker & `SG-1`..`SG-9` Safeguards (`UX-T02`, `UX-T03`):** Built `rosterReducer.ts`, `CountryCombobox.tsx`, `PartiesPickerPanel.tsx`, and `services/cloud-gateway/src/coherent_party_completion.rs` enforcing inline replace confirmation (`SG-1`), visible pause + restore suggestion (`SG-2`), 35-step undo + `Ctrl+Z` (`SG-3`), coherent auto-select around manual parties (`SG-4`), `HTTP 422 ROSTER_INCOMPLETE` without silent party substitution (`SG-5`), union alliance adds + 400-step disjointness property fuzzing (`SG-6`), monotonic `requestSeq` stale-response rejection (`SG-7`), order-independent `lead + sorted(rest)` scenario seeds (`SG-8`), and pin-preserving `+ Complete with allies` (`SG-9`).
- **Watermark-Free Cartography & Content-Aware Tile Gate (`UX-T04`, `UX-T06`):** Set bundled **Offline Global Atlas (`VECTOR`, Natural Earth CC0)** as default basemap, replaced all keyless watermarked CARTO endpoints with verified free Esri Dark/Light Gray Canvas & World Street Map, removed `*.basemaps.cartocdn.com` from `tauri.conf.json`, added `tools/verify-map-tiles.mjs`, clustered units below `z < 8`, and isolated session standby (`0` leftover shared-world units prior to launch).
- **Phase-Aware Layout, Readable Typography & WCAG 2.1 AA (`UX-T05`, `UX-T07`):** Progressive-disclosure setup cards, post-launch Tactical C2 bar, live scenario title & role visibility badge in header, sans-serif UI typography (`14px` base, monospace reserved for codes/metrics), plain-language labels with citation tooltips, `aria-pressed` on all toggles, `role="status"` toast, and `useDialogFocusTrap` across all modals (`workspace_test_pass_floor` tightened monotonically `74 -> 75`).


---

## Checkpoint: 2026-11-14T15:20:00-05:00 (Phase 15 Explicit Conventional Victory Odds, Concrete Force Losses & Center-Stage Campaign Results Board Locked -- `D-034`)

### 1. Governance & SHA-256 Backups (`G-LOG-DECISIONS`, `R-BACKUP-FIRST`)
- Backed up `AGENTS.md`, `memory/DECISION_LOG.md`, `memory/PROGRESS_LOG.md`, `docs/ARCHITECTURE.md`, `docs/VALIDATION_LEDGER.md`, `.polemos-ops/state.json`, and `.quality/thresholds.json` outside the repository with verified SHA-256 parity prior to edits, and appended owner-approved `D-034 / ADR-0034` to `memory/DECISION_LOG.md`.

### 2. Phase 15 Deliverables (`UX-T08`..`UX-T09`)
- **Unmasked Conventional Victory Probabilities & `WhiteCellAdjudicator` Hull Losses (`UX-T08`):** Added `classify_conventional_outcome`, `conventional_outcome_probabilities` (summing to `1.0` across `SideAConventionalAdvantage`, `OperationalStalemate`, and `SideBConventionalAdvantage`), `side_a_combat_power_mode`, and `side_b_combat_power_mode` in `crates/sim-analytics/src/deterrence_and_rdm.rs` while keeping `D-019` `regime_probabilities` intact (`R-MUTATION-PROOF`: `phase15_results_and_losses` failed with `Exit 1` when emptied, passed with `Exit 0` when restored); fixed `own_losses` in `services/cloud-gateway/src/wargame_api.rs` to aggregate `truth_units` for `WhiteCellAdjudicator` while preserving `SL-13` redaction for `BlueCommand` / `RedCommand`; and enriched `coalition_aar.rs`.
- **Top-of-Rail Victory/Losses Cards & Center-Stage `CampaignResultsBoard` (`UX-T09`):** Authored `campaignResultsModel.ts` and `CampaignResultsBoard.tsx`, promoted `Victory odds & outcome` and `Force losses & live attrition` to the top of `CommandOutcomesDeck.tsx`, and added the `[Operational map | Results & losses]` view switcher in `CommandLaunchAndMapDeck.tsx` (auto-opening `Results & losses` on `Fast-forward` and displaying 4 KPI cards, 3-way victory split bar, `P10..P90` platform & `%` losses + live hulls, 4-branch `Ground / Air / Naval / Air Defense` loss breakdown, per-country commitment/LSG/loss table, and sensitivity/regret panels), passing all `P-9` gates and tightening `workspace_test_pass_floor` monotonically `75 -> 76`.


---

## Checkpoint: 2026-11-19T13:30:00-05:00 (Phase 17 Staff-Estimate Results, H-Hour Time Base, Observed Branch Attrition & Reader's Guide -- `D-036`, `D-037`; implemented and gated, NOT committed)

### 1. Governance & SHA-256 Backups (`G-LOG-DECISIONS`, `R-BACKUP-FIRST`)
- Backed up `AGENTS.md`, `memory/DECISION_LOG.md`, `memory/PROGRESS_LOG.md`, `docs/ARCHITECTURE.md`, `docs/VALIDATION_LEDGER.md`, `docs/INSTRUCTOR_AND_STUDENT_GUIDE.md`, `.polemos-ops/state.json`, and `.quality/thresholds.json` to `~/.claude/backups/WarGames-*.2026-11-19T10-04-32.bak` with verified SHA-256 parity before any edit, then appended `D-036` and `D-037` to `memory/DECISION_LOG.md`.
- `AGENTS.md` and `.quality/thresholds.json` were not changed. The `P-10` and `P-12` lines for this phase are proposed to the owner, not applied.

### 2. Phase 17 Deliverables (`UX-T10`..`UX-T13`, `packages/ui-client` only)
- **Truthful time base and result semantics (`UX-T10`):** `H+hh:mm` clock from the gateway's `sim_elapsed_seconds`; live step aligned to the `300 s` engine step (live play and fast-forward now end in the same state: `H+1:00`, Side A `658` and Side B `1,051` platforms lost on the Baltic default); equipment counts called platforms; outcome odds as run counts with 95% Wilson ranges; statistical estimate and playthrough labelled as different things; pro-rata branch table replaced by the engine's observed per-branch losses; country table labelled as a proportional split.
- **Commander's summary and operational picture (`UX-T11`):** `staffBriefModel.ts`, `StaffBriefPanel.tsx`, `ForceStatePanel.tsx`; BLUF, most likely and most dangerous outcome, correlation of forces, expected and observed losses, drivers, most robust Side A course of action, confidence and limits, reference line; print stylesheet and copy as text; doctrine, phase, forward line, readiness, munitions and per-formation task surfaced from `D-035` fields.
- **Reader's guide, plain language and research export (`UX-T12`):** static `public/reader-guide.json` (7 sections, 65 entries, 0 B of script) with `ReaderGuideDialog.tsx`; plain or military wording in the header, run settings, map bar, detail tables, data-sources drawer and injects dialog; three export buttons wired to nothing removed from the drawer; `resultsCsv.ts` results export with run metadata, run counts and ranges.
- **Citation check:** 13 RAND identifiers checked against the publisher's catalogue on 2026-11-19; `RR-3144`, `RR-A2031-1` and `MR-1750` carry titles or authors that are not theirs. Client-owned text no longer attributes the threshold rule to `RR-3144`; `docs/ACADEMIC_METHODOLOGY.md` gained an erratum (Section 8); engine strings were left unchanged for the owner's decision.
- **Dialog focus fix (`D-037`):** `useDialogFocusTrap` no longer re-arms on each live refresh.

### 3. Gates (`UX-T13`)
- `P-9` 1 to 7 exit `0` on the working tree, which includes the uncommitted `D-035` work: `pnpm lint:boundaries`, `pnpm -r typecheck`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo check ... --target wasm32-unknown-unknown`, `cargo test --workspace` (`80` passed), `node tools/check-ratchets.mjs` (`View files_over_N = 0`, `ui_initial_js_bytes = 232,634 / 250,000`, `ui_total_js_bytes <= 400,000`, `em_dash_tracked_files = 0`).
- `node tools/test-staff-brief.mjs`: `16` Given/When/Then checks pass; `R-MUTATION-PROOF` with three planted faults (clock divisor, majority-escalation sentence, escalation tone), each failing with exit `1` and passing after restore. The first run of the demo exposed a loose BLUF assertion, which was tightened.
- No workspace test floor change: no Rust test was added.

### 4. Open items for the owner
- Commit order: `D-036` depends on `D-035` (see `D-037` item 2). Nothing was committed because the tree also holds another session's uncommitted `D-035` work.
- Engine-side findings are listed as `OBSERVATION` rows in `docs/VALIDATION_LEDGER.md` (Phase 17).

## Checkpoint: 2026-11-19T15:55:00-05:00 (Phase 16 and Phase 17 committed to local `main` in dependency order -- `D-038`)

### 1. Governance & SHA-256 Backups (`G-LOG-DECISIONS`, `R-BACKUP-FIRST`)
- Backups before this append (`~/.claude/backups/`, stamp `2026-11-19T15-54-11`): `memory/DECISION_LOG.md` (`SHA-256: E58DCA9183D02326E9C9C5B94310ECCB450401FECCC6D1ECBAD936D692950F82`), `memory/PROGRESS_LOG.md` (`SHA-256: CB7C4398A2955F25459C926E5C71052CFEF0776E9C15097F5A3D29C089BE2B35`), `.polemos-ops/state.json` (`SHA-256: 1D219D95C1F0E6C859745AC41E74A85BA3605B1DF216FC117DEAEEB5B3BC0285`).
- `D-038` records the owner's instruction ("COMMIT") and the two-commit split.

### 2. Commits (local only, no remote operation)
- Commit 1, Phase 16 (`D-035`): 29 Rust paths under `crates/` and `services/`, plus the `D-035` entry in `memory/DECISION_LOG.md`.
- Commit 2, Phase 17 (`D-036`, `D-037`, `D-038`, `UX-T10`..`UX-T13`): the remaining 33 paths.
- No source file changed after the 2026-11-19 `UX-T13` gate runs (`P-9` 1 to 7 exit `0`, `80` Rust tests). `node tools/check-ratchets.mjs` was re-run after these record appends.
- The commit hashes are in `git log`; a commit cannot record its own hash.

### 3. Open items for the owner
- Phase 16 has no progress checkpoint, validation ledger, `.polemos-ops/state.json` rows or `AGENTS.md` `P-12` line from its own session. None were written here.
- `AGENTS.md` is unchanged. The proposed `P-10` line for `tools/test-staff-brief.mjs` and the `P-12` line for Phase 17 still need the owner's instruction.
- The `D-036` and `D-037` design choices, including the `300 s` live step, remain pending owner review. Engine citation strings (`OBS-17-4`) are unchanged.
- Correction: the previous checkpoint heading (`13:30:00-05:00`) and the `updated_at` value it set in `.polemos-ops/state.json` were estimates. Those files were written at about `10:40 -05:00`.

## Checkpoint: 2026-11-19T17:15:00-05:00 (Phase 16 Capability-Derived Doctrines, Target-Domain & Combined-Arms Combat, Sub-Stepped Live Outcomes -- `D-035`; recorded retroactively under `D-041`)

### 1. What this checkpoint is
- Phase 16 was built on 2026-11-14 by another session and committed as `3f40f22` on 2026-11-19 (`D-038`). That session wrote `D-035` and four tests, and no checkpoint, ledger or task rows. This entry and the ledger were written by a different session from evidence gathered on 2026-11-19.
- Task rows `GW-T24`..`GW-T27` (one per `D-035` item) and a `Phase 16` milestone row are in `.polemos-ops/state.json`, each with a `verify` command.

### 2. Checkpoints (`docs/VALIDATION_LEDGER.md`, Phase 16 Checkpoints)
- `CP-16-1`..`CP-16-4`: the three Phase 16 test targets, which hold four test functions (`CP-16-2` is a filtered run of the `CP-16-3` target), each run alone on 2026-11-19, all `0 failed`, exit `0`. `CP-16-5`: `cargo test --workspace`, `88 passed; 0 failed`.
- A read-only subagent split `D-035` into 64 checkable claims: 21 tested, 11 partly tested, 32 with no test (`UNVERIFIED` as a count).

### 3. Open items for the owner (`OBS-16-1`..`OBS-16-10`)
- `OBS-16-6`: a public setter changes a combat-relevant task label without a `ValidatedOrder` (`P-2` priority 3).
- `OBS-16-8`: a faction cell receives a standoff flag computed from both sides' true loss ratios (`P-2` priority 1, adjacent to `SL-13`).
- `OBS-16-1`..`OBS-16-5`, `OBS-16-7`: places where the code differs from what `D-035` states (campaign cap 240 not 2,000; artillery band; an 8 km displacement branch; no ISR term on tank vulnerability; a second defending threshold; enemy strength estimate not from tracks).
- Nothing in the engine was changed. Each fix is a behaviour change that needs the owner's decision and its own tests.

## Checkpoint: 2026-11-19T17:15:00-05:00 (Phase 18 Citation Integrity in Engine Output, After-Action Report & Bundled Data; Profile Sync -- `D-039`, `D-040`, `D-041`)

### 1. Governance & SHA-256 Backups (`G-LOG-DECISIONS`, `R-BACKUP-FIRST`)
- Twelve files backed up before change to `~/.claude/backups/` (stamp `2026-11-19T16-33-07`), each verified equal to its `HEAD` blob, including `AGENTS.md` (`SHA-256: 8972E75A0975BFB08B3E47F12AC0F0F7D8F1747969269723B98C04ACD0914342`), `memory/DECISION_LOG.md` (`SHA-256: E35455E2366BD1407188AECFCAC523F3A77E3F983DA71642982BB5A251F82E94`), this file (`SHA-256: 64D2A9895EFFCEA6C8FCC5BBBF05183FFF8D81AD7A445ABE5D09BCB051578438`) and `data/bundled/countries_tier_b.json` (`SHA-256: 25512443F91D0E453F0E630E4CEA1DC490D65625C62C9B3E41034E7E44B6000A`).
- `D-039` (citation fix, approved "3. Fix"), `D-040` (owner approval of the `D-036` and `D-037` choices, "2. I approve"), `D-041` (profile sync and Phase 16 checkpoints, "1. Change agents as needed and update the file" and "4. Create milestone and checkpoints verfiable by the agents").

### 2. Phase 18 Deliverables (`UX-T14`..`UX-T15`)
- **Citations (`UX-T14`, `BC`):** engine notices cite Dewar under `CB-399` and Davis under `MR-638-AF/A/OSD`; the nuclear threshold rule is stated as an assumption of this tool in the notice, the after-action report, the inject label, the architecture diagram and the docs; the weapons catalogue says its hit-probability bounds are the tool's own offsets; 342 threshold locators and 52 doctrine notes in the bundled data, and the manifest notice, drop the `RR-3144` attribution through the generator. No numeric value changed.
- **Tests first:** 8 new tests in three files failed on `66ca63a` (exit `101`) and pass after the fix.
- **Profile (`UX-T15`):** `AGENTS.md` gains QA gates 8 and 9, three tool registry lines, Phases 16 to 18 in `P-12` with a pointer to the open observations, the wider task ID ranges and protocol step 4.
- **How the work was split:** four subagents (a read-only Phase 16 evidence map, a test writer, a docs editor restricted to checked facts, and an independent reviewer given only the staged diff). The recording session was the only writer of engine code, data and records, reproduced the failing run itself, and reviewed each subagent's output before use.
- **What the independent review changed:** it passed the code and data, and found that the first wording of the engine note asserted a negative nobody had verified, that the reader's guide overstated how the data labels the thresholds, that `AGENTS.md` did not point to the `OBS-16-*` rows, and that these checkpoints carried a future timestamp. All were corrected before the commit and the gates were re-run.

### 3. Gates
- `P-9` 1 to 9 exit `0` on 2026-11-19, re-run on the final tree after the review: `cargo test --workspace` `88 passed; 0 failed`; `node tools/check-ratchets.mjs` `[RATCHET PASS]`; both gate 8 harnesses pass; `node tools/check-license-leaks.mjs` passes with the new data hash.
- The instruction-displacement test exits `1` with 4 findings, all outside this repository (`OBS-18-5`).

### 4. Open items for the owner
- The owner's fifth answer was "5. Commit and push". The commit is this one. The push waits for the pre-flight and the owner's reply to it (`G-SHIP-GATE`): no git remote is configured, so the owner has to name the account, the repository name and confirm it is private.
- `OBS-18-1` (generator inputs live outside the repository), `OBS-18-2` (assumed values still carry open-source provenance), `OBS-18-3` (test floor not raised: no CI), `OBS-18-4` (citations still unchecked), `OBS-18-6` (snapshot hash changed), `OBS-18-8` (no `.gitattributes`: a fresh Windows checkout can break the data hash checks).

## Checkpoint: 2026-11-19T22:04:00-05:00 (Phase 19 Pre-Push Hygiene, Sealed Order Gate, Strict `SL-13` Standoff Redaction & Phase 16 Alignment -- `D-042`, `GW-T28`..`GW-T30`)

### 1. Governance & SHA-256 Backups (`G-LOG-DECISIONS`, `R-BACKUP-FIRST`)
- Backed up `AGENTS.md` (`103D4A1E59E738AB7BEA50C4C5DE46EA7537309CBA96D6AB719B22EE73FE615A`), `memory/DECISION_LOG.md` (`E3E0438A09199BEDD5969931AE52D917AEB8F14E5FD3117D0751C8689DB5FD6D`), `memory/PROGRESS_LOG.md` (`36289B2A939C4F10554191B8B19F0452B37E2E2EEEFB3F1FA8A419BA83F6DC35`), `docs/VALIDATION_LEDGER.md` (`EB2BE1C5A7719A25476C180179F3D6690702DCDD116C99E6FBB2649B9F021692`), `.polemos-ops/state.json` (`890FC74A0F9B671AB70F53734D563CB2AAC0FB67EAAB72D97F96402621817A08`), and `tools/generate-global-bundled-data.mjs` (`DB514B3D82820A0584DEEA52F07A319042A071E6B936532BFFADFF77D157E2A3`) to `~/.claude/backups/WarGames-*.2026-11-19T21-56-01.bak` prior to edits.
- Recorded owner-approved `D-042 / ADR-0042` in `memory/DECISION_LOG.md`.

### 2. Phase 19 Deliverables (`GW-T28`..`GW-T30`)
- **Pre-push hygiene (`GW-T28`, closes `OBS-18-8` & `OBS-18-1`):** Added `.gitattributes` enforcing `text eol=lf` across all hash-pinned JSON and source files; updated `tools/generate-global-bundled-data.mjs` to load base seeds from `git show 60b09c1:data/bundled/...` (with `--seed-dir` / `POLEMOS_SEED_DIR` override) and verify exact SHA-256 digests, eliminating hardcoded workstation paths (`git grep -in SenanSumrein -- tools` exit `1`; `node tools/generate-global-bundled-data.mjs` zero `data/` diff).
- **Sealed order gate & strict `SL-13` redaction (`GW-T29`, closes `OBS-16-6` & `OBS-16-8`):** Deleted `pub fn set_unit_tactical_task` from `DeterministicWorldEcs`, removed `tactical_task` from `SubstepC2Batch` and `compute_world_sha256`, derived infantry entrenchment and artillery shoot-and-scoot modifiers in `combined_arms.rs` purely from sealed `ValidatedOrder` physics (`ordered_speed_mps`), and moved planner display labels into Ring 3 `TheaterRuntimeState::unit_tactical_tasks`. Updated `live_outcome.rs` so non-White-Cell roles redact enemy `nuclear_backed` and `existential_threshold` and compute standoff state strictly from own-side losses (`R-MUTATION-PROOF`: `MUTATION_BROKEN_EXIT=101 -> 0`).
- **Phase 16 spec alignment (`GW-T30`, closes `OBS-16-1`..`OBS-16-5` & `OBS-16-7`):** Clamped `POST /api/v1/step` at `1..=240` in `wargame_api.rs` while lifting `execute_campaign_steps` to `1..=2,000`; aligned artillery standoff bands (`15..=40 km` `SP-ARTY`, `35..=85 km` `MLRS`) and renamed `< band_min_m` pull-back to `ARTILLERY_REPOSITION`; added friendly artillery and `UCAV-ISR` support to `armor_combined_arms_screen` incoming `MBT` vulnerability reduction; aligned `init_coalition_runtime_meta` defending threshold to `1.8:1`; and replaced `static_osint_power_for_faction` in `doctrine_bridge.rs` with `compute_observed_contact_power_index(&contacts)` derived strictly from `SL-13` perceptual tracks.

### 3. Open items
- Push to Personal GitHub account `WrdCstlg` (Private) awaits final 5-line `G-SHIP-GATE` pre-flight confirmation and repository name confirmation (`S-8`).
- Remaining non-blocking observations: `OBS-16-9`, `OBS-16-10`, `OBS-17-1`..`OBS-17-3`, `OBS-17-6`..`OBS-17-11`, `OBS-18-2`..`OBS-18-7`.

## Checkpoint: 2026-11-21T12:15:00-05:00 (Phase 20 Research-Grade Operational Campaign Engine, `ModelPrior` Provenance, Sustainment, Strict `SL-13` Run Filtering, Exports & Specialist UI -- `D-043`, `RS-T01`..`RS-T09`)

### 1. Governance & SHA-256 Backups (`G-LOG-DECISIONS`, `R-BACKUP-FIRST`)
- Backed up `AGENTS.md`, `memory/DECISION_LOG.md`, `memory/PROGRESS_LOG.md`, `docs/VALIDATION_LEDGER.md`, `docs/ARCHITECTURE.md`, `docs/ACADEMIC_METHODOLOGY.md`, `docs/INSTRUCTOR_AND_STUDENT_GUIDE.md`, `docs/PERMISSION_REQUEST_TEMPLATES.md`, `.polemos-ops/state.json`, `.github/workflows/ci.yml`, and `tools/generate-global-bundled-data.mjs` to `~/.claude/backups/WarGames-*.2026-11-21T11-33-12.bak` with SHA-256 verification prior to edits.
- Recorded owner-approved `D-043 / ADR-0043` in `memory/DECISION_LOG.md`.

### 2. Phase 20 Deliverables (`RS-T01`..`RS-T09`)
- **`RS-T01` (`3e9777b`, `BP` ONLY, closes `OBS-17-7`):** Removed 8 unreachable legacy UI view components and aligned `docs/ARCHITECTURE.md` to `CommandCenterView`.
- **`RS-T02` (`c922e6e`, `BC`, closes `OBS-18-2`, `OBS-18-4`):** Added `DataSourceTier::ModelPrior` (`MODEL_PRIOR`, rank 0) across Rust, TypeScript, and JSON Schemas; registered `SRC-POLEMOS-MODEL-PRIOR` (`CC0`, `commercial_build_allowed = false`); retagged all 342 country existential thresholds (`manifest_version = 2.1.0`, `SHA_COUNTRIES = 0f7f06ec...`) and all 15 weapon `base_pk_sourced` entries as `MODEL_PRIOR`; removed unchecked `RR-2341-A` doctrine notes and stale `RR-3144-A` permission templates.
- **`RS-T03` (`3bffbe4`, `BC`, closes `OBS-17-1`, `OBS-17-2`):** Built coupled 4-phase RK4 operational campaign Monte Carlo (`crates/sim-analytics/src/{campaign_types.rs, campaign_trajectory.rs, operational_campaign_mc.rs}`) across `H+2h`..`D+30` emitting branch/country `P10/P50/P90` loss quantiles, campaign timelines, culmination summaries, and `static_baseline_probabilities`.
- **`RS-T04` (`881b83f`, `BC`, closes `OBS-16-9`, `OBS-16-10`, `OBS-17-3`):** Implemented `crates/sim-core/src/sustainment.rs` activating `effective_range_m` range-`Pk` roll-off, `salvo_per_hull` salvo counts, air sortie turnaround fatigue, bounded multi-hour sustainment pulses, and monotonic `TheaterRuntimeState::confirmed_kills_by_pair` independent of the 48-entry `bda_log` ring buffer.
- **`RS-T05` (`83d3d80`, `BC`, closes `OBS-17-6`, `OBS-17-9`, `OBS-18-6`):** Added strict `SL-13` run-record redaction on `GET /api/v1/runs/:run_id` and `POST /api/v1/scenarios/coalition`, role-filtered `POST /api/v1/runs/compare`, `snapshot_sha256_matched` verification on `POST /api/v1/runs/replicate`, and plain operational posture text in `security_competition.rs`.
- **`RS-T06` (`ce52108`, `BC`, closes `OBS-17-5`, `OBS-17-6` client):** Added `CampaignEnvelopeAndCoaPanel.tsx` (zero-dep accessible SVG `P10..P90` trajectory + `<details><table>` fallback, MC branch table, `"Pin baseline"` / `"Compare COA"`), wired `30s`/`5m`/`30m`/`Auto` steppers and `H+2h`..`D+30` MC horizons, fixed client role-switch state scrubbing, added `MODEL_PRIOR` warning badges and provenance filter, and stayed under all JS bundle ratchets (`232,655 / 250,000 B` initial; `399,657 / 400,000 B` total; `0` files over `View <= 250`).
- **`RS-T07` (`dcde6f9`, `BC`):** Added `CSV`, `Parquet` (DuckDB confined strictly to Ring 2 `sim-analytics`), `booktabs` `LaTeX`, and `Markdown` research exporters (`research_export.rs`, `export_olap.rs`), role-filtered `GET /api/v1/runs/:run_id/export`, and headless batch CLI `crates/sim-analytics/src/bin/polemos_sweep.rs` writing `matrix_summary.csv` and `SHA256SUMS.txt`.
- **`RS-T08` (`942aeda`, `BC`):** Wired `P-9` Gate 8 (`test-roster-reducer.mjs`, `test-staff-brief.mjs`, new `tools/test-research-workflow.mjs`) and Gate 9 (`check-license-leaks.mjs`) into `.github/workflows/ci.yml`, and updated `docs/ACADEMIC_METHODOLOGY.md` (Section 10) and `docs/INSTRUCTOR_AND_STUDENT_GUIDE.md` (Section 6).

### 3. Open items
- Push of Phase 20 commits (`3e9777b`..`HEAD`) to Personal GitHub repository `https://github.com/WrdCstlg/WarGames.git` (`Private`) awaits explicit owner approval of the 5-line `G-SHIP-GATE` pre-flight (`S-8` / `RSS-8`).
- Remaining open observations: `OBS-17-8` (older Sections 1/3 labels in instructor guide), `OBS-17-10` (`mean_readiness_pct` naming and string sentinel), `OBS-17-11` (in-repo pure UI harnesses run in CI, while browser DOM automation remains absent), `OBS-18-3` (CI synced in `RS-T08`; raising `workspace_test_pass_floor` from `76` awaits first clean remote CI run), `OBS-18-5` (4 displacement findings outside this repository), and `OBS-18-7` (analyst user-input test fixtures).

## Checkpoint: 2026-11-22T19:55:00-05:00 (Phase 20 independent audit -- `STOP (RSS-2 / SL-13)`, `D-044`)

### 1. Governance & SHA-256 Backups (`R-BACKUP-FIRST`)
- Backups of `memory/DECISION_LOG.md`, `memory/PROGRESS_LOG.md` (`SHA-256: 9F654200C4EBEB21FDFC462E5DCEF501DDBD72E39AD94323453989EC3C20F31C`), `docs/VALIDATION_LEDGER.md`, `.polemos-ops/state.json` and `AGENTS.md` taken from `HEAD` at stamp `2026-11-22T19-51-31`, each equal to its blob.

### 2. Result
- All 9 `P-9` gates pass on a clean checkout of `d721f99` (`107 passed; 0 failed`). The audit found what they do not test: five fog-of-war leaks to faction roles (`OBS-20-1`..`OBS-20-5`), an unauthenticated role (`OBS-20-6`), an unsealed unit-creation path (`OBS-20-8`), unrecorded munitions resupply (`OBS-20-9`), a campaign model and docs that claim more than the code does (`OBS-20-10`..`OBS-20-14`), UI credits trimmed to fit the budget (`OBS-20-16`), and a remote CI that has never passed (`OBS-20-17`).
- Phase 20 is not locked; the 9 local commits plus this record are not pushed. `AGENTS.md` still lists Phase 20 as locked; it was not edited.

### 3. Open items for the owner
- Fog-of-war policy: authentication for roles, whether the country catalogue counts as ground truth, and what factions may receive in replication packages, exports and the ledger.
- CI: move `cargo-deny` to the Linux job, and decide whether to exempt the informational `chrono` notice (`RUSTSEC-2026-0543`) with a review date, as `D-009` did for a similar notice.
- Whether to correct `AGENTS.md` `P-12` now.

## Checkpoint: 2026-11-22T21:25:00-05:00 (Phase 21 Full Remediation of Phase 20 Audit Findings -- `D-045`, `RM-T01`..`RM-T06`)

### 1. Governance & SHA-256 Backups (`G-LOG-DECISIONS`, `R-BACKUP-FIRST`)
- Verified SHA-256 backups of `AGENTS.md` (`032A96AC...`), `memory/DECISION_LOG.md` (`2CAAF265...`), `memory/PROGRESS_LOG.md` (`439742D1...`), `docs/VALIDATION_LEDGER.md` (`0554780F...`), `docs/ARCHITECTURE.md` (`17F11789...`), `docs/ACADEMIC_METHODOLOGY.md` (`35C81038...`), `docs/INSTRUCTOR_AND_STUDENT_GUIDE.md` (`1B3B588C...`), `.polemos-ops/state.json` (`E06DEF62...`), `.github/workflows/ci.yml` (`3CDDF6CF...`), `.osv-scanner.toml` (`314C1E3B...`), `deny.toml` (`CB97E3B4...`), `packages/ui-client/public/reader-guide.json` (`35BC44EA...`), and `tools/generate-global-bundled-data.mjs` (`63B4E547...`) at `C:\Users\SenanSumrein\.claude\backups\WarGames-*.2026-11-22T20-40-00.bak` prior to edits.
- Appended owner-approved `D-045 / ADR-0045` to `memory/DECISION_LOG.md` quoting verbatim `A1`..`A4` owner decisions.

### 2. Phase 21 Deliverables (`RM-T01`..`RM-T06`)
- **`RM-T01` (`9ae9424`, `BC`, closes `OBS-20-1`..`OBS-20-5`, `OBS-20-7`, `OBS-20-13`, `OBS-16-10`, `OBS-17-6`; governs `OBS-20-6`):** Restricted `/replication-package` to `WhiteCellAdjudicator` (`403 WHITE_CELL_ONLY`); added `services/cloud-gateway/src/fow_guard.rs` enforcing opaque sensor track IDs (`9_000_000..98_999_999`), coarse hostile SIDCs, independent orientation draws, noisy velocities, role-scoped `/ledger`, sanitized order errors, redacted BDA/salvos, track-only adaptive `dt_s`, complete opponent scrubbing across `/runs`, `/compare`, and `/export` (CSV/LaTeX/Markdown/Parquet), full LaTeX special-character escaping, and real SHA-256 digests + dynamic prior counts + Tier L rejection in `polemos_sweep`.
- **`RM-T02` (`106ebe1`, `BC`, closes `OBS-20-8`, `OBS-20-9`):** Added Ring 1A `crates/sim-invariants/src/spawn_gate.rs` (`ValidatedUnitSpawn`), `DeterministicWorldEcs::spawn_validated_unit` with duplicate-ID collision rejection, reserve IDs starting at `10_000` (past `7001`), `ResupplyOrder.quantity_kg <= 1_000_000.0`, and continuous `dt`-invariant fractional munition sustainment (`30 s` / `300 s` / `1800 s`) recorded in `total_munitions_resupplied` and `total_munitions_spawned`.
- **`RM-T03` (`91f474a`, `BC`, closes `OBS-20-10`, `OBS-20-11`, `OBS-17-1`, `OBS-17-2`):** Stepped `campaign_trajectory.rs` at fixed `20 min` (`dt_hr = 1/3 h`) with mixed square-linear attrition so `H+2h < H+12h < D+3 < D+7 < D+14 < D+30` holds strictly without flat clamps; scaled PGM burn by opponent force share; reconciled platform hull totals across side, branch, and country quantiles; wired operational tornado & RDM tables; and verified `H+2h` live-vs-MC alignment (`phase21_live_vs_mc_alignment.rs`).
- **`RM-T04` (`9e43678`, `BC`, closes `OBS-20-12`, `OBS-20-14`, `OBS-20-15`, `OBS-20-16`, `OBS-20-18` UI/docs):** Set `Low` confidence on all 342 `MODEL_PRIOR` thresholds and 15 weapon `Pk` entries, retagged formula-derived `mobilization_capacity`, `c2_readiness_index`, and `reserve_personnel` to `MODEL_PRIOR` (`manifest_version = 2.1.1`, `SHA_COUNTRIES = 5942034d...`), restored full basemap credits and `"Conventional"` class labels within `399,200 / 400,000 B` total JS, scrubbed `cop`/`pinnedRun`/`run`/`coaDiff`/`repVerify`/`ledger` immediately on role change, hid replication buttons for non-White-Cell roles, and synced `reader-guide.json`, `ACADEMIC_METHODOLOGY.md`, `INSTRUCTOR_AND_STUDENT_GUIDE.md`, and `ARCHITECTURE.md`.
- **`RM-T05` (`664e8cd`, `BC`, closes `OBS-20-17`):** Moved `EmbarkStudios/cargo-deny-action@v2` to `ubuntu-latest` in `.github/workflows/ci.yml` and added time-bounded `RUSTSEC-2026-0543` (`2027-06-01`) in `.osv-scanner.toml` and `deny.toml`.
- **`RM-T06` (closure):** Synced `AGENTS.md`, `.polemos-ops/state.json`, `docs/VALIDATION_LEDGER.md`, and this log; verified all 9 `P-9` QA gates (`114` Rust tests, `0` failed; `[RATCHET PASS]`; `[LICENSE-GATE PASS]`).

### 3. Open items
- Push of commits `3e9777b`..`HEAD` to Private Personal GitHub repository `https://github.com/WrdCstlg/WarGames.git` awaits explicit owner affirmative reply to the fresh 5-line `G-SHIP-GATE` pre-flight (`S-8`).
- Remaining non-blocking observations: `OBS-17-8`, `OBS-17-10`, `OBS-17-11` (browser/DOM tooling), `OBS-18-3` (floor bump after clean remote CI run on `origin`), `OBS-18-5` (outside this repository), and `OBS-18-7` (analyst user-input fixtures). `OBS-20-6` is governed as honest-seminar role selection per `D-045` (`A1`).

## Checkpoint: 2026-11-28T21:40:00-05:00 (Phase 22 Remote CI Supply-Chain Patch, Gateway Readiness Poll & Test-Floor Ratchet -- `D-046`, `CI-T01`)

### 1. Governance & SHA-256 Backups (`G-LOG-DECISIONS`, `R-BACKUP-FIRST`)
- Verified SHA-256 backups of `AGENTS.md` (`00A1EB44...`), `memory/DECISION_LOG.md` (`651EB802...`), `memory/PROGRESS_LOG.md` (`66F91605...`), `docs/VALIDATION_LEDGER.md` (`57C6BBE5...`), `.polemos-ops/state.json` (`FBA55F74...`), `.github/workflows/ci.yml` (`435A2E37...`), and `.quality/thresholds.json` (`C9EAAEED...`) at `C:\Users\SenanSumrein\.claude\backups\WarGames-*.2026-11-28T21-35-30.bak` prior to edits.
- Appended owner-approved `D-046 / ADR-0046` to `memory/DECISION_LOG.md`.

### 2. Remote Push of Phase 21 (`1f8a6b6`) & Phase 22 Deliverables (`CI-T01`)
- **Remote CI telemetry from `1f8a6b6` (run `45100987891`, 2026-11-23):** `5f391aa..1f8a6b6` pushed cleanly to Private Personal `WrdCstlg/WarGames`. On GitHub Actions, `gitleaks`, hygiene, `flatc` zero-drift, `cargo fmt`, `cargo clippy`, `wasm32`, `cargo test --workspace` (`114` tests), and `cargo build --workspace` all passed; `osv-scanner` flagged newly published `RUSTSEC-2026-0592` (`url 2.5.8 -> 2.5.9`), and the Windows smoke step hit `ECONNREFUSED` after `Start-Sleep -Seconds 1` while debug `cloud-gateway.exe` was still loading the 342-profile snapshot.
- **`CI-T01` (`BC`, `D-046`, closes `OBS-18-3`):** Upgraded `url` `2.5.8 -> 2.5.9` (`form_urlencoded` `1.2.2 -> 1.2.3`) in `Cargo.lock`; replaced fixed `Start-Sleep -Seconds 1` in `.github/workflows/ci.yml` with a 30-attempt x `500 ms` `/healthz` readiness poll; tightened `workspace_test_pass_floor` (`76 -> 114`) and `per_file_baselines` (`sim-core/src/lib.rs` `1156 -> 1077`, `sim-invariants/src/lib.rs` `527 -> 524`) in `.quality/thresholds.json`; expanded `tools/test-research-workflow.mjs` with `R-MUTATION-PROOF`; and verified all `P-9` gates plus a live local real-socket `/healthz` + WebSocket `PLWS` smoke run.

### 3. Open items
- Push of `CI-T01` to Private Personal `WrdCstlg/WarGames` awaits explicit owner affirmative reply to the fresh 5-line `G-SHIP-GATE` pre-flight (`S-8`).
- Remaining non-blocking observations: `OBS-17-8`, `OBS-17-10`, `OBS-17-11` (browser/DOM tooling), `OBS-18-5` (outside this repository), and `OBS-18-7` (analyst user-input fixtures).

## Checkpoint: 2026-12-21T20:35:00-05:00 (Phase 22 Follow-Up Supply-Chain Lockfile Patches Verified Against Live OSV.dev -- `D-047`, `CI-T02`)

### 1. Governance & SHA-256 Backups (`G-LOG-DECISIONS`, `R-BACKUP-FIRST`)
- Verified SHA-256 backups of `AGENTS.md` (`DEB502DB...`), `memory/DECISION_LOG.md` (`D2DAD572...`), `memory/PROGRESS_LOG.md` (`03BF60BF...`), `docs/VALIDATION_LEDGER.md` (`762C422E...`), `.polemos-ops/state.json` (`6FD23823...`), and `pnpm-workspace.yaml` (`B3BE5E16...`) at `C:\Users\SenanSumrein\.claude\backups\WarGames-*.2026-12-21T20-31-00.bak` prior to edits.
- Appended owner-approved `D-047 / ADR-0047` to `memory/DECISION_LOG.md`.

### 2. Remote CI Run `46228233337` (`0b37585`) & `CI-T02` Deliverables
- **Windows CI job green (`46228233337`, `ID 141237988550`):** Full `Rust Determinism, WASM & Multi-Persona Matrix` (including `flatc` zero-drift, `cargo fmt`, `clippy`, `wasm32`, `114` workspace tests, and the 30-attempt `/healthz` + `PLWS` WebSocket smoke test) passed completely on GitHub Actions.
- **`CI-T02` (`D-047`):** Patched `cookie 0.18.2 -> 0.18.3` (`RUSTSEC-2026-0594`) and `serde_json 1.0.154 -> 1.0.157` (`RUSTSEC-2026-0649/0650/0659`) in `Cargo.lock`, plus `minimatch >=11.0.10` (`GHSA-3924-r96c-gp9w`, `GHSA-c859-jr93-m5j4`, `GHSA-hqmv-qgp3-jx75`) and `cross-spawn >=7.1.1` (`GHSA-ghv9-86vm-4v8m`, `GHSA-m6qr-m48x-3xhh`, `GHSA-w3gc-668g-rf8f`) in `pnpm-workspace.yaml` and `pnpm-lock.yaml`. Live batch verification against `https://api.osv.dev/v1/querybatch` confirmed `OSV_SCANNED|crates=567|npm=292|UNIGNORED_COUNT=0` and `MISSING_LICENSES=[]`.

### 3. Open items
- Push of `CI-T02` to Private Personal `WrdCstlg/WarGames` awaits explicit owner affirmative reply to the fresh 5-line `G-SHIP-GATE` pre-flight (`S-8`).

## Checkpoint: 2026-12-22T02:05:00-05:00 (Phase 23 Provenance Honesty, `MODEL_PRIOR` Bundled Baseline, Provenance-Integrity Gate, Overclaim Cleanup & `README.md` -- `D-048`, `PV-T01`..`PV-T04`)

### 1. Governance & SHA-256 Backups (`G-LOG-DECISIONS`, `R-BACKUP-FIRST`)
- Backed up all 12 governance/instruction/config/doc/generator files before editing at `~/.claude/backups/WarGames-*.2026-12-22T01-55-42.bak` with SHA-256 equality verified.
- Appended owner-approved `D-048 / ADR-0048` to `memory/DECISION_LOG.md` (quoting `ask_question` A1..A4 verbatim).

### 2. Phase 23 Deliverables (`PV-T01`..`PV-T04`, `BC`/`BP` Separated)
- **`PV-T01` (`BC`):** Updated `tools/generate-global-bundled-data.mjs` to remove synthetic `x1.01`/`x0.99` `competing_estimates` (`118` rows removed) and relabel all `3,078` country `SourcedValue` entries, `12,908` inventory `SourcedValue` entries, and `342` `deterrence_posture` references to `SRC-POLEMOS-MODEL-PRIOR` / `MODEL_PRIOR` / `Low` (`manifest_version = 2.2.0`; `SHA_COUNTRIES=55793216...`, `SHA_INVENTORIES=616ef461...`). Clarified in `manifest.json` that external `SRC-*` rows are catalog references only and `sha256_hex` hashes output files, not upstream snapshots.
- **`PV-T02` (`BC`):** Added `tools/check-provenance-integrity.mjs` (`P-9` Gate 10, wired into `.github/workflows/ci.yml` and `tools/test-research-workflow.mjs`). Mutation-proven: exit `1` on pre-fix `HEAD` data (`15,348` violations), exit `1` on single-record `GTM` MBT mutation, exit `1` on synthetic `competing_estimates` mutation, exit `0` on clean tree (`model_priors=15986 verified_raw_backed=0 competing_unverified=0`).
- **`PV-T03` (`BP`):** Added `README.md` framed around verification engineering; cleaned overclaims across `docs/ACADEMIC_METHODOLOGY.md` (Section 11), `docs/ARCHITECTURE.md`, `docs/INSTRUCTOR_AND_STUDENT_GUIDE.md` (Section 7 + 171 states), `packages/ui-client/public/reader-guide.json`, 5 UI files (`ui_total_js_bytes = 399,137 <= 400,000`), `deterrence_and_rdm.rs` `exploratory_notice`, and Rust docstrings (keeping `sim-core/src/lib.rs` at `1077 <= B_f=1077`).
- **`PV-T04` (`BP`):** Synced `AGENTS.md`, `.polemos-ops/state.json` (Phase 23 + `PV-T01`..`PV-T04` + tighter `PERSONA-2`/`4`/`6` descriptions), and `docs/VALIDATION_LEDGER.md`.

### 3. Open items
- Push of `CI-T02` (`3f04ac6`) and Phase 23 (`PV-T01`..`PV-T04`) to Private Personal `WrdCstlg/WarGames` awaits explicit owner affirmative reply to a fresh 5-line `G-SHIP-GATE` pre-flight (`S-8`).
- Deferred follow-ups: replace `BASE_SEED_COMMIT = "60b09c1"` in `tools/generate-global-bundled-data.mjs` before any snapshot-repo export, ingest real WDI `SP.POP.TOTL`/`NY.GDP.MKTP.CD` with raw hashes, add a real LLM `ConstrainedC2Agent` adapter, tighten `compute_world_sha256` / `rng_tick` / pinned `libm`, run historical empirical validation, and select a public `LICENSE`.
- Remaining observations: `OBS-17-8`, `OBS-17-10`, `OBS-17-11`, `OBS-18-5`, `OBS-18-7`.

## Checkpoint: 2026-12-22T15:00:00-05:00 (Phase 24 Provenance Follow-Up: Run-Derived `MODEL_PRIOR` Export Count, Residual Source-Claim UI Copy & Hand-Authored Dyad File Relabel -- `D-049`, `PV-T05`..`PV-T08`)

### 1. Governance & SHA-256 Backups (`G-LOG-DECISIONS`, `R-BACKUP-FIRST`)
- Backed up 13 governance, doc, generator, gate and data files before editing at `~/.claude/backups/WarGames-*.2026-12-22T13-07-02.bak` with SHA-256 equality verified.
- Appended owner-approved `D-049 / ADR-0049` to `memory/DECISION_LOG.md`. It reconciles a parallel draft that had been labelled "D-048" in another agent session and was approved by the owner after `D-048` was committed. The draft's ID labels are void; only the items `D-048` left open were adopted.

### 2. Phase 24 Deliverables (`PV-T05`..`PV-T08`)
- **`PV-T05` (`BC`, `6e0c932`):** `services/cloud-gateway/src/export_api.rs` counts the `MODEL_PRIOR` values among a run's inputs (stored snapshot plus the run's Tier A overrides, checked against the run's `snapshot_sha256_hex`) and replaces the `members + 15` heuristic removed from `fow_guard.rs`. A changed snapshot yields `HTTP 409` `SNAPSHOT_CHANGED`. Three Given/When/Then tests in `services/cloud-gateway/tests/phase24_export_prior_count.rs` failed before (footer `18`, inputs `152`) and pass after. Workspace tests `117 passed` (floor `114`).
- **`PV-T06` (`BC`, View, `3f5d333`):** Removed "View 16 OSINT &amp; Academic Sources", "Current OSINT", "OSINT snapshot", "OSINT Year", "Historical Backcast", "cited range" and "cited figures" from six UI files (12 matches). Added a harness check that scans `packages/ui-client/src` for them. `ui_total_js_bytes = 399,116` (ceiling `400,000`).
- **`PV-T07` (`BC`, `4cf3a66`):** `data/bundled/ucdp_dyad_summary.json` is now `data/bundled/flashpoint_dyads.json` under `SRC-POLEMOS-SCENARIO-HINTS` (`manifest_version = 2.3.0`), with its UCDP dataset ID and journal citation replaced by a provenance note. `countries_tier_b.json` and `force_inventories_seed.json` regenerated byte-identical. `tools/check-provenance-integrity.mjs` now reads the dyad file (three mutation proofs).
- **`PV-T08` (docs):** Added `tools/check-bundled-value-identity.mjs` (read-only audit tool, mutation-proven), `docs/ACADEMIC_METHODOLOGY.md` Section 12, `README.md` notes, `AGENTS.md` (`P-9` Gate 10, `P-10`, `P-12`, Section 2), `docs/VALIDATION_LEDGER.md` Phase 24 (`CP-24-1`..`CP-24-6`, `OBS-24-1`..`OBS-24-4`) and `.polemos-ops/state.json`.

### 3. Open items
- Local `main` is ahead of `origin/main` (`0b37585`) by `CI-T02`, Phase 23 and Phase 24. Any push to Private Personal `WrdCstlg/WarGames` awaits an owner reply to a fresh 5-line `G-SHIP-GATE` pre-flight (`S-8`).
- Not exercised from the approved draft: removing catalog-reference manifest entries (withdrawn, `D-049` item 5) and the value-level raw-receipt check (deferred to the WDI ingestion unit, `D-049` item 6, `OBS-24-3`).
- Remaining observations: `OBS-17-8`, `OBS-17-10`, `OBS-17-11`, `OBS-18-5`, `OBS-18-7`, `OBS-24-1`..`OBS-24-4`.


## Checkpoint: 2026-12-23T11:05:00-05:00 (Phase 26 Hosted CI Repair: `cargo-deny` on Linux, Pinned Local Container Gate 11 & Governance Sync -- `D-050`, `CI-T03`..`CI-T07`)

### 1. Governance & SHA-256 Backups (`G-LOG-DECISIONS`, `R-BACKUP-FIRST`)
- Acknowledged out-of-band commit `5028279` (`README.md` only; `CIS-1` cleared by owner approval); verified `docs/PHASE_26_EXECUTION_PROMPT.md` SHA-256 `DB0B21E798C13537795910DEBF65C1EF34CA368536DE4C556FC260AE5AA9D36A`.
- Backed up all 7 files (`AGENTS.md`, `README.md`, `memory/DECISION_LOG.md`, `memory/PROGRESS_LOG.md`, `docs/VALIDATION_LEDGER.md`, `.polemos-ops/state.json`, `Cargo.toml`) to `C:\Users\SenanSumrein\.claude\backups\WarGames-*.2026-12-23T10-45-30.bak` with exact SHA-256 equality verified.
- Appended owner-approved `D-050 / ADR-0050` (`OD-1`..`OD-5`) to `memory/DECISION_LOG.md`.

### 2. Phase 26 Deliverables (`CI-T03`..`CI-T07`)
- **`CI-T03` (`6b36f80`):** Added `tools/check-cargo-deny.mjs` (Gate 11, pinned `EmbarkStudios/cargo-deny-action` commit `bb119f768ea239e765aeaef5769558d4f21213aa` as `p26-cargo-deny:bb119f7` against clean `git archive` / `--dir` exports), appended `D-050`, and committed `docs/PHASE_26_EXECUTION_PROMPT.md`. Reproduces hosted baseline `H3` (`advisories FAILED, bans FAILED, licenses FAILED, sources ok`, `rejected=10, wildcard=9, yanked=4`, exit `1`).
- **`CI-T04` (`016411e`, `OD-1`):** Added `publish = false` under `[package]` in all 10 workspace member `Cargo.toml` files; `cargo-deny` Gate 11 clears `licenses ok` (`rejected=0`, `wildcard=9, yanked=4`, exit `1`).
- **`CI-T05` (`d4143ae`, `OD-2`):** Added `version = "0.1.0"` to all 8 internal workspace path dependencies in root `Cargo.toml:49-56`; `Cargo.lock` unchanged; `cargo-deny` Gate 11 clears `bans ok` (`wildcard=0`, `yanked=4`, exit `1`).
- **`CI-T06` (`b596052`, `OD-3`):** Updated strictly the 4 yanked crates in `Cargo.lock` (`pin-project-lite 0.2.17 -> 0.2.19`, `serde 1.0.229 -> 1.0.230`, `serde_core 1.0.229 -> 1.0.230`, `serde_derive 1.0.229 -> 1.0.230`); Gate 11 passes locally in the CI container (`[CARGO-DENY-GATE PASS] advisories ok, bans ok, licenses ok, sources ok`, exit `0`); planted failure proof (dropping `version = "0.1.0"` from `polemos-schemas` in an exported temp dir) fails with exit `1` (`bans FAILED`, `wildcard=7`).
- **`CI-T07`:** Synced `AGENTS.md` (`P-9` Gate 11, `P-10`, `P-12`, Section 2), `README.md` (`## The checks`), `docs/VALIDATION_LEDGER.md` (`CP-26-1`..`CP-26-6`, `OBS-26-1`..`OBS-26-5`), `.polemos-ops/state.json`, and this checkpoint. Ran `pwsh -File "C:\AI Projects\_governance\Test-InstructionDisplacement.ps1"`: 0 findings in `WarGames`, 3 pre-existing external findings (`2 CLAUDE-TOO-OLD` for `.antigravity extension` and `PATH` `claude.ps1`; `1 GEMINI-NO-IMPORT` in `C:\AI Projects\Asset Trading System\Asset Finance Management\GEMINI.md`).

### 3. Open items
- Push of `5028279` + `CI-T03`..`CI-T07` to Private Personal `WrdCstlg/WarGames` awaits explicit owner approval of the 5-line `G-SHIP-GATE` pre-flight (`S-8` / `CIS-9`); hosted runner execution is not proven until the push completes.
- `docs/PHASE_25_EXECUTION_PROMPT.md` remains untracked and untouched (`0FAD60D62499C101B11C8690488CC865D00F441DD128DA87430C9F33BF58C6E9`).
- Remaining observations: `OBS-17-8`, `OBS-17-10`, `OBS-17-11`, `OBS-18-5`, `OBS-18-7`, `OBS-24-1`..`OBS-24-4`, `OBS-26-1`..`OBS-26-5`.
