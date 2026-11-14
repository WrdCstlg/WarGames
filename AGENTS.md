# Project Polemos -- Agent Governance & Repository Profile (`AGENTS.md`)

## 1. Repository Profile Contract (`P-1`..`P-12`)

- **`P-1` North Star:** Multi-Scale Deterministic Wargame Simulation, Analysis & C4ISR Visualization Platform scaling from meter-level tactical firefights to multi-theater strategic wars across Native Desktop (Tauri v2) and Web (WASM / Cloud).
- **`P-2` Priority Matrix:**
  1. Perceptual Fog-of-War & Air-Gap Security (`EntityTruthRecord` never leaks to faction clients; `polemos-asset://` blocks path traversal; non-commercial dataset gating enforced in SQL).
  2. Cross-Platform Bit/Tick Determinism (`ChaCha8Rng` key derivation, no `HashMap`/`HashSet` iteration non-determinism in Ring 0/1, `wasm32-unknown-unknown` compatibility).
  3. Sealed Order Invariant Gate (`ValidatedOrder` capability token constructible only in `sim-invariants`).
  4. MORS Conservation Laws (hulls, fuel, and munitions strictly conserved across disaggregation and re-aggregation).
  5. Ergonomics, Observability & Developer Telemetry (`tools/mission-control.mjs` + `.polemos-ops/`).
- **`P-3` Layer Map (4-Ring Inward Dependency Architecture):**
  - **Ring 0 (Foundations & Wire Contracts):** `packages/schemas` (`polemos-schemas`, `@polemos/schemas`), `crates/sim-geodesy`. Zero I/O, zero async runtimes, `wasm32-unknown-unknown` clean.
  - **Ring 1 (Deterministic Core & Invariants):** `crates/sim-invariants` (Ring 1A), `crates/sim-core` (Ring 1B). Imports Ring 0 only; ECS component state fields remain private; `sim-core` mutates state solely through a sealed `ValidatedOrder` capability token constructible only inside `sim-invariants`.
  - **Ring 2 (Adapters, Persistence, Compute & AI):** `crates/data-ingest`, `crates/sim-compute-gpu`, `crates/sim-ai-c2`, `crates/sim-analytics`. Implements Ring 1 port traits; never imported by Ring 0 or Ring 1. Keep `duckdb` confined strictly to `sim-analytics` and `data-ingest`.
  - **Ring 3 (Delivery Shells & Presentation):** `apps/desktop-tauri`, `services/cloud-gateway`, `packages/symbology-msdl`, `packages/ui-client`. Never mutate ECS structs directly and never transmit `EntityTruthRecord` over non-White-Cell channels.
- **`P-4` Path Classes:**
  - `Logic`: `crates/*/src/**`, `services/*/src/**`, `apps/desktop-tauri/src/**`, `packages/schemas/src/**` (excluding `generated/`).
  - `View`: `packages/ui-client/src/**`, `packages/symbology-msdl/src/**`.
  - `Vendored / Generated`: `packages/schemas/src/generated/**`, `packages/schemas/ts/generated/**`, `.tools/**`.
- **`P-5` NFR Budgets:**
  - Zero upward ring dependencies (`architecture_dag` test & `eslint-plugin-boundaries`).
  - Zero `unsafe` in handwritten Rust (`unsafe_code = "deny"` at workspace level; isolated `#[allow(unsafe_code)]` allowed only inside `packages/schemas/src/generated/`).
  - Zero `HashMap`/`HashSet` in handwritten Rust (`disallowed_types = "deny"` at workspace level; isolated `#[allow(clippy::disallowed_types)]` permitted only on `load_tauri_context()` in `apps/desktop-tauri/src/main.rs` per `D-005`).
  - Zero synchronous blocking on Tauri IPC threads (`async` Tokio command handlers only).
  - Dynamic quality & NFR ratchets (`D-H13` / `D-011`..`D-034`) enforced via `.quality/thresholds.json` and `node tools/check-ratchets.mjs` (`Logic` `T=300, N=300, H=500` with per-file `B_f` baselines; `View` `T=250, N=250, H=400`; `ui_initial_js_max_bytes = 250000`; `ui_total_js_max_bytes = 400000`; `workspace_test_pass_floor = 76`).
- **`P-6` External Dependencies:** Pinned `flatbuffers = "=24.3.25"`, `rand_chacha`, `indexmap`, `rusqlite` `0.42` (bundled, `D-009`), `duckdb` (bundled), `sqlparser`, `jsonschema`, `proptest`, `axum`, `tokio`, `tauri` v2, React 19, TypeScript 5.
- **`P-7` Corpus & Fixtures:** Canonical FlatBuffers `.fbs` schemas (`common.fbs`, `state_delta.fbs`, `cbml_orders.fbs`), Draft 2020-12 JSON Schemas (`cbml_order.schema.json`, `msdl_scenario.schema.json`), and triple-engine SQL DDL migrations (`postgres`, `sqlite`, `duckdb`).
- **`P-8` Inclusivity, Ergonomics & Style Scope (`D-025`):** Enforce WCAG 2.1 AA across `packages/ui-client` (keyboard path for every interactive control, semantic `<table>` headers/captions for screen readers, and faction identity never conveyed by color alone); avoid em dashes across all documentation, governance files, code comments, SQL files, and UI copy.
- **`P-9` QA Gates in Order:**
  1. `pnpm lint:boundaries` (ESLint Ring boundary gate)
  2. `pnpm -r typecheck` (Strict TypeScript compiler check across all packages)
  3. `cargo fmt --all -- --check` (Workspace Rust formatting gate; generated FlatBuffers modules skipped)
  4. `cargo clippy --workspace --all-targets -- -D warnings` (Determinism & `disallowed-types` lint gate)
  5. `cargo check -p polemos-schemas -p sim-geodesy -p sim-invariants -p sim-core --target wasm32-unknown-unknown` (WASM portability gate)
  6. `cargo test --workspace` (All 5 Persona validation test suites + unit/integration tests)
  7. `node tools/check-ratchets.mjs` (`D-H13` dynamic code-health & NFR budget gate)
