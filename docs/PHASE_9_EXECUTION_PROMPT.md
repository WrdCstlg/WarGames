# Execution Prompt: Polemos Phase 9, Global Coalition Wargaming on Open-Source Force Data

```
Status:       ACTIVE (Owner-approved 2026-11-12; SHA-256 recorded in D-015).
Drafted:      2026-11-12, from the owner request quoted in section 1.
Repository:   c:\AI Projects\WarGames (Project Polemos), branch main, HEAD ba2802b at drafting.
Local codes:  tasks GW-T00..GW-T08; stop codes GWS-1..GWS-10 (section 10); owner decisions OD-1..OD-7.
              Bare S-n means the global core; SL-n means AGENTS.md. Cite both on a joint halt,
              e.g. STOP (GWS-2 / SL-15).
Decision IDs: append to memory/DECISION_LOG.md with the next free D-xxx.
```

---

## 0. Before you act (G-MEMORY-FIRST)

Read these, then name them in your first reply: `AGENTS.md`, `memory/DECISION_LOG.md` (D-001 to D-014),
`memory/PROGRESS_LOG.md`, `docs/ARCHITECTURE.md`, `docs/VALIDATION_LEDGER.md`, `.polemos-ops/state.json`,
`.quality/thresholds.json`, `.github/workflows/ci.yml`. If the AGENTS.md rules are not in your context,
read the file yourself.

Items marked `UNVERIFIED` in sections 4 and 6 stay UNVERIFIED until you fetch the source yourself and
record the retrieval date. Do not build on them without saying so in the same sentence (S-11).

## 1. Owner intent and north star

Owner request, verbatim (2026-11-12):

