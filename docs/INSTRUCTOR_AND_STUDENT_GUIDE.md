# Polemos Graduate Seminar -- Instructor & Student Guide

**Target Audience:** Security Studies, International Relations, Defense Operations Research, and Public Policy graduate seminars.
**Privacy & Ethics Boundary (`D-021` / `GWS-9`):** Polemos uses ephemeral, anonymous team role tokens (`WhiteCellAdjudicator`, `BlueCommand`, `RedCommand`, `GreenNeutral`). Zero student names, emails, institutional IDs, or grades are ever stored in SQLite, DuckDB, logs, or exported packages.

---

## 1. Quick Start (Local Workstation or Classroom Projector)

1. Start the local backend gateway (`http://127.0.0.1:18088`):
   ```powershell
   cargo run -p cloud-gateway
   ```
2. Start the React 19 C4ISR & Coalition Lab UI (`http://127.0.0.1:1420`):
   ```powershell
   pnpm --filter @polemos/ui-client dev
   ```
3. Switch between primary workspaces in the top header:
   - **`[1] GLOBAL COALITION & DETERRENCE LAB`**: Multi-country coalition setup, cited OSINT inspection, `D-019` nuclear deterrence shadow, Monte Carlo sweeps, tornado sensitivity, Lempert `RDM` regret tables, White-Cell `RFLEX` adjudication, and bit-exact replication (`UC-1`..`UC-5`).
   - **`[2] JOINT TACTICAL MAP COP`**: Real-time Web Mercator / WGS-84 geographic map with MIL-STD-2525E symbology, sensor Fog-of-War (`SL-13`), and conventional C-BML maneuver/salvo orders.

---

## 2. Optional Local Academic Dataset Setup (`Tier L`, `data/local/`)

Polemos ships out-of-the-box with **bundled baseline profiles (`data/bundled/`, 171 sovereign entries, `2025` + `2021` vintages)**. **Important (`D-048`):** all bundled numeric values are currently tagged `MODEL_PRIOR` (`Low` confidence, `SRC-POLEMOS-MODEL-PRIOR`) because they are not yet verified against pinned raw upstream snapshots (see Section 7). Instructors or quantitative students who hold personal/institutional research copies of non-redistributable datasets may place CSVs in git-ignored `data/local/` (never commit them to git; see `docs/DATA_SOURCES.md`):
- **Correlates of War (`COW NMC v7.0`):** Download from `https://correlatesofwar.org/data-sets/national-material-capabilities/` (`stateabb,ccode,year,milex,milper,irst,pec,tpop,upop,cinc`).
- **SIPRI Military Expenditure Database:** Download from `https://www.sipri.org/databases/milex`.
- **ATOP v5.1 Alliances:** Download from `http://www.atopdata.org/`.

---

## 3. Three-Session Graduate Seminar Syllabus (`RAND WR-1179` Model-Game-Model Cycle)

Following the RAND **Model-Game-Model (`MGM`)** pedagogy (`WR-1179`) and Elizabeth Bartels' four policy-game design archetypes (`RAND RGSD-437`), a complete module spans three 90-minute seminar sessions:

### Session 1 (Pre-Game Modeling): Static Balance Critique & Assumption Surfacing (`UC-1`, `UC-5`)
- **Archetype:** `SystemExploration`.
- **Lab Exercise:**
  1. Open `BALANCE (UC-1)` in the right panel and compare `USA + POL + LTU` vs `RUS + BLR` (or `USA + JPN + TWN` vs `CHN`).
  2. Adjust the six `OpenIndexWeights` sliders (`GDP`, `Personnel`, `MilEx`, `Readiness`) and observe how rank orderings shift compared with COW CINC shares and Tellis (`MR-1110`) three-realm scores (`Resources`, `Performance`, `Military`).
  3. Switch to `COUNTRY OSINT` and click any number to open the `OSINT PROVENANCE RECORD` modal (`GWS-5`). Discuss why `c2_readiness_index` has wider uncertainty bounds than `population`.
  4. Switch the vintage selector from `2025` to `2021 Historical Backcast (RAND RR-A2031-1)` and compare paper tank/artillery totals against qualitative readiness factors.

### Session 2 (Interactive Classroom Wargame): Coalition Crisis Under Fog of War & Deterrence Shadow (`UC-2`, `UC-4`)
- **Archetype:** `AlternativeConditions` or `Innovation`.
- **Team Roles (`D-021`):**
  - **Instructor (`WhiteCellAdjudicator`):** Sees full ground truth in `JOINT TACTICAL MAP COP` and holds exclusive permission to log `RFLEX` semi-rigid overrides (`SIDE_A_READINESS`, `SIDE_B_READINESS`, `SIDE_A_EXISTENTIAL_THRESHOLD`, `SIDE_B_EXISTENTIAL_THRESHOLD`).
  - **Team Blue (`BlueCommand`) & Team Red (`RedCommand`):** Receive sensor-filtered tracks only (`SL-13` byte-level Fog of War).
  - **Observers / Peer Reviewers (`GreenNeutral`):** Read-only analytical access; blocked from mutating campaigns (`HTTP 403`).
