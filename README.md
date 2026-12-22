# Project Polemos

An exploratory, multi-scale wargaming simulation workbench and C4ISR command console built for two intersecting purposes: **social-science and security-studies education** (surfacing how assumptions drive conflict outcomes under uncertainty) and **verification-oriented software engineering** (isolating untrusted command generation behind schemas, invariant checks, and type-sealed capability tokens before simulation state can change).

> **Status:** Experimental, non-commercial, proprietary (`LicenseRef-Polemos-Proprietary` in [Cargo.toml](Cargo.toml); no open-source `LICENSE` file has been selected yet). **Do not treat outputs as forecasts or empirical military-balance data.** All quantitative values currently bundled under `data/bundled/` are tagged `MODEL_PRIOR` (`Low` confidence, `SRC-POLEMOS-MODEL-PRIOR`, `D-048`), and no run has been benchmarked against a real historical campaign with independently verified data.

---

## Goals and Objectives

### Social Science, International Relations, and Policy Analysis

Polemos draws on the exploratory modeling tradition in defense and security studies (Davis, RAND `MR-638-AF/A/OSD`; Dewar, RAND `CB-399`; Lempert, Popper, and Bankes, RAND `MR-1626-RPC`) rather than point prediction. Its core research and teaching objectives are:

1. **Make assumptions explicit instead of burying them.** Every quantitative input enters through a `SourcedValue` contract (`value`, `low`, `high`, `source_id`, `locator`, `retrieved_on`, `confidence`, `tier`). Disagreeing sources are never silently averaged; precedence follows `MODEL_PRIOR (0) < BUNDLED (1) < ANALYST_AUTHORED (2) < LOCAL_IMPORT (3) < INSTITUTION_IMPORT (4)`, with an optional spanning-envelope mode (`EnvelopeSpanningAllSources`).
2. **Teach distributions, sensitivity, and robustness.** Instead of declaring a single winner, analytical sweeps report run frequencies with 95% Wilson confidence ranges, `P10 / P50 / P90` loss quantiles, one-at-a-time sensitivity tornadoes, and stylized Lempert Robust Decision Making (RDM) minimax-regret comparisons across baseline, low-readiness, adversary-surge, and acute-escalation futures.
3. **Keep conventional war and deterrence framing analytically legible.** Playable forces are strictly conventional (`NoWmdInvariant` blocks nuclear, biological, chemical, radiological, and strategic delivery identifiers). Nuclear deterrence appears solely as an explicit, editable `existential_threat_threshold` modeling assumption (`D-019`) that shifts outcomes to `ExistentialDeterrenceStandoff` when crossed, illustrating why conventional war termination cannot be reduced to pure attrition. *(Note: this rule is a modeling assumption of Polemos and has not been checked against any published study.)*
4. **Support classroom Model-Game-Model seminars safely.** Sessions use ephemeral, anonymous cell roles (`WhiteCellAdjudicator`, `BlueCommand`, `RedCommand`, `GreenNeutral`) with zero student names, emails, IDs, or grades stored anywhere in SQL, DuckDB, logs, or exports.
5. **Respect academic data licensing.** Redistributable defaults and non-commercial / restricted academic datasets (`COW`, `SIPRI`, `ATOP`, `IISS`) are separated structurally: restricted datasets belong strictly in git-ignored `data/local/` (`LOCAL_ONLY`) and are blocked from git and exported replication packages at the SQL constraint level (`chk_redistribution_gate`, `chk_license_commercial_gate`) and by automated checks.

### Verification Engineering and Reproducibility

1. **Sealed state-mutation boundaries.** Ring 1A (`crates/sim-invariants`) validates candidate order JSON against Draft 2020-12 JSON Schemas, conventional-only WMD rules, and conservation checks before minting private-field capability tokens (`ValidatedOrder`, `ValidatedUnitSpawn`, `ValidatedDisaggregation`, `ValidatedReaggregation`, `ValidatedCoalition`, `ValidatedForcePackage`).
2. **Conservation and repeatability.** Equipment partitions across fronts and echelons use Hamilton's largest-remainder method to avoid fractional hulls. Ring 1B (`crates/sim-core`) bans `std::collections::HashMap` and `HashSet`, avoids wall-clock and UUID calls, and derives `ChaCha8Rng` streams from `(master_seed, tick_index, subsystem_tag, entity_id, tag)`.
3. **Server-side fog-of-war (`SL-13`).** The gateway filters opposing ground truth out of faction responses, replaces enemy entity IDs with opaque per-observer track IDs, and restricts `GET /api/v1/runs/:run_id/replication-package` to `WhiteCellAdjudicator` (`HTTP 403` for other roles).
4. **Honest provenance gating.** After discovering that a hash-parity and license gate cannot verify whether a cited external source actually supports a stored number, Polemos added a provenance-integrity gate (`tools/check-provenance-integrity.mjs`) that fails on any non-`MODEL_PRIOR` value lacking a pinned raw upstream snapshot hash distinct from generated output hashes, and checks `data/bundled/flashpoint_dyads.json`.