> "This is a good start. I want to be able to use official militaries of governments inclduing their
> known assets and capabilities available via OINST. I want to be able to select any country or
> combination of countries to conduct war games. I want this solution to be used by graudate students
> at top schools. Use sources such as the ones below: Global Firepower - 2026 World Military Strength
> Rankings (https://www.globalfirepower.com/). Also include The Correlates of War Project
> (https://correlatesofwar.org/) and review publications from RAND to find what is relevant and useful."

**R-ADJACENCY line for every plan, PR and report in this phase:** Phase 9 extends the P-1 north star
from four hand-seeded theaters to any recognized state or coalition, with forces built from cited
open-source data, so graduate students can run reproducible, auditable conventional wargames.

## 2. Users and what they must be able to do

| Persona | Background | Needs |
|---|---|---|
| Security studies / IR graduate student | Strong on literature, little code | Point-and-click coalition setup, a source for every number, plain-language method notes, exportable figures and citations |
| Operations research / quantitative student | R, Python or Stata | Monte Carlo control, parameter overrides, CSV and Parquet export, fixed seeds |
| Instructor | Runs a seminar or classroom game | White Cell control, team roles under fog of war, injects, after-action report |

Use cases (acceptance tests in section 8):

- **UC-1 Static balance.** Compare two or more countries or coalitions on open indicators (personnel,
  expenditure, CINC, an editable composite index), with every value traceable to its source.
- **UC-2 Coalition campaign.** Choose any countries for Side A, any for Side B and optional neutrals,
  pick a theater, commit a share of each member's forces, and run a deterministic campaign plus a
  Monte Carlo sweep.
- **UC-3 Sensitivity.** Vary inventories, readiness, Pk and commitment within stated ranges and see
  which assumptions move the outcome most.
- **UC-4 Classroom game.** The instructor sets up a scenario, teams play under fog of war, and the
  system exports an after-action report.
- **UC-5 Replication.** Export a package that lets another student reproduce the run bit-for-bit
  when they hold the same source files.

## 3. Guardrails (non-negotiable)

1. **Conventional only.** D-014 `NoWmdInvariant` stays as is. No nuclear, chemical, biological or
   radiological weapon, and no strategic delivery system (ICBM, SLBM, SSBN), becomes playable.
   Per owner override on OD-4 (`D-019`), strategic nuclear deterrence is modeled as an analytical and
   conventional war-termination factor (a nuclear-armed country will not simply accept conventional
   defeat when a conflict crosses its existential threat threshold, triggering an escalation-shadow
   standoff regime rather than conventional capitulation), while zero WMD weapons are playable.
   Nuclear-powered but conventionally armed platforms (SSN, CVN) are allowed by class code without
   prohibited WMD substrings.
2. **Published open sources only.** Never ingest material marked or suspected classified, CUI, FOUO or
   export-controlled (ITAR/EAR). Stop on contact (GWS-3).
3. **Licences are binding.** Never scrape a site that blocks automated access or whose terms forbid
   reproduction. Restricted data never enters git, test fixtures, release bundles, container images,
   logs, telemetry or replication packages.
4. **Aggregate level.** Model national inventories and formations. Build nothing that ranks real-world
   infrastructure for attack, generates target lists, or stores data about individual people.
5. **Exploratory, not predictive.** Every result screen and export states its assumptions and shows
   outcome distributions, never a single "who wins" verdict.
6. **Fog of war (SL-13) unchanged.** Pre-war open-source estimates for every country are public and
   visible to all roles. Deployed positions and ground truth stay White-Cell-only.
7. **Determinism (D-002) unchanged.** Data reaches Ring 1 only as a frozen, canonically sorted,
   SHA-256-hashed snapshot built in Ring 2.

## 4. Data architecture: three tiers

- **Tier B, bundled (redistributable):** CIA World Factbook final edition (`PUBLIC_DOMAIN`), Natural
  Earth (`PUBLIC_DOMAIN`), UCDP (`CC_BY`), World Bank WDI `SP.POP.TOTL` & `NY.GDP.MKTP.CD` (`CC_BY`),
  and cited Polemos conventional platform/assumption catalog. Stored under `data/bundled/` with a manifest.
- **Tier L, local import (user supplies file):** COW, SIPRI, ATOP, GFP (only with permission), and
  IISS (institutional). Stored under `data/local/` (git-ignored). Exports carry only dataset ID,
  version, SHA-256, license, and official download instructions.
- **Tier A, analyst-authored:** CSV/JSON/UI inventories where every value is a `SourcedValue` with
  `value`, `low`, `high`, `source_id`, `locator`, `retrieved_on`, `confidence`, and `tier`.

## 5. Task sequence (`GW-T00`..`GW-T08`)

- `GW-T00`: Spike (`spike/osint-sources`, `docs/DATA_SOURCES.md`, unmerged).
- `GW-T01`: Ring 0 JSON Schemas (`sourced_value`, `country_profile`, `force_inventory`,
  `coalition_scenario`, `data_manifest`) + triple-engine SQL `0002_*` (`chk_redistribution_gate`).
- `GW-T02`: Ring 1A `ValidatedCoalition`, `ValidatedForcePackage` (largest-remainder conservation),
  `proptest`, and `SSN` passes / `SSBN` rejected `NoWmdInvariant` verification.
- `GW-T03`: Ring 2 `crates/data-ingest` Tier B & Tier L importers, canonical SHA-256 snapshot,
  `data/bundled/**`, and `.gitignore` `data/local/` guard.
- `GW-T04`: Ring 2 `crates/sim-analytics` CINC, Open Composite Index, Boulding LSG distance decay,
  Existential Deterrence & Will-to-Fight evaluation (`D-019`), RDM regret matrix, sensitivity/tornado,
  and CSV/Parquet DuckDB `COPY` export.
- `GW-T05a`: Ring 3 `BP` move of `theater_catalog.rs` and `weapons_catalog.rs` to provenance-tracked
  records (`LEGACY_UNSOURCED`), preserving identical tests and ECS state SHA-256.
- `GW-T05b`: Ring 3 `BC` `cloud-gateway` coalition/country/source/RFLEX endpoints, `OBS-1`/`OBS-2`
  calibration (`D-024`), multi-country coalition theaters, and byte-level `SL-13` Fog-of-War preservation.
- `GW-T06`: Ring 3 `packages/ui-client` route-level code-split (`<= 250,000 B` initial JS), Coalition
  Builder, Source Drawer, Nuclear Deterrence & Existential Threshold Panel (`D-019`), Assumption Ledger,
  Compare View, Instructor RFLEX/AAR controls, and WCAG 2.1 AA accessibility.
- `GW-T07`: Replication package endpoint (`GET /api/v1/runs/{run_id}/replication-package`), zero Tier L
  byte-leak verification, historical `as_of_year` backcast support, and seminar/methodology documentation.
- `GW-T08`: Final QA gates, new license-leak gate (`R-MUTATION-PROOF`), `SE-3` diagrams in
  `docs/ARCHITECTURE.md`, Persona 6 validation ledger (`D-022`), tightened `.quality/thresholds.json`,
  and clean-tree lock.
