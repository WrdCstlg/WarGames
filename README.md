# Project Polemos

A multi-scale wargaming simulation workbench exploring how to place untrusted order generation behind schema checks, invariant gates, and a type-sealed capability token before state mutation.

**Status:** Experimental, non-commercial, proprietary (`LicenseRef-Polemos-Proprietary` in [Cargo.toml](Cargo.toml); no open-source `LICENSE` file has been selected yet). Do not treat simulation outputs as validated forecasts or empirical military-balance data.

## What this repository demonstrates (and what it does not)

| Area | Implemented today | Important caveats |
| :--- | :--- | :--- |
| **Sealed mutation boundary** | Ring 1A ([crates/sim-invariants](crates/sim-invariants)) validates C-BML JSON against Draft 2020-12 JSON Schema, conventional-only `NoWmdInvariant`, and conservation checks before minting private-field capability tokens (`ValidatedOrder`, `ValidatedUnitSpawn`, `ValidatedDisaggregation`, `ValidatedReaggregation`, `ValidatedCoalition`, `ValidatedForcePackage`). | Checks are enforced by Rust visibility boundaries, clippy lints, and tests (unit, integration, and `proptest` fuzzing), not by formal theorem proving or SMT. |
| **C2 agent adapter boundary** | `ConstrainedC2Agent` ([crates/sim-ai-c2/src/lib.rs](crates/sim-ai-c2/src/lib.rs)) defines the validation boundary for command-order JSON. | **No LLM is wired in yet.** The two existing implementations (`DeterministicHtnAdapter` and `HtnDoctrinePlanner`) are both deterministic. Tests labeled `LLM-AGENT` feed hand-written JSON payloads. |
| **Seeded repeatable simulation core** | Ring 1B ([crates/sim-core](crates/sim-core)) bans `std::collections::HashMap`/`HashSet` via `clippy::disallowed_types`, avoids wall-clock/UUID calls, and derives `ChaCha8Rng` streams from `(master_seed, tick_index, subsystem_tag, entity_id, tag)`. | **Same-platform repeatability, not guaranteed cross-platform bit-identity.** `sim-geodesy` uses `std` `f64::{sin, cos, tan, atan2}` and `sim-analytics` uses `powf`/`exp` without a pinned pure-Rust `libm`. `compute_world_sha256` omits `master_seed`, `pending_salvos`, `weapon_profiles`, and `total_hulls_destroyed`. `salvo_adjudicator.rs` has a minor `rng_tick` aliasing edge case across `(tick 0, sub_idx 1)` and `(tick 1, sub_idx 0)`. |
| **Server-side fog-of-war (`SL-13`)** | `services/cloud-gateway` filters opposing ground truth out of faction views, redacts `GET /api/v1/runs/:run_id/replication-package` to `WhiteCellAdjudicator` (`HTTP 403`), and uses opaque sensor track IDs (`fow_guard.rs`). | Honest-seminar model: `?role=` is an unauthenticated query parameter chosen by the client (`D-045` `A1`). `/api/v1/countries` is public pre-war reference data. |
| **Bundled force & macro data** | `data/bundled/` ships 171 sovereign profiles (`2021` and `2025` vintages) and 20-class equipment arrays so the workbench runs offline. | **All bundled quantitative values are currently tagged `MODEL_PRIOR` (`Low` confidence, `SRC-POLEMOS-MODEL-PRIOR`, `D-048`).** Prior versions stamped formula-derived counts, synthetic 2021 scaling factors, synthetic `x1.01`/`x0.99` `competing_estimates`, and unverified seed values as `BUNDLED` or `ANALYST_AUTHORED`. Those synthetic `competing_estimates` were removed and all unverified values downgraded to `MODEL_PRIOR`. |
| **Empirical validation** | None. | No simulation run has been benchmarked against a real historical campaign with independently verified empirical data. |

## What the old gates caught vs. missed (and the new gate)