- **Exercise Flow:**
  1. Teams negotiate coalition membership, front commitment shares (`0.05..1.00`), and whether `Extended Nuclear Deterrence Umbrella` (`D-019`) applies.
  2. Run the baseline campaign (`RUN CAMPAIGN + MC`). Inspect the **`D-019` Strategic Nuclear Deterrence & Existential Non-Capitulation** table: note how pushing a nuclear-backed state past its `existential_threat_threshold` shifts outcomes from conventional victory to `ExistentialDeterrenceStandoff` (a modelling assumption of Polemos, `D-019`, not checked against any published study).
  3. Instructor injects a mid-seminar shock via `RFLEX & REPL` (for example, `SIDE_A_READINESS = 0.80` representing sealift delay, with a mandatory rationale logged to the `AssumptionLedger`), then re-runs the campaign to compare distributions.
  4. Export the seminar After-Action Report (`EXPORT SEMINAR AAR (.MD, UC-4)`).

### Session 3 (Post-Game Analysis & Replication): Sensitivity, RDM Regret & Peer Verification (`UC-3`, `UC-5`)
- **Archetype:** `Evaluation`.
- **Quantitative Assignment:**
  1. Inspect the **Parameter Sensitivity Tornado (`UC-3`)** to identify which uncertain assumption (`Committed Force`, `Readiness`, or `Salvo Pk`) drives the largest net-advantage swing.
  2. Analyze the **Lempert `RDM` Regret Matrix (`MR-1626`)** across futures `F1_Baseline`, `F2_LowReadiness`, `F3_AdversarySurge`, and `F4_AcuteEscalationShadow`. Write a 500-word policy memo explaining why `calibrated_denial` minimizes maximum regret when facing a nuclear-armed adversary.
  3. Click `EXPORT REPLICATION PACKAGE (.JSON, UC-5)` and exchange the `.json` file with a classmate. Verify via `VERIFY BIT-IDENTICAL REPLAY (SHA-256)` (or `POST /api/v1/runs/replicate`) that the reproduced ECS state SHA-256 matches on the same platform/binary (`bit_identical: true`; cross-OS/`wasm32` bit-identity is not guaranteed because `sim-geodesy` uses `std` trig without pinned `libm`, `D-048`) with zero restricted Tier L data leaked.

---

## 4. Guardrail Checklist for Student Submissions

- **Conventional Forces Only (`NoWmdInvariant`):** Any attempt to submit nuclear, chemical, biological, or radiological munitions or `ICBM`/`SLBM`/`SSBN` platforms in Tier A JSON or C-BML orders will be rejected by Ring 1A (`HTTP 422 WMD_PROHIBITED`).
- **Cite Every Override (`GWS-5`):** Any Tier A `ForceInventory` JSON override must supply valid `low <= value <= high`, `source_id`, `locator`, and ISO `retrieved_on` date.
- **Respect Academic Licenses (`GWS-2`):** Never paste raw rows from COW, SIPRI, or IISS subscription exports into shared replication JSONs or public repositories.

---

## 5. Addendum: Command Center Labels Since `D-036` (2026-11-19)

Sections 1 and 3 above were written for an earlier layout and still use its button names. They are left as written. The table maps those names to what the Command Center shows now. The in-app **Reader's guide** (header, top right) explains how to read the results, how each number is produced, the model's limits, and how to cite a run.

