# Project Polemos

Polemos is a wargaming sandbox. You pick countries, put them on two sides, run a conventional campaign many times over, and watch how the results shift when you change what you assumed going in.

I built it for two reasons:

- **Teaching and research.** A wargame earns its place in a security-studies seminar when it shows how much the outcome depends on the assumptions. Polemos keeps every assumption in view and easy to change.
- **Engineering practice.** I wanted a system where nothing can change the simulation until it has passed a set of mechanical checks, no matter who or what wrote the order.

> **Read this before you use any output.** Polemos is an experiment, not a forecasting tool. The numbers it ships with are placeholders that have not been checked against real sources. The app labels them `MODEL_PRIOR`, low confidence. No run has been compared with a real campaign. Please do not quote its results as predictions or as military-balance data.
>
> It is a non-commercial project and it is not open source yet. The code is marked proprietary in [Cargo.toml](Cargo.toml) and there is no `LICENSE` file. Choosing a licence is on the list at the bottom.

---

## Why it is built this way

### For the classroom and for research

The approach comes from exploratory modelling as practised at RAND (Davis; Dewar; Lempert, Popper and Bankes). The idea is to explore many plausible futures and learn which assumptions matter, instead of predicting one outcome. Full references are in [docs/ACADEMIC_METHODOLOGY.md](docs/ACADEMIC_METHODOLOGY.md), section 7.

- **Every number says where it came from.** Each input is stored with its value, a low and a high bound, its source, where in the source to find it, the date it was retrieved, a confidence level and a tier. When two sources disagree, Polemos never averages them quietly. The most trusted tier wins, in this order from least to most trusted: model prior, bundled, analyst-entered, local import, institutional import. If you switch modes, it runs across the whole range the sources span instead.
- **You get a spread, not a winner.** A sweep reports how often each outcome occurred across runs, with 95% Wilson confidence ranges, and low, middle and high loss estimates (P10, P50, P90). It shows which single inputs move the result most, as a tornado chart. It also compares courses of action by their worst-case regret across four futures: baseline, low readiness, adversary surge and acute escalation. That last part is a simplified take on Lempert's Robust Decision Making.
- **Conventional forces only.** Nuclear, chemical, biological and radiological weapons cannot be played, and neither can strategic delivery systems. The validation layer refuses anything that names one. Nuclear deterrence appears in exactly one place: an editable threshold on each country. When a run crosses it, the result is recorded as a deterrence standoff instead of a win or a loss. It is there to show that the way a conventional war ends is not only a matter of attrition. That rule is my own modelling assumption. It has not been checked against any published study.
- **Built for a seminar room.** People join as a cell, not under their own name: White for the instructor or adjudicator, Blue and Red for the two sides, Green for neutrals and observers. Nothing about a student is stored anywhere. No names, emails, IDs or grades, in the databases, the logs or the exports.
- **Licensed data stays on your machine.** Several standard academic datasets (COW, SIPRI, ATOP, IISS) come with non-commercial or restricted terms. Those go in `data/local/`, which git ignores. Database constraints and an automated check keep them out of the repository and out of any exported replication package.

### For the engineering

- **Orders have to pass checks before they count.** An order arrives as JSON. Before it can change anything, a validation crate checks it against a JSON Schema, the conventional-only rule and the conservation rules. If it passes, the crate hands back a token such as `ValidatedOrder`, and the simulation core only accepts changes that come with one. The token's fields are private, so no other code can forge it. When a force is split across fronts or echelons, equipment is divided by Hamilton's largest-remainder method, so no vehicle or ship is created, lost or cut in half.
- **Same seed, same result.** The core is written so a run can be repeated exactly. It uses no hash maps with unpredictable ordering (the linter bans `HashMap` and `HashSet`), no clock and no random IDs. Random-number streams are derived from the seed, the tick, the subsystem and the entity. This holds on one platform. It is not yet guaranteed across operating systems; see the limits below.
- **Fog of war is enforced by the server.** The gateway strips the other side's ground truth out of what a Blue or Red player receives. Enemy units appear under track IDs that are different for each observer, so they cannot be matched back to the real units. Only White Cell can download a replication package. Anyone else gets a 403.
- **Sources get checked, not taken on trust.** This one came out of a mistake. An early gate confirmed that the data files matched their recorded hashes and carried the right licence labels. It could not tell whether a cited source really contained the number next to it. An audit then found values that looked sourced and were not: equipment counts worked out by formula, 2021 figures made by scaling the 2025 ones, and "competing estimates" that were the same number multiplied by 1.01 and 0.99. Every unverified value was relabelled as a model prior, the fake competing estimates were deleted, and a new check now fails if any value claims an outside source without a pinned copy of that source in the repository.