- **Caught:** Tier L (`data/local/`) leaks in git, SHA-256 drift between `data/bundled/*.json` and `manifest.json`, forbidden WMD identifiers, Ring boundary violations, `HashMap`/`HashSet` usage, schema-invalid C-BML orders, and `SL-13` redaction regressions covered by tests.
- **Missed:** [tools/check-license-leaks.mjs](tools/check-license-leaks.mjs) checked hash parity and license markers, not whether a cited external source actually backed the stored number. As a result, formula-generated inventory counts (for example `round(activeK * 0.45)`), synthetic `x1.01`/`x0.99` "competing estimates", and constant-ratio 2021 backcasts passed `[LICENSE-GATE PASS]` while labeled `SRC-UNROCA-UNODA`, `SRC-WDI-MACRO`, `SRC-NATO-COMMUNIQUE-2025`, `SRC-MOD-WHITEPAPERS-2025`, or `SRC-DIA-MILPOWER`.
- **Added (`D-048`):** [tools/check-provenance-integrity.mjs](tools/check-provenance-integrity.mjs) (`P-9` Gate 10) rejects any non-`MODEL_PRIOR` quantitative value (or any `competing_estimates` entry) unless `data/bundled/manifest.json` pins a real `raw_source_sha256` (distinct from generated output hashes) backed by an existing file under `data/`. It also rejects `MODEL_PRIOR` values whose confidence is not `Low` or whose locator contains external source prefixes.
- **Still missed by the first version of that gate, fixed in `D-049`:** `data/bundled/ucdp_dyad_summary.json` held 24 hand-written scenario dyads under a UCDP dataset ID and a journal citation, in a file the gate never opened. It is now `data/bundled/flashpoint_dyads.json` under `SRC-POLEMOS-SCENARIO-HINTS`, and the gate reads it. Research export footers also printed "side members + 15" as the number of `MODEL_PRIOR` assumptions; they now count the priors among the run's own inputs (152 for a three-state run that used to print 18) and refuse to print a count when the stored data changed after the run.
- **Known limit of the gate today:** it proves that a pinned raw file exists and matches its hash, not that the file contains the value. No bundled value should leave `MODEL_PRIOR` until that value-level check is built.

## Architecture (4-ring inward DAG)

- **Ring 0:** `packages/schemas` (FlatBuffers, Draft 2020-12 JSON Schemas, `SourcedValue` contracts), `crates/sim-geodesy` (WGS-84/ECEF geodesy).
- **Ring 1:** `crates/sim-invariants` (sealed validation gates, `NoWmdInvariant`, Hamilton conservation), `crates/sim-core` (private-field `IndexMap` ECS, `ChaCha8Rng` hierarchy, kinematics, salvo/Lanchester combat).
- **Ring 2:** `crates/data-ingest` (SQLite/DuckDB schemas, `FrozenForceSnapshot`), `crates/sim-compute-gpu` (CPU reference viewshed), `crates/sim-ai-c2` (deterministic HTN doctrine planners & `ConstrainedC2Agent`), `crates/sim-analytics` (stylized campaign Monte Carlo, RDM regret, exports, `polemos_sweep` CLI).
- **Ring 3:** `services/cloud-gateway` (Axum REST/WebSocket gateway), `apps/desktop-tauri` (Tauri v2 shell), `packages/symbology-msdl` (MIL-STD-2525E SVG), `packages/ui-client` (React 19 Command Center UI).

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and [docs/ACADEMIC_METHODOLOGY.md](docs/ACADEMIC_METHODOLOGY.md) for details and citation checks.

## Local verification commands (`P-9` gates)

```powershell
pnpm lint:boundaries
pnpm -r typecheck
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo check -p polemos-schemas -p sim-geodesy -p sim-invariants -p sim-core --target wasm32-unknown-unknown
cargo test --workspace
node tools/check-ratchets.mjs
node tools/test-roster-reducer.mjs
node tools/test-staff-brief.mjs
node tools/test-research-workflow.mjs
node tools/check-license-leaks.mjs
node tools/check-provenance-integrity.mjs
```

## Known follow-ups before any public release

1. Replace the `BASE_SEED_COMMIT = "60b09c1"` `git show` dependency in [tools/generate-global-bundled-data.mjs](tools/generate-global-bundled-data.mjs) before exporting a history-stripped snapshot repository.
2. Ingest real World Bank WDI `SP.POP.TOTL` and `NY.GDP.MKTP.CD` snapshots (keeping `MS.MIL.*` excluded per `D-023`) with pinned raw files under `data/` so macro fields can legitimately move off `MODEL_PRIOR`. Extend the provenance gate first so it looks each value up in the pinned file at its locator (`D-049` item 6).
3. Add a real LLM adapter implementing `ConstrainedC2Agent` with recorded proposed-vs-rejected tallies by invariant.
4. Choose a public license (currently `LicenseRef-Polemos-Proprietary` with no `LICENSE` file).
5. Scrub or replace git history via a curated snapshot repo if avoiding publication of local workstation paths in historical governance records and personal commit author email metadata.