| Earlier name in this guide | Current label |
|---|---|
| `WhiteCellAdjudicator`, `BlueCommand`, `RedCommand`, `GreenNeutral` | White Cell (control), Blue Cell (commands Side A), Red Cell (commands Side B), Green Cell (observer) |
| `RUN CAMPAIGN + MC` | **Launch simulation** (plays the engagement on the map) or **Fast-forward to H+...** (runs the whole window and opens the commander's summary) |
| Ticks, `T+0` | H-hour clock, for example `H+1:00`; one step is five minutes |
| Monte Carlo trials, master seed | Simulation runs, replication number |
| Victory probability `100.0%` | Run counts with a 95% confidence range, for example `140 of 140 runs (95% confidence 97% to 100%)` |
| `BALANCE (UC-1)`, `COUNTRY OSINT`, `RFLEX & REPL` | **Data sources**, then the tabs Force balance, Country data, Adjudication and ledger |
| Parameter Sensitivity Tornado (`UC-3`) | **Outcome detail and courses of action**, section "Sensitivity: which assumption moves the result most" |
| Lempert `RDM` Regret Matrix | Same dialog, section "Course-of-action comparison for Side A" |
| `EXPORT SEMINAR AAR (.MD, UC-4)` | **After-action report** |
| `EXPORT REPLICATION PACKAGE (.JSON, UC-5)` | **Replication package** |
| `VERIFY BIT-IDENTICAL REPLAY (SHA-256)` | **Verify reproducibility** (reports "Reproduced exactly" or "Did not reproduce") |
| MC sweep CSV | **Results data (CSV)**: one fact per row with run counts and confidence ranges |
| Classroom injects, Tier A builder, Tier L verifier | **Injects and own data** |

For the Session 3 assignment, note two things the earlier text does not say. The course-of-action comparison ranks three stylised options for Side A only. And the citations in this guide and in `docs/ACADEMIC_METHODOLOGY.md` were checked against the publisher's catalogue on 2026-11-19 and corrected where they did not match (Sections 8 and 9 of that document list what was found and what changed). Whether each study supports the use made of it was not checked, so cite from the source itself.

## 6. Phase 20 & Phase 21 Specialist & Seminar Workflows (`D-043`, `D-045`, `RAND WR-1179` Model-Game-Model)

Phases 20 and 21 add specialist research controls inside the unified Command Center and via headless CLI tooling:

1. **Multi-Speed Live Play & Multi-Day Operational Monte Carlo Horizons (`OBS-17-5`):**
   - Use the live step selector (`30s`, `5m`, `30m`, `Auto`) in the top deck to inspect tactical salvo geometry at 30-second resolution or advance operational phases cleanly with `Auto` adaptive sub-stepping.
   - Select the analytical Monte Carlo horizon (`H+2h`, `H+12h`, `D+3`, `D+7`, `D+14`, `D+30`) in the **Parameters** panel before launching to generate coupled 4-phase loss trajectories, branch/country `P10/P50/P90` loss quantiles, FLOT envelopes, and force-ratio-driven PGM culmination estimates.

2. **Pin Baseline, Structured COA Comparison & Strict `SL-13` Role Scrubbing (`POST /api/v1/runs/compare`):**
   - In the **Summary and results** view (`CampaignEnvelopeAndCoaPanel`), click **Pin baseline** on your reference scenario run, adjust setup, launch a second run, and click **Compare COA** to inspect deltas in conventional advantage odds, `P50` side losses, `P90` escalation shadow, `P50` FLOT displacement, and Lempert minimax-regret strategy shifts.
   - Switching the cell selector (`White Cell`, `Blue Cell`, `Red Cell`, `Green Cell`) immediately clears cached `cop`, `run`, `pinnedRun`, `coaDiff`, `repVerify`, and `ledger` state before re-fetching role-filtered views (`SL-13`).
   - **Replication packages (`GET /api/v1/runs/:run_id/replication-package`) are restricted to `White Cell (control)` (`HTTP 403` for faction and observer cells, `D-045`)** so opposing orders of battle and White-Cell AARs cannot be downloaded during seminar play; distribute replication packages after the game concludes.

3. **Auditing Empirical OSINT vs Tool Model Priors (`MODEL_PRIOR`):**
   - Open **Data sources -> Country data** and filter by **All**, **Model priors**, or **Empirical** to separate empirical open-source records (`Tier B` / `Tier L`) from built-in assumptions (`MODEL_PRIOR`, `Low` confidence, Rank 0, `SRC-POLEMOS-MODEL-PRIOR`).
   - Verify snapshot integrity via **Verify reproducibility** (White Cell), which reports `snapshot_sha256_matched` alongside bit-exact ECS SHA-256 verification.

4. **Structured Tables & Headless Batch Experimentation (`polemos_sweep`):**
   - Download role-filtered tables for any completed run via `GET /api/v1/runs/:run_id/export?role=WhiteCellAdjudicator&format=csv|parquet|latex|markdown` (LaTeX emits `booktabs` tables with dynamic `MODEL_PRIOR` footnotes).
   - For seminar sensitivity matrices or replication appendices, run the headless batch CLI:
     ```powershell
     cargo run -p sim-analytics --bin polemos_sweep -- --matrix path\to\matrix.json --out out\sweep_results
     ```
     Each batch directory contains per-case `.csv`, `.parquet`, `.tex`, and `.md` artifacts, `matrix_summary.csv`, and real `SHA256SUMS.txt` digests.

## 7. Addendum: `D-048` Data-Provenance, Determinism & Scope Corrections (2026-12-22)

1. **Bundled defaults are `MODEL_PRIOR`, not verified empirical OSINT:** All numeric values in `data/bundled/countries_tier_b.json` and `data/bundled/force_inventories_seed.json` (plus `deterrence_posture` references) are now tagged `SRC-POLEMOS-MODEL-PRIOR` (`tier = "MODEL_PRIOR"`, `confidence = "Low"`), and the 118 synthetic `x1.01`/`x0.99` `competing_estimates` rows were removed. In **Data sources -> Country data**, **Model priors** therefore shows all bundled defaults until you import verified local/analyst data. Treat bundled figures as classroom scaffolding, not cited real-world statistics.
2. **Same-platform repeatability:** `Verify reproducibility` checks exact match on the same platform/binary build for the fields covered by `compute_world_sha256` (core unit state, `run_id`, `tick_index`). Cross-OS/`wasm32` bit-identity is unverified because `sim-geodesy` uses `std` `f64` trig functions without a pinned pure-Rust `libm`.
3. **No LLM adapter is wired in yet:** Automated commanders are deterministic HTN planners only.
4. **No empirical campaign validation:** Outputs have not been validated against a historical conflict using independently verified data.