---

## What works today

- **The command center**, a React app in the browser. Choose countries and coalitions, compare forces side by side, and open a drawer that shows where each number comes from. Play a scenario on a live map from H-hour, stepping by 30 seconds, 5 minutes or 30 minutes, or letting it run, over horizons from H+2 hours to D+30. There is a course-of-action comparison, a staff brief, a plain-language reader's guide and CSV export.
- **A desktop app and a gateway.** The same interface runs as a Tauri v2 desktop app with a local gateway process beside it. The gateway is an Axum REST and WebSocket server that you can also run on its own or in Docker.
- **The simulation.** Movement on the WGS-84 ellipsoid at several scales, salvo exchanges after Hughes, Lanchester attrition integrated with RK4, a simplified four-phase campaign run as a Monte Carlo, resupply pulses, and SHA-256 snapshots of the state.
- **Data to run offline.** 171 countries at two points in time (2021 and 2025), 20 classes of equipment, and 24 hand-written scenario pairings.
- **Exports.** CSV, Parquet, LaTeX tables and Markdown, filtered by role. Each export from the gateway says how many of that run's inputs were model priors. If the stored data has changed since the run, the export refuses with an HTTP 409 instead of printing a count it cannot back up. There is also a command-line tool, `polemos_sweep`, for running a batch of scenarios without the interface. Its footer still estimates that count instead of counting it.

## Where it falls short

These are the limits I know about.

- **The bundled numbers are placeholders.** Every numeric value in `data/bundled/` is a model prior with low confidence. Some were produced by formula, the 2021 set is the 2025 set scaled by constants, and none has been verified against a source. The 24 scenario pairings are hand-written as well. An earlier version shipped them under a UCDP file name and citation. That was wrong and has been corrected.
- **No LLM is connected.** The interface where an AI-written order would be validated exists (`ConstrainedC2Agent` in [crates/sim-ai-c2](crates/sim-ai-c2/src/lib.rs)), but both planners behind it today are deterministic. Tests that mention `LLM-AGENT` feed it hand-written JSON.
- **Checked by tests, not proven.** The order gates are enforced by Rust's visibility rules, lints, unit and integration tests, and property-based fuzzing. Nothing here uses an SMT solver or a theorem prover.
- **Repeatable on one platform only.** The geodesy and analytics code use the standard library for trigonometry, `powf` and `exp`, not a pinned pure-Rust math library. So identical results across operating systems, or in WebAssembly, are unverified. Two smaller gaps: the world-state hash leaves out the master seed, pending salvos, weapon profiles and the destroyed-hull total, and the salvo code derives the same random-stream index for tick 0, sub-step 1 as for tick 1, sub-step 0.
- **Roles are on the honour system.** A client picks its own role with a `?role=` parameter and nothing authenticates it. That suits a cooperative seminar. It is not security. Country reference data (`/api/v1/countries`) is open to every role on purpose, since it is pre-war public information.
- **No browser tests in CI.** The interface logic is tested as plain TypeScript under Node. Nothing clicks through the real interface automatically yet.
- **Never compared with history.** No run has been benchmarked against a real campaign using verified data. Read every output as "what this model says, given these inputs".

---

## Running it

### What you need

- **Rust**, the toolchain named in [rust-toolchain.toml](rust-toolchain.toml) (`rust-version = "1.90"` in [Cargo.toml](Cargo.toml)), with `rustfmt`, `clippy` and the `wasm32-unknown-unknown` target if you want to run every check.
- **Node.js 22 or later** and **pnpm 12** (`packageManager: pnpm@12.18.0`).
- **Docker**, only if you want the Compose stack with PostgreSQL, PostGIS and TimescaleDB.

### 1. Install the frontend dependencies

