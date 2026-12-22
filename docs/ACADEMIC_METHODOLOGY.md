# Polemos Phase 9 -- Open-Source Force Data & Exploratory Wargaming Methodology

- **Posture:** Academic, Non-Commercial (`D-016`), Exploratory Modeling (`Dewar CB-399` / `Davis MR-638`), Conventional Playable Forces Only (`D-014` `NoWmdInvariant`). **Note (`D-048`):** See Section 11 for the current `MODEL_PRIOR` status of all bundled numeric values and determinism caveats; no run has been empirically validated against a historical campaign.

---

## 1. Epistemological Stance: Exploratory Modeling, Not Point Prediction

Polemos follows the RAND exploratory analysis tradition established by Paul K. Davis (*Aggregation, Disaggregation, and the 3:1 Rules in Ground Combat*, RAND `MR-638-AF/A/OSD`, 1995) and James A. Dewar (*Assumption-Based Planning* / exploratory modeling under deep uncertainty, RAND `CB-399`, 2002). Combat outcomes in coalition warfare depend on deeply uncertain operational factors -- sortie generation under suppression, C4ISR resilience, logistics interdiction, alliance cohesion, and political war-termination thresholds -- that no open-source static table can measure without error.

Accordingly, Polemos enforces two non-negotiable methodological guardrails:
1. **No Unlabeled Scalars (`GWS-5`, clarified `D-048`):** Every quantitative national or force parameter enters the simulation as a `SourcedValue` carrying `{ value, low, high, source_id, locator, retrieved_on, confidence, tier }`. As of `D-048`, **all** bundled numeric values in `data/bundled/` carry `tier = "MODEL_PRIOR"`, `confidence = "Low"`, and `source_id = "SRC-POLEMOS-MODEL-PRIOR"` because none are yet backed by a pinned raw upstream snapshot hash.
2. **Outcome Distributions, Never Single-Winner Verdicts (Guardrail 5):** Every campaign run pairs a deterministic baseline trajectory (`ChaCha8Rng`, `D-002`) with a seeded Monte Carlo sweep across triangular `[low, mode, high]` intervals, one-at-a-time sensitivity tornado charts (`UC-3`), and Robert J. Lempert's Robust Decision Making (`RDM`) minimax regret matrix (*Shaping the Next One Hundred Years*, RAND `MR-1626-RPC`, 2003, `10.7249/MR1626`).

---

## 2. Three-Tier Open-Source Force Architecture (`D-017`, `D-020`, `D-023`)

Open-source military balance research faces a structural tension: no single public dataset is simultaneously equipment-level, global, current, and redistributable under an open license. Polemos makes that gap explicit through three strictly separated provenance tiers enforced in Rust (`ProvenanceGuard`) and triple-engine SQL (`chk_license_commercial_gate`, `chk_redistribution_gate` in `0002_provenance_redistribution.sql`):

| Tier | Enum Tag | Examples | Redistribution & Storage Policy |
|---|---|---|---|
| **Tier B (`BUNDLED`)** | `BUNDLED` | Intended for redistributable public-domain / `CC BY 4.0` datasets backed by pinned raw upstream snapshots (Factbook, WDI `SP.POP.TOTL` & `NY.GDP.MKTP.CD`, Natural Earth `1:110m`, UCDP, DoD/CRS). **Current state (`D-048`):** zero bundled numeric values carry `BUNDLED` today; all are downgraded to `MODEL_PRIOR` (`Low`) until pinned raw files are ingested under `tools/check-provenance-integrity.mjs`. WDI `MS.MIL.*` series remain excluded (`D-023`). | Committed in `data/bundled/` with SHA-256 verification (`tools/check-license-leaks.mjs`) and raw-snapshot provenance gating (`tools/check-provenance-integrity.mjs`). |
| **Tier L (`LOCAL_ONLY`)** | `LOCAL_IMPORT` / `INSTITUTION_IMPORT` | Correlates of War (`COW NMC v7.0`), SIPRI Military Expenditure Database, ATOP v5.1 Alliances, IISS *The Military Balance* institutional CSV exports | Placed by the researcher in git-ignored `data/local/`. Read locally via DuckDB `read_csv_auto`. Portable replication packages record **only** the file SHA-256 digest, row count, and download instructions -- zero Tier L data rows ever enter git or exports (`GWS-2` / `SL-15`). |
| **Tier A (`ANALYST_AUTHORED`)** | `ANALYST_AUTHORED` | Graduate seminar / thesis `ForceInventory` JSON overrides and White-Cell `RFLEX` modifiers | Portable and redistributable when the analyst supplies explicit `SourcedValue` citations and uncertainty bands (`D-048`: prior seed rows labeled `ANALYST_AUTHORED` without verifiable tables were downgraded to `MODEL_PRIOR`). |