---

## What It Does Today (and Known Limits)

| Area | Implemented | Caveats and current limits |
| :--- | :--- | :--- |
| **Interactive Command Center UI** | React 19 + Vite workspace (`packages/ui-client`) with country/coalition selection, force balance comparison, data-provenance drawer, `H`-hour live map play, `30s / 5m / 30m / Auto` stepping, `H+2h` to `D+30` campaign horizons, COA comparison, staff brief, reader's guide, and CSV export. | Browser DOM end-to-end tests are not yet automated in CI; pure TypeScript model harnesses run under Node. |
| **Desktop & Gateway** | Tauri v2 desktop wrapper (`apps/desktop-tauri`) with loopback sidecar and `polemos-asset://` byte-range protocol, plus an Axum REST/WebSocket gateway (`services/cloud-gateway`). | Honest-seminar model: `?role=` is an unauthenticated client-selected query parameter (`D-045` `A1`). `/api/v1/countries` is public pre-war reference data. |
| **Sealed Order & Coalition Gates** | Ring 1A schema, `NoWmdInvariant`, and conservation gates tested via unit, integration, and `proptest` fuzz suites. | Enforced by Rust visibility, lints, and tests (not SMT or formal theorem proving). |
| **C2 Agent Adapter Boundary** | `ConstrainedC2Agent` trait (`crates/sim-ai-c2/src/lib.rs`) defines the validation boundary for command-order JSON. | **No LLM is wired in yet.** Both implementations (`DeterministicHtnAdapter` and `HtnDoctrinePlanner`) are deterministic. Tests containing `LLM-AGENT` feed hand-written JSON payloads. |
| **Simulation & Repeatability** | Multi-scale WGS-84 kinematics, Hughes salvo and RK4 Lanchester combat, stylized 4-phase campaign Monte Carlo, sustainment pulses, and SHA-256 snapshot checks. | **Same-platform repeatability only.** `sim-geodesy` uses `std` `f64` trig and `sim-analytics` uses `powf`/`exp` without a pinned pure-Rust `libm`, so cross-OS / `wasm32` bit-identity is unverified. `compute_world_sha256` omits `master_seed`, `pending_salvos`, `weapon_profiles`, and `total_hulls_destroyed`. `salvo_adjudicator.rs` aliases `rng_tick` across `(tick 0, sub_idx 1)` and `(tick 1, sub_idx 0)`. |
| **Bundled Data (`data/bundled/`)** | 171 sovereign profiles (`2021` and `2025` vintages), 20-class equipment arrays, and 24 hand-authored scenario dyad hints (`flashpoint_dyads.json`, `SRC-POLEMOS-SCENARIO-HINTS`) so the workbench runs offline. | **All bundled numeric values are `MODEL_PRIOR` (`Low` confidence, `SRC-POLEMOS-MODEL-PRIOR`, `D-048`).** Earlier formula-derived counts, constant-ratio 2021 backcasts, synthetic `x1.01`/`x0.99` `competing_estimates` (deleted), and unverified seed values are not verified empirical extracts. `flashpoint_dyads.json` was renamed from `ucdp_dyad_summary.json` under `D-049` so hand-authored hints are not presented as UCDP data. |
| **Exports & Batch CLI** | Role-filtered CSV, DuckDB Parquet, `booktabs` LaTeX, and Markdown exports (gateway export footers count the `MODEL_PRIOR` values among the run's own inputs and return `HTTP 409 SNAPSHOT_CHANGED` if stored data changed after the run), plus headless `polemos_sweep` CLI writing `matrix_summary.csv` and `SHA256SUMS.txt`. | Outputs remain exploratory model results conditional on inputs; no empirical benchmark against a real conflict has been run. |

---

## Repository Contents (4-Ring Inward Architecture)

```text
packages/
  schemas/          Ring 0: FlatBuffers (.fbs), Draft 2020-12 JSON Schemas, SourcedValue types, SQL DDL
  symbology-msdl/   Ring 3: MIL-STD-2525E 20-digit SIDC validator and SVG renderer
  ui-client/        Ring 3: React 19 Command Center UI, reader's guide, map overlays, staff-brief models
crates/
  sim-geodesy/      Ring 0: WGS-84/ECEF ellipsoid geodesy (Vincenty direct/inverse, Bowring inversion)
  sim-invariants/   Ring 1A: Sealed tokens, NoWmdInvariant, coalition & Hamilton conservation gates
  sim-core/         Ring 1B: Private-field IndexMap ECS, ChaCha8Rng hierarchy, kinematics, salvo/Lanchester
  data-ingest/      Ring 2: SQLite/DuckDB stores, FrozenForceSnapshot, local Tier L CSV importers
  sim-compute-gpu/  Ring 2: CPU reference 4/3-Earth viewshed engine and WGSL shader contract
  sim-ai-c2/        Ring 2: ConstrainedC2Agent trait and deterministic HTN doctrine planners
  sim-analytics/    Ring 2: Campaign Monte Carlo, RDM/tornado analytics, exports, polemos_sweep CLI
services/
  cloud-gateway/    Ring 3: Axum REST/WebSocket gateway, SL-13 fog-of-war guard, Docker image
apps/
  desktop-tauri/    Ring 3: Tauri v2 native desktop shell and polemos-asset:// range handler
data/bundled/       Offline MODEL_PRIOR JSON files, flashpoint_dyads.json, manifest.json (data/local/ git-ignored)
docs/               Architecture, methodology + citation checks, instructor guide, validation ledger
memory/             Append-only decision log (ADR-style) and progress checkpoints
tools/              Quality ratchets, license/provenance gates, value-identity audit, UI model harnesses, ops dashboard
```

---

## How to Use It

### Prerequisites

- **Rust** toolchain matching [rust-toolchain.toml](rust-toolchain.toml) (`rust-version = "1.90"` in [Cargo.toml](Cargo.toml)) with `rustfmt`, `clippy`, and `wasm32-unknown-unknown` target for full checks.
- **Node.js 22+** and **pnpm 12** (`packageManager: pnpm@12.18.0`).
- **Docker** (optional, for the Compose stack with PostgreSQL/PostGIS/TimescaleDB).

### 1. Install Frontend Dependencies

```powershell
pnpm install --frozen-lockfile
```

### 2. Run Locally (Gateway + Web UI)

The gateway binary defaults to `127.0.0.1:8080`, while the UI client defaults to `http://127.0.0.1:18088` (matching Docker Compose). Set `POLEMOS_GATEWAY_BIND` so both match:

Terminal 1 (backend gateway):

```powershell
$env:POLEMOS_GATEWAY_BIND = "127.0.0.1:18088"
cargo run -p cloud-gateway
```

Terminal 2 (React 19 UI on `http://127.0.0.1:1420`):

```powershell
pnpm --filter @polemos/ui-client dev
```

*(On bash/zsh, replace the env line with `POLEMOS_GATEWAY_BIND=127.0.0.1:18088 cargo run -p cloud-gateway`.)*

### 3. Run via Docker Compose (PostgreSQL/TimescaleDB + Gateway)

```powershell
Copy-Item .env.example .env
docker compose -f docker-compose.dev.yml up -d
```

This exposes `postgres-timescale` on `127.0.0.1:15432` and `cloud-gateway` on `127.0.0.1:18088` (check `http://127.0.0.1:18088/healthz`).

### 4. Typical Seminar or Research Workflow

1. Open `http://127.0.0.1:1420` and choose a cell role (`White Cell` for control/full view, `Blue Cell` / `Red Cell` for fog-of-war play, `Green Cell` for observer).
2. Select countries for each coalition and inspect **Data sources** to view tiers (`MODEL_PRIOR` vs. any analyst or local data you load), uncertainty bounds, and precedence.
3. Choose an operational horizon (`H+2h` through `D+30`) and live step size (`30s`, `5m`, `30m`, `Auto`), then run the simulation or fast-forward.
4. Inspect outcome distributions, sensitivity drivers, and Side A course-of-action regret, or **Pin baseline** and **Compare COA** against a second run.
5. Export the staff brief / CSV, structured tables (`GET /api/v1/runs/:run_id/export?role=WhiteCellAdjudicator&format=csv|parquet|latex|markdown`), or (White Cell only) a replication package.
6. See [docs/INSTRUCTOR_AND_STUDENT_GUIDE.md](docs/INSTRUCTOR_AND_STUDENT_GUIDE.md) for a three-session graduate seminar syllabus and the in-app **Reader's guide** for plain-language interpretation.

### 5. Run a Headless Batch Sweep (`polemos_sweep`)

```powershell
cargo run -p sim-analytics --bin polemos_sweep -- --matrix path\to\experiment_matrix.json --out out\sweep_results
```

Writes per-case `.csv`, `.parquet`, `.tex`, and `.md` exports, `matrix_summary.csv`, and `SHA256SUMS.txt`. Matrices containing `LOCAL_IMPORT` or `NON_COMMERCIAL_RESTRICTED` markers are rejected.

### 6. Optional Local Academic Datasets (`Tier L`)

Place personally or institutionally licensed CSVs (e.g., COW `NMC v7.0`, SIPRI Military Expenditure, ATOP `v5.1`) inside git-ignored `data/local/`. They are never committed to git or bundled in exports. See [docs/PERMISSION_REQUEST_TEMPLATES.md](docs/PERMISSION_REQUEST_TEMPLATES.md) for owner-dispatched inquiry templates.

---

## Verification Checks (`P-9` Gates)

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

### What the Data Gates Catch vs. Miss

- **Caught:** `data/local/` leaks in git, SHA-256 drift between `data/bundled/*.json` and `manifest.json`, prohibited WMD strings, Ring boundary violations, `HashMap`/`HashSet` use, schema-invalid C-BML orders, and (via `check-provenance-integrity.mjs`) any non-`MODEL_PRIOR` bundled claim lacking a pinned raw upstream snapshot hash distinct from generated output hashes, plus mislabeled external IDs or citations in `flashpoint_dyads.json`.
- **Previously missed:** `check-license-leaks.mjs` verified hash parity and license markers, not whether cited sources backed stored values. Formula-derived equipment counts, constant-ratio 2021 backcasts, and synthetic `x1.01`/`x0.99` `competing_estimates` passed `[LICENSE-GATE PASS]` before `D-048` downgraded all unverified values to `MODEL_PRIOR`, removed the synthetic `competing_estimates`, and added Gate 10. The first version of Gate 10 also skipped `ucdp_dyad_summary.json` (24 hand-written scenario dyads under a UCDP ID and citation), fixed in `D-049` by renaming it to `flashpoint_dyads.json` under `SRC-POLEMOS-SCENARIO-HINTS`, checking it in Gate 10, and replacing the export footer's `side members + 15` heuristic with a hash-verified count of the run's own `MODEL_PRIOR` inputs.
- **Known limit today:** Gate 10 proves that a pinned raw file exists and matches its hash, not that the file contains the claimed value at its locator. No bundled value should leave `MODEL_PRIOR` until that value-level check is built (`D-049` item 6).

---

## Further Documentation

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): 4-ring inward dependency architecture, module map, sequence diagram, and six-persona safeguards.
- [docs/ACADEMIC_METHODOLOGY.md](docs/ACADEMIC_METHODOLOGY.md): epistemological stance, deterrence/RDM methods, citation catalogue checks (Sections 8 to 9), and `D-048` audit corrections (Section 11).
- [docs/INSTRUCTOR_AND_STUDENT_GUIDE.md](docs/INSTRUCTOR_AND_STUDENT_GUIDE.md): three-session graduate seminar guide and label mappings.
- [docs/VALIDATION_LEDGER.md](docs/VALIDATION_LEDGER.md): re-runnable checkpoints across phases and open observations.
- [memory/DECISION_LOG.md](memory/DECISION_LOG.md): append-only ADR-style decision record.

---

## Open Work Before Any Public Release

1. Replace the `BASE_SEED_COMMIT = "60b09c1"` `git show` dependency in [tools/generate-global-bundled-data.mjs](tools/generate-global-bundled-data.mjs) before exporting a history-stripped snapshot repository.
2. Ingest real World Bank WDI `SP.POP.TOTL` and `NY.GDP.MKTP.CD` snapshots (keeping `MS.MIL.*` excluded per `D-023`) with pinned raw files under `data/`. Extend the provenance gate first so it looks each value up in the pinned file at its locator (`D-049` item 6).
3. Add a real LLM adapter implementing `ConstrainedC2Agent` with recorded proposed-vs-rejected order tallies by invariant.
4. Decide whether to fix `compute_world_sha256` coverage, `rng_tick` aliasing, and pure-Rust `libm` trig for cross-platform bit-identity.
5. Select a public license (currently `LicenseRef-Polemos-Proprietary` with no `LICENSE` file).
6. Run empirical validation against at least one real historical case using verified data before making substantive security-studies claims.