```powershell
pnpm install --frozen-lockfile
```

### 2. Run it locally: gateway plus web interface

The gateway binary listens on `127.0.0.1:8080` by default, but the interface expects it on `http://127.0.0.1:18088`, which is what Docker Compose uses. Set `POLEMOS_GATEWAY_BIND` so the two agree.

Terminal 1, the gateway:

```powershell
$env:POLEMOS_GATEWAY_BIND = "127.0.0.1:18088"
cargo run -p cloud-gateway
```

Terminal 2, the interface on `http://127.0.0.1:1420`:

```powershell
pnpm --filter @polemos/ui-client dev
```

On bash or zsh, replace the environment line with `POLEMOS_GATEWAY_BIND=127.0.0.1:18088 cargo run -p cloud-gateway`.

### 3. Or run it with Docker Compose

```powershell
Copy-Item .env.example .env
docker compose -f docker-compose.dev.yml up -d
```

This brings up `postgres-timescale` on `127.0.0.1:15432` and `cloud-gateway` on `127.0.0.1:18088`. Check `http://127.0.0.1:18088/healthz` to see that it is alive.

### 4. A typical seminar or research session

1. Open `http://127.0.0.1:1420` and choose a cell. White Cell sees everything and controls the game. Blue Cell and Red Cell play under fog of war. Green Cell observes.
2. Pick the countries on each side. Open **Data sources** to see the tier of every number (model prior, or any analyst or local data you have loaded), its uncertainty bounds, and which source wins when several disagree.
3. Choose a horizon (H+2h through D+30) and a step size (30s, 5m, 30m or Auto), then run it live or fast-forward.
4. Look at the spread of outcomes, what drives them, and the regret of each Side A course of action. Or **Pin baseline** and **Compare COA** against a second run.
5. Export the staff brief or CSV. Structured tables come from `GET /api/v1/runs/:run_id/export?role=WhiteCellAdjudicator&format=csv|parquet|latex|markdown`. White Cell can also export a replication package.
6. [docs/INSTRUCTOR_AND_STUDENT_GUIDE.md](docs/INSTRUCTOR_AND_STUDENT_GUIDE.md) has a three-session graduate seminar plan. The in-app **Reader's guide** explains how to read the results in plain language.

### 5. Run a batch without the interface

```powershell
cargo run -p sim-analytics --bin polemos_sweep -- --matrix path\to\experiment_matrix.json --out out\sweep_results
```

For each case it writes `.csv`, `.parquet`, `.tex` and `.md` files, plus `matrix_summary.csv` and `SHA256SUMS.txt`. It rejects a matrix that contains `LOCAL_IMPORT` or `NON_COMMERCIAL_RESTRICTED` markers.

### 6. Using your own licensed datasets

If you hold a personal or institutional licence for a dataset (for example COW `NMC v7.0`, SIPRI Military Expenditure or ATOP `v5.1`), put the CSV in `data/local/`. Git ignores that folder, and nothing in it is committed or included in an export. [docs/PERMISSION_REQUEST_TEMPLATES.md](docs/PERMISSION_REQUEST_TEMPLATES.md) has letter templates for asking a data owner for permission.

---

## The checks

A change counts as done only when all of these pass. Inside the project this list is called the `P-9` gates.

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
node tools/check-cargo-deny.mjs
```

In order: the first two check the TypeScript module boundaries and types. The next three are Rust formatting, lints, and a build of the inner crates for WebAssembly, which shows they do not depend on an operating system. Then the whole test suite. `check-ratchets` holds file sizes, bundle size and the test count to limits that only tighten. The three `test-` scripts exercise the interface and research-workflow logic without a browser. Next are the licence check and the provenance check. The final command (Gate 11) requires Docker running and executes `cargo-deny` inside the pinned Linux container image matching hosted CI against a clean `git archive` export.

### What the checks catch, and what they miss

- **They catch:** restricted data that has slipped into git, a bundled file that no longer matches its recorded hash, banned weapon identifiers, a module importing from a ring it should not, `HashMap` or `HashSet` in the core, orders that do not fit the schema, any bundled value that claims an outside source without a pinned copy of it, outside dataset IDs or citations on the hand-written scenario file, and (when Docker is running for Gate 11) unapproved crate licences, wildcard path dependencies, yanked crates, and known Rust advisories matching `deny.toml`.
- **They missed, until an audit:** everything in "Sources get checked, not taken on trust" above. The first version of the provenance check also skipped the scenario file, and gateway export footers used to guess the number of model priors as "members plus 15". Both are fixed.
- **They still miss:** the provenance check confirms that a pinned source file exists and matches its hash. It does not yet open that file and find the number in it. Until it does, no bundled value leaves the model-prior label. Its output today: 15,986 model priors and 0 values backed by a pinned source. Also, `gitleaks` and `osv-scanner` have no local `P-9` gate and run on hosted CI only.

---

## What is in the repository

The code is arranged in four rings. An inner ring never imports from an outer one, and a test enforces that.

```text
packages/
  schemas/          Ring 0: message formats (FlatBuffers), JSON Schemas, the sourced-value types, SQL tables
  symbology-msdl/   Ring 3: MIL-STD-2525E symbol code validator and SVG renderer
  ui-client/        Ring 3: the React command center, reader's guide, map overlays, staff brief