### Multi-Source Precedence Without Silent Averaging (`D-023` / `GWS-8`)
Different open sources define personnel and expenditure differently (for example, active-duty troops vs paramilitary gendarmerie, or NATO-definition defense outlays vs off-budget procurement). Polemos **never averages competing sources**. All competing `SourcedValue` entries remain inspectable in the UI provenance drawer, while simulation scalar resolution follows deterministic precedence:
`INSTITUTION_IMPORT` > `LOCAL_IMPORT` > `ANALYST_AUTHORED` > `BUNDLED` (most recent `as_of_year`), with an optional `"EnvelopeSpanningAllSources"` (`min(low)..max(high)`) uncertainty mode.

---

## 3. Static Capability Indices (`UC-1`)

1. **Correlates of War CINC (`Singer, Bremer & Stuckey 1972`):** When COW `NMC` six-indicator series (`total_pop`, `urban_pop`, `iron_steel`, `primary_energy`, `mil_personnel`, `mil_expenditure`) are present, Polemos computes each state's exact share of the system total on all six dimensions and reports their unweighted mean:
   $$\mathrm{CINC}_i = \frac{1}{6} \sum_{k=1}^{6} \frac{X_{i,k}}{\sum_{j=1}^{N} X_{j,k}}$$
   When Tier L COW tables are absent, Polemos computes a labeled 4-share Tier B macro-capability proxy (`GDP`, `Population`, `Active Personnel`, `Military Expenditure`) without mislabeling it as official COW CINC.
2. **Transparent Open Composite Index vs Commercial Rankings (`D-020`):** Commercial rankings such as Global Firepower (`GFP`, `CITE_ONLY` per `D-020`) rely on unpublished weights and count heterogeneous hulls without age, readiness, or C4ISR weighting. Polemos replaces black-box rankings with a user-weighted `OpenIndexWeights` combination (`gdp_weight`, `population_weight`, `personnel_weight`, `expenditure_weight`, `readiness_weight`, `mobilization_weight`) that updates live in `UC-1`.
3. **Tellis Three-Realm Capability Contrast (`RAND MR-1110`):** Following Ashley J. Tellis et al. (*Measuring National Power in the Postindustrial Age*, RAND `MR-1110-A`, 2000, `10.7249/MR1110`), Polemos decomposes national power into:
   - **National Resources** (economic scale & demographic base),
   - **National Performance** (mobilization capacity & C2 institutional readiness), and
   - **Military Capability** (active force structure & defense resource allocation).

---

## 4. Force Projection, Adjudication & Conservation Laws (`UC-2`)

- **Hamilton Largest-Remainder Integer Conservation (`GW-T02`):** Fractional front commitments (`committed_share` in `[0.0, 1.0]`) across all 16 `AggregateEquipmentClass` categories are partitioned into integer hulls/airframes via Hamilton's largest-remainder method so $\sum_f \text{allocated}_{i,c,f} \le \text{inventory}_{i,c}$ holds strictly with zero fractional hull creation (`P-2` #4).
- **Boulding WGS-84 Loss-of-Strength Gradient (`Boulding 1962`):** Power projection from each coalition member's capital to the theater centroid $d_{\text{km}}$ (computed via Ring 0 WGS-84 Vincenty inverse geodesy) scales effective sortie/sustainment throughput by:
  $$\mathrm{LSG}(d_{\text{km}}) = \mathrm{clamp}\!\left(e^{-\gamma \cdot (d_{\text{km}} / 1000)},\; 0.12,\; 1.00\right)$$
- **Conventional Weapons Only (`D-014` & `D-024`):** Ring 1A `NoWmdInvariant` rejects any nuclear, biological, chemical, radiological, or strategic launcher (`ICBM`, `SLBM`, `SSBN`) identifier (`HTTP 422 WMD_PROHIBITED`). Conventionally armed nuclear-powered vessels (`CLS-SSN`, `CLS-CVN`) pass by class code. Air/naval missile salvos resolve via Wayne P. Hughes' salvo equations (the calibration is a modelling assumption of Polemos; its attribution to RAND `MG-888-SRF` has not been checked against the source), while ground maneuver attrition integrates 4th-order Runge-Kutta (`RK4`) Lanchester differential equations.