- **`P-10` Tooling Registry:**
  - `.polemos-ops/run-logged.mjs`: Flight-recorder wrapper logging every build/test command to `.polemos-ops/events.jsonl` (`EXISTS @.polemos-ops/run-logged.mjs`).
  - `tools/mission-control.mjs`: Local SSE dashboard on `http://127.0.0.1:4400` (`pnpm ops:watch`, `EXISTS @tools/mission-control.mjs`).
  - `tools/check-ratchets.mjs`: Dynamic `D-H13` code-health & NFR ratchet verifier reading `.quality/thresholds.json` (`EXISTS @tools/check-ratchets.mjs`).
  - `tools/test-roster-reducer.mjs`: Pure `rosterReducer.ts` `SG-1..SG-9` safeguard & 400-step disjointness property fuzz verifier (`EXISTS @tools/test-roster-reducer.mjs`).
  - `tools/verify-map-tiles.mjs`: Content-aware 256x256 PNG/JPEG tile & anti-watermark verifier rejecting CARTO placeholder hashes (`EXISTS @tools/verify-map-tiles.mjs`).
  - `tools/package-release.mjs`: Deterministic `R-VERSIONED` release bundler writing `SHA256SUMS.txt` and `release-manifest.json` (`EXISTS @tools/package-release.mjs`).
  - `.tools/bin/flatc.exe`: Repo-local FlatBuffers v24.3.25 compiler (`EXISTS @.tools/bin/flatc.exe`).
- **`P-11` Owner-Only Actions & Repo Stop Codes (`SL-13+`):**
  - `SL-13`: Any attempt to expose `EntityTruthRecord` to non-White-Cell sessions (`FactionSensorFiltered` must omit ground truth).
  - `SL-14`: Any dependency edge violating the 4-Ring Inward Dependency DAG or importing `duckdb`, `rusqlite`, `tokio`, `wgpu`, or `axum` into Ring 0 or Ring 1.
  - `SL-15`: Any commercial build flag enabled on a `NON_COMMERCIAL_RESTRICTED` provenance dataset (`chk_license_commercial_gate`).
- **`P-12` Open Items:** Phase 1 (`P1-T01`..`P1-T07`), Phase 2 (`P2-T01`..`P2-T05`), Swarm Expansion (`D-012`), Joint Multi-Domain Conventional Wargaming System (`D-014`), Phase 9 Global Coalition Wargaming on Open-Source Force Data (`GW-T00`..`GW-T08`, `D-015`..`D-025`), Phase 10 Native Desktop Shell & Dynamic Any-Dyad Theaters (`GW-T09`..`GW-T12`, `D-026`), Phase 11 Guided 4-Step Wargame Studio, 171 Sovereign States, 16 OSINT Sources & 24 Global Core/Periphery Theaters (`GW-T13`..`GW-T17`, `D-027`..`D-030`), Phase 12 Unified Executive Command Center Dashboard, Live `T+0` Unfolding & Coherent Auto-Select Solver (`GW-T18`..`GW-T20`, `D-031`), Phase 13 Multi-Domain 12-Basemap Cartography Suite, Global Natural Earth Vector Atlas & Strategic GIS Overlays (`GW-T21`..`GW-T23`, `D-032`), Phase 14 Parties Picker, Auto-Select Safeguards (`SG-1`..`SG-9`), Content-Verified Watermark-Free Cartography & Phase-Aware Accessible Command Center (`UX-T01`..`UX-T07`, `D-033`), and Phase 15 Unmasked Conventional Victory Probabilities, Branch/Country Force Losses & Center-Stage Campaign Results Board (`UX-T08`..`UX-T09`, `D-034`) are locked; hardware `wgpu` GPU adapter execution and full 3D globe terrain mesh streaming remain deferred to subsequent phases.

## 2. Atomic Task & Clean-Tree Protocol

1. Claim one task ID at a time (`P1-T01` through `P1-T07`, `P2-T01` through `P2-T05`, `GW-T00` through `GW-T23`, `UX-T01` through `UX-T09`) in `.polemos-ops/state.json`.
2. Execute build and verification checks via `node .polemos-ops/run-logged.mjs <TASK_ID> <CMD...>`.
3. Commit atomically (local repository, no attribution trailers) once `git status --porcelain` is clean for the completed task.