crates/
  sim-geodesy/      Ring 0: WGS-84 ellipsoid maths (Vincenty direct and inverse, Bowring inversion)
  sim-invariants/   Ring 1A: the order checks and the sealed tokens they hand out
  sim-core/         Ring 1B: the simulation state, seeded random streams, movement, salvo and Lanchester combat
  data-ingest/      Ring 2: SQLite and DuckDB stores, frozen data snapshots, importers for local datasets
  sim-compute-gpu/  Ring 2: a CPU reference line-of-sight engine and the shader contract for a GPU version
  sim-ai-c2/        Ring 2: the planner interface and two deterministic doctrine planners
  sim-analytics/    Ring 2: campaign Monte Carlo, regret and sensitivity analysis, exports, polemos_sweep
services/
  cloud-gateway/    Ring 3: the REST and WebSocket gateway, the fog-of-war filter, Docker image
apps/
  desktop-tauri/    Ring 3: the Tauri v2 desktop shell
data/bundled/       The data files that ship with the project, and their manifest (data/local/ is git-ignored)
docs/               Architecture, methodology and citation checks, instructor guide, validation ledger
memory/             The decision log and progress checkpoints, both append-only
tools/              The check scripts listed above, the data generator, and an operations dashboard
```

---

## Further reading

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): the four rings, a module map and a sequence diagram.
- [docs/ACADEMIC_METHODOLOGY.md](docs/ACADEMIC_METHODOLOGY.md): the modelling stance, the deterrence and regret methods, the references, and the corrections made after each citation and data audit.
- [docs/INSTRUCTOR_AND_STUDENT_GUIDE.md](docs/INSTRUCTOR_AND_STUDENT_GUIDE.md): a three-session graduate seminar guide and what each label in the interface means.
- [docs/VALIDATION_LEDGER.md](docs/VALIDATION_LEDGER.md): checkpoints you can re-run for each phase of work, and the open observations.
- [memory/DECISION_LOG.md](memory/DECISION_LOG.md): every design decision, what was rejected, and who approved it. Nothing in it is ever edited after the fact.

---

## Open Work Before Any Public Release

1. Stop the data generator ([tools/generate-global-bundled-data.mjs](tools/generate-global-bundled-data.mjs)) from reading its seed data out of an old git commit (`60b09c1`). A public copy of the repository without its history would not have that commit.
2. Bring in real World Bank population and GDP figures (`SP.POP.TOTL` and `NY.GDP.MKTP.CD`), with a pinned copy of the World Bank's response kept under `data/`. Before that, teach the provenance check to find each number in the pinned file. The World Bank's military series (`MS.MIL.*`) stay out, because their terms belong to third parties.
3. Connect a real LLM behind `ConstrainedC2Agent` and record how many of its proposed orders are rejected, and by which rule.
4. Decide whether to close the repeatability gaps: full coverage in the world-state hash, the random-stream overlap in the salvo code, and pure-Rust math for identical results on every platform.
5. Choose a licence. Today the code is marked `LicenseRef-Polemos-Proprietary` and has no `LICENSE` file.
6. Validate against at least one real historical case, using verified data, before making any substantive claim about security studies.