---

## 5. Strategic Nuclear Deterrence & Existential-Threat War Termination (`D-019`)

While zero nuclear weapons are playable, ignoring nuclear deterrence in conventional great-power wargames produces historically and theoretically misleading war-termination dynamics. As a modelling assumption of Polemos (`D-019`) that has not been checked against any published study, Polemos models **Existential-Threat Non-Capitulation (`D-019`)**:

1. Every `CountryProfile` carries a cited `DeterrencePosture` (`IndependentDeterrent`, `ExtendedUmbrella`, or `ConventionalOnly`) and an editable `existential_threat_threshold: SourcedValue` representing the conventional force/homeland loss fraction at which leadership perceives an existential threat to regime or state survival.
2. In any campaign or Monte Carlo realization where a nuclear-backed coalition (`IndependentDeterrent`, or `ExtendedUmbrella` when enabled) suffers conventional losses exceeding `existential_threat_threshold`, **that side refuses unconditional conventional capitulation**. Instead of awarding `SideAConventionalAdvantage` or `SideBConventionalAdvantage`, adjudication shifts the outcome regime to **`ExistentialDeterrenceStandoff`** and reports `mean_escalation_shadow_index` and `p90_escalation_shadow_index`.
3. In Lempert `RDM` (`MR-1626`) evaluation, strategies that pursue maximal conventional destruction against a nuclear-backed adversary incur high regret under `F4_AcuteEscalationShadow`, illustrating why calibrated conventional denial below the adversary's existential threshold often dominates maximalist counter-offensives in minimax regret.

---

## 6. Historical Backcasting & Qualitative Lessons (`UC-5`, `RAND RR-A2031-1`)

Following Gian Gentile et al. (*Revisiting RAND's Russia Wargames After the Invasion of Ukraine: Summary and Implications* / pre-2022 force assessment lessons, RAND `RR-A2031-1`, `10.7249/RRA2031-1`), Polemos ships both a `2025` current baseline and a `2021` historical backcast snapshot (`as_of_year = 2021`, `is_backcast = true`). Comparing `2021` paper equipment counts against realized post-2022 operational performance teaches students why static bean-counting overstates combat power when `c2_readiness_index`, logistics sustainment, and `will_to_fight_breakpoint` are misestimated.

---

## 7. References

- Bartels, Elizabeth M. (2020). *Building Better Games for National Security Policy Analysis*. Santa Monica, CA: RAND Corporation, `RGSD-437`, `https://doi.org/10.7249/RGSD437`.
- Boston, Scott, Michael Johnson, Nathan Beauchamp-Mustafaga, and Yvonne K. Crane (2018). *Assessing the Conventional Force Imbalance in Europe: Implications for Countering Russian Local Superiority*. RAND Corporation, `RR-2402`, `https://doi.org/10.7249/RR2402`.
- Boulding, Kenneth E. (1962). *Conflict and Defense: A General Theory*. New York: Harper & Brothers.
- Davis, Paul K. (1995). *Aggregation, Disaggregation, and the 3:1 Rules in Ground Combat*. RAND Corporation, `MR-638-AF/A/OSD`, `https://doi.org/10.7249/MR638`.
- Dewar, James A. (2002). *Assumption-Based Planning: A Tool for Reducing Avoidable Surprises*. Cambridge University Press / RAND `CB-399`.
- Gentile, Gian, et al. (2023). *Revisiting RAND's Russia Wargames After the Invasion of Ukraine: Summary and Implications*. RAND Corporation, `RR-A2031-1`, `https://doi.org/10.7249/RRA2031-1`. Authors: Gentile, Jackson, Mueller, Barnett, Hvizda, Martin, Ochmanek, Reach and Wilson.
- Lempert, Robert J., Steven W. Popper, and Steven C. Bankes (2003). *Shaping the Next One Hundred Years: New Methods for Quantitative, Long-Term Policy Analysis*. RAND Corporation, `MR-1626-RPC`, `https://doi.org/10.7249/MR1626`.
- Mazarr, Michael J., et al. (2021). *What Deters and Why: The State of Deterrence in Korea and the Taiwan Strait*. RAND Corporation, `RR-3144-A`, `https://doi.org/10.7249/RR3144`. Authors: Mazarr, Beauchamp-Mustafaga, Heath and Eaton.
- Shlapak, David A., et al. (2009). *A Question of Balance: Political Context and Military Aspects of the China-Taiwan Dispute*. RAND Corporation, `MG-888-SRF`. Authors: Shlapak, Orletsky, Reid, Tanner and Wilson.
- Shlapak, David A., and Michael W. Johnson (2016). *Reinforcing Deterrence on NATO's Eastern Flank: Wargaming the Defense of the Baltics*. RAND Corporation, `RR-1253-A`, `https://doi.org/10.7249/RR1253`.
- Singer, J. David, Stuart Bremer, and John Stuckey (1972). "Capability Distribution, Uncertainty, and Major Power War, 1820-1965." In Bruce Russett (ed.), *Peace, War, and Numbers*, 19-48. Beverly Hills: Sage.
- Tellis, Ashley J., Janice Bially, Christopher Layne, and Melissa McPherson (2000). *Measuring National Power in the Postindustrial Age*. RAND Corporation, `MR-1110-A`, `https://doi.org/10.7249/MR1110`.

---

## 8. Citation Check (2026-11-19, `D-036`)

This section is an erratum. It does not rewrite Sections 1 to 7; it records what a check of the identifiers above found, so a reader does not cite them unchecked. Method: each RAND identifier was looked up on the publisher's catalogue page (`rand.org/pubs/...`) on 2026-11-19 through an automated page reader, and title, authors, year and report number were compared with the text above. Whether each work supports the use made of it here was **not** assessed.

| Cited above as | Publisher's catalogue entry | Status |
|---|---|---|
| Dewar, *Assumption-Based Planning*, "RAND `MR-1750`" (Sections 1, 7) | `MR-1750-AF` is Bigelow and Davis (2003), *Implications for Model Validation of Multiresolution, Multiperspective Modeling (MRMPM) and Exploratory Analysis*. Dewar (2002), *Assumption-Based Planning* (Cambridge University Press) is RAND `CB-399`. | `VERIFIED` mismatch: number belongs to another work |
| Mazarr et al. (2021), *Deterrence and Escalation Dynamics in Great-Power Conflict* or *Understanding Deterrence*, `RR-3144` (Sections 5, 7) | `RR-3144-A` is Mazarr, Beauchamp-Mustafaga, Heath and Eaton (2021), *What Deters and Why: The State of Deterrence in Korea and the Taiwan Strait*. | `VERIFIED` mismatch: title is not this report's |
| Gentile et al. (2023), *Four Problems on the Way to War* or *Analytical Lessons from Pre-Conflict Force Assessments*, `RR-A2031-1` (Sections 6, 7) | `RR-A2031-1` is Gentile, Jackson, Mueller, Barnett, Hvizda, Martin, Ochmanek, Reach and Wilson (2023), *Revisiting RAND's Russia Wargames After the Invasion of Ukraine: Summary and Implications*. | `VERIFIED` mismatch: title is not this report's |
| Davis (1995), `MR-638-OSD/A/AF` (Sections 1, 7) | `MR-638-AF/A/OSD`; catalogue title reads "3:1 Rules". | `VERIFIED` minor: suffix order |
| Shlapak et al. (2009), `MG-888-SRF`, DOI `10.7249/MG888` (Section 7) | Title, year and number match; authors are Shlapak, Orletsky, Reid, Tanner and Wilson. The catalogue page shows no DOI. | `VERIFIED` match; DOI not confirmed |
| Lempert, Popper and Bankes (2003), `MR-1626-RPC` | Matches. | `VERIFIED` |
| Tellis, Bially, Layne and McPherson (2000), `MR-1110-A` | Matches. | `VERIFIED` |
| Bartels (2020), `RGSD-437` | Matches; full title adds ": Towards a Social Scientific Approach". | `VERIFIED` |
| Boston, Johnson, Beauchamp-Mustafaga and Crane (2018), `RR-2402` | Matches. | `VERIFIED` |
| Shlapak and Johnson (2016), `RR-1253-A` | Matches. | `VERIFIED` |
| Boulding (1962); Singer, Bremer and Stuckey (1972) | Not checked against the source. | `UNVERIFIED` |
| Hughes salvo equations "calibrated per `MG-888-SRF`" (Section 4) | Not checked by this lookup. | `UNVERIFIED` |

Related finding for `docs/INSTRUCTOR_AND_STUDENT_GUIDE.md`: `TL-301-OSD` is Linick et al. (2020), *Hedgemony: A Game of Strategic Choices*. The model-game-model paradigm is the subject of `WR-1179`, Davis (2017), *Illustrating a Model-Game-Model Paradigm for Using Human Wargames in Analysis* (`VERIFIED`, same method).

Two further claims came from an automated full-text scan that was not independently confirmed and are therefore `UNVERIFIED`: that `RR-3144-A` contains no "existential threat threshold" non-capitulation rule, and that `MG-888-SRF` contains no Hughes salvo model. Until someone reads those sources, treat the Section 5 threshold rule and the Section 4 salvo calibration as modelling assumptions of Polemos, not as findings of the cited reports. The same labels appear in engine strings (`crates/sim-analytics/src/deterrence_and_rdm.rs:278,294`) and in the exported after-action report; those were left unchanged and are listed for the owner's decision.

---

## 9. Corrections Applied (2026-11-19, `D-039`)

Sections 1 to 7 (and the posture line above Section 1) were corrected in place for the mismatches recorded in Section 8. Section 8 is kept exactly as written, as the record of what the text said before, with one exception to how it should be read: its closing sentence says the engine strings and the after-action report were left unchanged, and that is superseded. They were corrected on the same date (`D-039`), together with the bundled data, `docs/INSTRUCTOR_AND_STUDENT_GUIDE.md` and `docs/ARCHITECTURE.md`. The table below lists the changes to this document only. Boulding (1962), Singer, Bremer and Stuckey (1972), the Hughes salvo model and `RR-2341-A` (named in the bundled country notes) remain unchecked, and no check so far has asked whether any cited work supports the use made of it here.

| Section | Was | Now |
|---|---|---|
| Posture line (above Section 1) | `Dewar MR-1750` | `Dewar CB-399` |
| 1 | Davis (1995): title "3:1 Rule", `MR-638-OSD/A/AF` | Title "3:1 Rules", `MR-638-AF/A/OSD` |
| 1 | Dewar (2002), *Assumption-Based Planning*: RAND `MR-1750` | RAND `CB-399` |
| 4 | Hughes salvo equations: "(RAND `MG-888-SRF` calibration)" | The calibration is stated as a modelling assumption of Polemos; its attribution to `MG-888-SRF` has not been checked against the source |
| 5 | Existential-Threat Non-Capitulation introduced with "Following Michael J. Mazarr et al. (*Understanding Deterrence*, RAND `RR-3144-A` / deterrence & escalation dynamics, `10.7249/RR3144`)" | The rule is stated as a modelling assumption of Polemos (`D-019`) that has not been checked against any published study; no work is cited for it |
| 6 | Gentile et al., `RR-A2031-1`: title *Four Problems on the Way to War* | Title *Revisiting RAND's Russia Wargames After the Invasion of Ukraine: Summary and Implications* |
| 7 | Davis (1995): title "3:1 Rule", `MR-638-OSD/A/AF` | Title "3:1 Rules", `MR-638-AF/A/OSD` |
| 7 | Dewar (2002): "Cambridge / RAND `MR-1750`" | "Cambridge University Press / RAND `CB-399`" |
| 7 | Gentile et al. (2023), `RR-A2031-1`: title *Analytical Lessons from Pre-Conflict Force Assessments* | Title *Revisiting RAND's Russia Wargames After the Invasion of Ukraine: Summary and Implications*; full author list added: Gentile, Jackson, Mueller, Barnett, Hvizda, Martin, Ochmanek, Reach and Wilson |
| 7 | Mazarr et al. (2021): title *Deterrence and Escalation Dynamics in Great-Power Conflict*, `RR-3144` | Title *What Deters and Why: The State of Deterrence in Korea and the Taiwan Strait*, `RR-3144-A`; full author list added: Mazarr, Beauchamp-Mustafaga, Heath and Eaton; listed with no claim about what it supports |
| 7 | Shlapak et al. (2009), `MG-888-SRF`: DOI `10.7249/MG888` | DOI removed (the catalogue page shows none); full author list added: Shlapak, Orletsky, Reid, Tanner and Wilson |

## 10. Phase 20 & Phase 21 Upgrades (`D-043`, `D-045`): `MODEL_PRIOR` Provenance, Coupled Operational Campaign MC, Sustainment & Structured Exports

Phases 20 and 21 (`RS-T01`..`RS-T09`, `RM-T01`..`RM-T06`, `D-043`, `D-045`) address modeling, epistemic, fog-of-war, and conservation findings from Phases 16 through 20:

1. **First-Class `MODEL_PRIOR` Epistemic Tier (`OBS-18-2`, `OBS-18-4`, `OBS-20-15`):**
   - `DataSourceTier::ModelPrior` (`"MODEL_PRIOR"`, `precedence_rank() = 0`) is enforced across Rust schemas, TypeScript contracts, and Draft 2020-12 JSON Schemas.
   - All 342 country `existential_threat_threshold` entries, the 252 formula-derived `mobilization_capacity`, `c2_readiness_index`, and `reserve_personnel` entries for extended sovereign profiles in `data/bundled/countries_tier_b.json` (`manifest_version = 2.1.1`), and all 15 conventional weapon `base_pk_sourced` profiles in `services/cloud-gateway/src/weapons_catalog.rs` carry `tier = "MODEL_PRIOR"`, `confidence = "Low"`, and `source_id = "SRC-POLEMOS-MODEL-PRIOR"` (`CC0`, `commercial_build_allowed = false`).
   - Unchecked `RR-2341-A` citations in bundled country doctrine notes and stale `RR-3144-A` entries in `docs/PERMISSION_REQUEST_TEMPLATES.md` were removed.
   - Under `D-023` `TierPrecedenceMostRecent`, precedence strictly follows `MODEL_PRIOR (0) < BUNDLED (1) < ANALYST_AUTHORED (2) < LOCAL_IMPORT (3) < INSTITUTION_IMPORT (4)`. Under `EnvelopeSpanningAllSources`, the highest-precedence point value is retained while `[low, high]` spans `min(low)..max(high)` across all competing entries.

2. **Coupled 4-Phase Operational Campaign Monte Carlo (`OBS-17-1`, `OBS-17-2`, `OBS-20-10`, `OBS-20-11`):**
   - `crates/sim-analytics/src/campaign_trajectory.rs` and `operational_campaign_mc.rs` integrate a stylized four-phase RK4 mixed square-linear attrition system (`dx/dt = -k_ba * y * (x / x0)`) at fixed 20-minute steps (`dt_hr = 1/3 h`) across `H+2h` through `D+30` (`720 h`), receiving each side's sampled `committed_combat_power`, `readiness`, `salvo_pk`, `interoperability`, `will_to_fight_breakpoint`, `existential_threat_threshold`, `hulls_by_branch`, `power_by_branch`, per-country `lsg`, `is_maritime_theater`, and `horizon_hours`:
     - **Air & Joint Enablers (`cur[1]`, `cur[3]`):** Coupled counter-air and air-defense attrition modulated by `pk_a`/`pk_b`, surviving `cur[3]` IADS shielding (`0.72..1.0`), time-varying air phase weight (`1.45` for `t < 36 h`, `0.88` thereafter), and PGM availability (`1.0` above `15%` remaining stock, `0.62` below).
     - **Naval Forces (`cur[2]`):** Surface/subsurface attrition modulated by `is_maritime_theater` (`1.35` vs `0.55`) and square-root air-superiority ratio `((cur_a[1] + 0.5*cur_a[3] + 1) / (cur_b[1] + 0.5*cur_b[3] + 1))`.
     - **Ground Forces & FLOT (`cur[0]`):** Ground attrition modulated by time weight (`0.65` for `t < 12 h`, `1.22` thereafter), air-superiority ratio, and surviving enabler fraction `cur[3] / init[3]`, accumulating stylized FLOT displacement (`km`) from net surviving power balance.
     - **Force-Ratio PGM Burn & Platform-Consistent Losses:** Hourly PGM burn scales with opponent power share `(2 * opp_share)^1.30`, so dominant coalitions do not automatically culminate at `D+7`. Side loss ratios weight branch loss fractions by `hulls_by_branch`, and per-country loss ratios normalize `(hulls_by_branch * branch_loss * lsg_exposure)` so side, branch, and country platform losses reconcile. Sensitivity tornado bars and Lempert `RDM` regret tables (`rdm_sensitivity.rs`) evaluate this same operational trajectory. No grid terrain, weather, or map obstacle geometry enters `sim-analytics`.

3. **Ring 1B Sealed Spawns, `dt`-Invariant Sustainment & Cumulative BDA (`OBS-16-9`, `OBS-17-3`, `OBS-20-8`, `OBS-20-9`):**
   - `crates/sim-invariants/src/spawn_gate.rs` gates dynamic unit creation (`POST /api/v1/deploy`) behind a sealed `ValidatedUnitSpawn` token (`NoWmdInvariant`, WGS-84 bounds, positive hulls, non-colliding IDs starting at `10,000`), and caps `ResupplyOrder.quantity_kg <= 1,000,000`.
   - `crates/sim-core/src/sustainment.rs` integrates fuel and fractional munition sustainment continuously across `[sub_start_s, sub_end_s]` for `t > 3,600 s`, capped at each unit's initial allocation scaled by surviving hulls and recorded in `total_munitions_resupplied` and `total_munitions_spawned` so `dt = 30 s`, `300 s`, and `1,800 s` remain invariant and exact MORS conservation holds.

4. **Strict `SL-13` Fog-of-War Across APIs, Sensor Tracks & Exports (`OBS-16-10`, `OBS-17-6`, `OBS-18-6`, `OBS-20-1`..`OBS-20-7`):**
   - `GET /api/v1/runs/:run_id/replication-package` is restricted to `WhiteCellAdjudicator` (`HTTP 403` for faction/observer cells); `/api/v1/countries` remains public pre-war reference data under honest-seminar (`?role=`) cell selection (`D-045`).
   - `services/cloud-gateway/src/fow_guard.rs` assigns deterministic opaque per-observer track IDs (`9,000,000..98,999,999`), coarse hostile track SIDCs, independent orientation RNG draws, and noisy track velocities; redacts opposing loss quantiles, nuclear flags, standoff probabilities, timelines, culmination, overrides, and ledger entries across `/ledger`, `/runs`, `/compare`, `/cop`, `/step`, and `/export`; and blocks order-acceptance existence/faction oracles.

5. **Structured Exports & Headless Batch Sweep CLI (`RS-T07`, `OBS-20-13`):**
   - `GET /api/v1/runs/:run_id/export?role=...&format=csv|parquet|latex|markdown` emits role-filtered tables (`booktabs` LaTeX with full `\ _ % & # $ { } ^ ~` escaping, CSV, Markdown, and Ring 2 DuckDB Parquet) with dynamic `MODEL_PRIOR` counts.
   - `cargo run -p sim-analytics --bin polemos_sweep -- --matrix <spec.json> --out <dir>` computes real input/output SHA-256 digests, rejects Tier L inputs dynamically, and writes per-case exports, `matrix_summary.csv`, and `SHA256SUMS.txt`.

## 11. Provenance, Determinism & Scope Audit Corrections (`2026-12-22`, `D-048`)

Section 10 above is preserved as written for historical traceability, with the following corrections superseding any overstated claims in Sections 1 through 10:

1. **All bundled numeric values are currently `MODEL_PRIOR` (`Low` confidence, `manifest_version = 2.2.0`):** Prior revisions stamped formula-derived equipment counts (`round(activeK * 0.45)`, etc.), computed `military_expenditure_usd`, synthetic constant-ratio `2021` backcasts (including `0.9800` pop / `0.9100` GDP across the 45 seed states in `60b09c1` and `0.9650` / `0.8850` for the 126 added states), synthetic `x1.01` / `x0.99` `competing_estimates` attributed to NATO/MoD/DIA, and unverified seed values as `BUNDLED` or `ANALYST_AUTHORED` (`Likely`/`High`). Under `D-048`:
   - All `118` synthetic `competing_estimates` rows were deleted (`competing_estimates = []`).
   - All numeric `SourcedValue` fields in `data/bundled/countries_tier_b.json` and `data/bundled/force_inventories_seed.json`, plus `deterrence_posture` citations, were downgraded to `SRC-POLEMOS-MODEL-PRIOR` (`tier = "MODEL_PRIOR"`, `confidence = "Low"`).
   - `data/bundled/manifest.json` `sha256_hex` hashes the combined generated output file, not an upstream raw artifact.
   - `data/bundled/ucdp_dyad_summary.json` holds curated scenario dyad hints, not a verified row-level extract of raw UCDP files.
   - `tools/check-provenance-integrity.mjs` (`P-9` Gate 10) now blocks any non-`MODEL_PRIOR` entry or `competing_estimates` entry unless `manifest.json` pins a distinct `raw_source_sha256` backed by an existing file under `data/`.
   - Note on `D-045`: its text cited "252 formula-derived capability fields" (there were 252 *each* across 3 fields = 756, plus 342 thresholds = 1,098 `MODEL_PRIOR` fields prior to `D-048`).
2. **Same-platform seeded repeatability vs. cross-platform bit-identity:** `sim-core` derives `ChaCha8Rng` streams deterministically, bans `HashMap`/`HashSet`, and avoids wall-clock/UUID calls. However, `sim-geodesy` uses `std` `f64::{sin, cos, tan, atan2}` and `sim-analytics` uses `powf`/`exp` without a pinned pure-Rust `libm`, so cross-OS / `wasm32` bit-identity is **not guaranteed** (`UNVERIFIED`). In addition, `compute_world_sha256` omits `master_seed`, `pending_salvos`, `weapon_profiles`, and `total_hulls_destroyed`, and `salvo_adjudicator.rs` aliases `rng_tick` on `(tick 0, sub_idx 1)` vs `(tick 1, sub_idx 0)`.
3. **No LLM in the loop yet:** `ConstrainedC2Agent` (`crates/sim-ai-c2/src/lib.rs`) has only two deterministic implementations (`DeterministicHtnAdapter` and `HtnDoctrinePlanner`). Tests mentioning `LLM-AGENT` pass hand-written JSON strings.
4. **Tests vs. formal proofs & empirical validation:** Invariants, conservation, and Fog-of-War redaction are verified by Rust visibility rules, clippy lints, unit/integration tests, and `proptest` fuzzing, not by SMT/formal theorem proving. References to "publication-grade" or "research-grade" in earlier sections describe export formatting, not empirical validation; no run has been compared against a historical campaign using verified empirical data.
5. **Honest-seminar Fog-of-War:** `?role=` in `services/cloud-gateway` is client-selected without authentication (`D-045` `A1`).

## 12. Follow-Up Corrections (`2026-12-22`, `D-049`)

Section 11 is preserved as written. Three points in it and in the exports it describes were still wrong or incomplete after `D-048`:

1. **The dyad file was never UCDP data.** Section 11 item 1 says `data/bundled/ucdp_dyad_summary.json` "holds curated scenario dyad hints". That was true, but the file itself still named its dataset `SRC-UCDP-V26` and printed a 2025 *Journal of Peace Research* citation above 24 dyads that are written by hand in `tools/generate-global-bundled-data.mjs`. Under `D-049` the file is `data/bundled/flashpoint_dyads.json`, its dataset is `SRC-POLEMOS-SCENARIO-HINTS` (`CC0`), the citation is replaced by a provenance note, and `manifest_version` is `2.3.0`. The dyads suggest which states a seminar might place on each side of a theater. They are not observations of any conflict and should not be cited as such.
2. **Export footers now count the priors a run used.** Research exports (`GET /api/v1/runs/:run_id/export`) end with "Contains N explicit `MODEL_PRIOR` assumptions". Until `D-049`, N was the number of side members plus 15, whatever the data held. For a 2025 run of `USA`, `POL` and `RUS` that printed 18 while the inputs held 152 `MODEL_PRIOR` values. N is now counted from the run's inputs: each member's country profile and force inventory, each side's interoperability and will-to-fight values, and the weapons catalog. If the stored force data changed after the run, the export answers `HTTP 409` `SNAPSHOT_CHANGED` and prints no count. The headless `polemos_sweep` CLI still prints `countries + 15`, because its matrix inputs carry no provenance tiers to count (`OBS-24-1`).
3. **What the provenance gate does not yet prove.** `tools/check-provenance-integrity.mjs` checks that a non-prior value's dataset pins a raw file whose SHA-256 matches. It does not check that the raw file contains the value at its locator. With zero non-prior values this gap is not exercised today. No bundled value should leave `MODEL_PRIOR` until that value-level check exists (`D-049` item 6).
