#!/usr/bin/env node
// D-043 / RS-T08: Pure Given/When/Then checks for Phase 20 research workflows,
// MODEL_PRIOR epistemic provenance, operational MC country attribution, and UI presets.
// Run: node tools/test-research-workflow.mjs
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, readdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import ts from "typescript";

const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");

function loadUiModule(file, imports = {}) {
  let js = ts.transpileModule(readFileSync(resolve(repoRoot, "packages/ui-client/src", file), "utf8"), {
    compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 },
  }).outputText;
  for (const [spec, url] of Object.entries(imports)) js = js.replaceAll(`"${spec}"`, JSON.stringify(url));
  return `data:text/javascript;base64,${Buffer.from(js, "utf8").toString("base64")}`;
}

const briefUrl = loadUiModule("staffBriefModel.ts");
const briefMod = await import(briefUrl);
const analyticsMod = await import(loadUiModule("campaignAnalyticsTypes.ts"));
const resultsMod = await import(loadUiModule("campaignResultsModel.ts", { "./staffBriefModel.js": briefUrl }));
const mapMod = await import(loadUiModule("mapCatalog.ts"));
const branchMod = await import(loadUiModule("forceBranchCatalog.ts"));

let passed = 0;
function check(name, fn) {
  fn();
  passed += 1;
  console.log(`  ok  ${name}`);
}

console.log("Phase 20 research workflow & provenance checks (D-043 / RS-T08)");

check("Given campaignAnalyticsTypes presets, When read, Then 30s/5m/30m/Auto steps and H+2h..D+30 horizons exist", () => {
  assert.deepEqual(
    analyticsMod.STEP_DT_PRESETS.map(([dt, label]) => `${dt}:${label}`),
    ["30:30s", "300:5m", "1800:30m", "0:Auto"],
  );
  assert.deepEqual(
    analyticsMod.HORIZON_HOUR_PRESETS.map(([h, label]) => `${h}:${label}`),
    ["2:H+2h", "12:H+12h", "72:D+3", "168:D+7", "336:D+14", "720:D+30"],
  );
});

check("Given MODEL_PRIOR identifier, When labelled by plainLabel, Then it reads cleanly without em dashes", () => {
  assert.equal(briefMod.plainLabel("MODEL_PRIOR"), "Model prior");
  assert.equal(briefMod.plainLabel("OPERATIONAL_CAMPAIGN_MC"), "Operational campaign mc");
});

check("Given operational MC country_loss_quantiles, When building results summary, Then non-uniform per-country losses override pro-rata fallback", () => {
  const baseRun = {
    run_id: "coalition-rs-t08-test",
    snapshot_sha256_hex: "0123456789abcdef0123456789abcdef",
    boulding_lsg_by_iso3: { USA: 0.92, POL: 1.0, RUS: 0.98 },
    scenario: {
      as_of_year: 2025,
      master_seed: 42,
      sides: [
        { side_id: "A", name: "Side A", members: ["USA", "POL"] },
        { side_id: "B", name: "Side B", members: ["RUS"] },
      ],
    },
    allocated_forces: [
      { faction_id: 1, iso3: "USA", allocated_units: 1000 },
      { faction_id: 1, iso3: "POL", allocated_units: 1000 },
      { faction_id: 2, iso3: "RUS", allocated_units: 1500 },
    ],
    sweep_report: {
      exploratory_notice: "Exploratory model output.",
      run_count: 140,
      regime_probabilities: { SideAConventionalAdvantage: 0.7, OperationalStalemate: 0.2, SideBConventionalAdvantage: 0.1 },
      conventional_outcome_probabilities: { SideAConventionalAdvantage: 0.7, OperationalStalemate: 0.2, SideBConventionalAdvantage: 0.1 },
      side_a_combat_power_mode: 1.8,
      side_b_combat_power_mode: 1.2,
      side_a_loss_ratio_p10_p50_p90: [0.1, 0.2, 0.3],
      side_b_loss_ratio_p10_p50_p90: [0.3, 0.45, 0.6],
      deterrence_summary: {
        side_a_nuclear_backed: true,
        side_b_nuclear_backed: true,
        side_a_existential_threshold: 0.52,
        side_b_existential_threshold: 0.48,
        existential_standoff_probability: 0.0,
        mean_escalation_shadow_index: 0.2,
        p90_escalation_shadow_index: 0.4,
        deterrence_mechanism_note: "Assumption of this tool.",
      },
      tornado_bars: [],
      rdm_regret_table: [],
      country_loss_quantiles: [
        { iso3: "USA", side_index: 0, initial_hulls: 1000, loss_ratio_p10_p50_p90: [0.08, 0.12, 0.18], lost_hulls_p10_p50_p90: [80, 120, 180] },
        { iso3: "POL", side_index: 0, initial_hulls: 1000, loss_ratio_p10_p50_p90: [0.22, 0.28, 0.36], lost_hulls_p10_p50_p90: [220, 280, 360] },
        { iso3: "RUS", side_index: 1, initial_hulls: 1500, loss_ratio_p10_p50_p90: [0.35, 0.45, 0.58], lost_hulls_p10_p50_p90: [525, 675, 870] },
      ],
    },
  };
  const countries = [
    { iso3: "USA", name: "United States" },
    { iso3: "POL", name: "Poland" },
    { iso3: "RUS", name: "Russia" },
  ];
  const withQuantiles = resultsMod.buildCampaignResultsSummary(baseRun, null, countries);
  assert.ok(withQuantiles);
  const usa = withQuantiles.countryRows.find((r) => r.iso3 === "USA");
  const pol = withQuantiles.countryRows.find((r) => r.iso3 === "POL");
  assert.equal(usa.lostMid, 120, "USA must use MC country_loss_quantiles P50");
  assert.equal(pol.lostMid, 280, "POL must use MC country_loss_quantiles P50 (non-uniform vs USA)");

  const fallbackRun = { ...baseRun, sweep_report: { ...baseRun.sweep_report, country_loss_quantiles: undefined } };
  const fallback = resultsMod.buildCampaignResultsSummary(fallbackRun, null, countries);
  assert.equal(fallback.countryRows.find((r) => r.iso3 === "USA").lostMid, 200, "fallback uses pro-rata P50");
});

check("Given bundled Tier B manifest & countries, When checked for MODEL_PRIOR provenance, Then all 342 thresholds are MODEL_PRIOR with zero RR-2341-A/RR-3144 leaks", () => {
  const manifest = JSON.parse(readFileSync(resolve(repoRoot, "data/bundled/manifest.json"), "utf8"));
  assert.ok(manifest.manifest_version >= "2.2.0", `expected manifest_version >= 2.2.0, got ${manifest.manifest_version}`);
  const priorSrc = manifest.datasets.find((s) => s.dataset_id === "SRC-POLEMOS-MODEL-PRIOR");
  assert.ok(priorSrc, "SRC-POLEMOS-MODEL-PRIOR must be registered in manifest.json");
  assert.equal(priorSrc.license_tier, "CC0");
  assert.equal(priorSrc.commercial_build_allowed, false);
  assert.ok(priorSrc.attribution_notice.includes("EnvelopeSpanningAllSources"), "prior notice must agree with envelope rule");

  const countries = JSON.parse(readFileSync(resolve(repoRoot, "data/bundled/countries_tier_b.json"), "utf8"));
  assert.equal(countries.length, 342);
  for (const row of countries) {
    const dp = row.deterrence_posture;
    assert.equal(dp.existential_threat_threshold.tier, "MODEL_PRIOR", `${row.iso3} (${row.as_of_year}) must use MODEL_PRIOR`);
    assert.equal(dp.existential_threat_threshold.confidence, "Low", `${row.iso3} (${row.as_of_year}) MODEL_PRIOR threshold must be Low confidence`);
    assert.equal(dp.existential_threat_threshold.source_id, "SRC-POLEMOS-MODEL-PRIOR");
    assert.ok(!dp.doctrine_note.includes("RR-2341-A"), `${row.iso3} doctrine_note must not cite unchecked RR-2341-A`);
    assert.ok(!dp.doctrine_note.includes("RR-3144"), `${row.iso3} doctrine_note must not cite RR-3144`);
  }
  const gtm = countries.find((c) => c.iso3 === "GTM" && c.as_of_year === 2025);
  assert.equal(gtm.national_performance.c2_readiness_index.tier, "MODEL_PRIOR", "formula-derived C2 readiness must be MODEL_PRIOR");
  assert.equal(gtm.national_performance.mobilization_capacity.tier, "MODEL_PRIOR", "formula-derived mobilization must be MODEL_PRIOR");
  assert.equal(gtm.military_capability.reserve_personnel.tier, "MODEL_PRIOR", "formula-derived reserves must be MODEL_PRIOR");
});

check("Given the bundled dyad hints (PV-T07), When read beside the manifest, Then the file is Polemos-authored, hash-pinned, and no UCDP name, dataset or citation remains", () => {
  const bundled = resolve(repoRoot, "data/bundled");
  assert.ok(!readdirSync(bundled).includes("ucdp_dyad_summary.json"), "legacy ucdp_dyad_summary.json must be gone");
  const raw = readFileSync(resolve(bundled, "flashpoint_dyads.json"), "utf8");
  const doc = JSON.parse(raw);
  assert.equal(doc.dataset_id, "SRC-POLEMOS-SCENARIO-HINTS");
  assert.equal(doc.flashpoint_dyads.length, 24);
  assert.ok(!("citation" in doc) && !/UCDP|Journal of Peace Research/.test(raw), "dyad file must not cite a source it does not draw on");
  const manifest = JSON.parse(readFileSync(resolve(bundled, "manifest.json"), "utf8"));
  assert.ok(!manifest.datasets.some((d) => d.dataset_id === "SRC-UCDP-V26"), "manifest must not list SRC-UCDP-V26");
  const entry = manifest.datasets.find((d) => d.dataset_id === doc.dataset_id);
  assert.equal(entry?.sha256_hex, createHash("sha256").update(readFileSync(resolve(bundled, "flashpoint_dyads.json"))).digest("hex"));
  assert.equal(entry.license_tier, "CC0");
});

check("Given the UI source files, When scanned for source claims (PV-T06), Then no copy states a fixed source count or calls bundled model priors OSINT or cited", () => {
  const srcDir = resolve(repoRoot, "packages/ui-client/src");
  const banned = /\d+ OSINT|Current OSINT|OSINT snapshot|OSINT (Vintage |Data )?Year|Historical Backcast|cited (range|figures)|\d+ data sources|Academic Sources/;
  for (const f of readdirSync(srcDir).filter((n) => /\.tsx?$/.test(n))) {
    const hit = readFileSync(resolve(srcDir, f), "utf8").match(banned);
    assert.ok(!hit, `${f} still carries a source claim the bundled data cannot back: "${hit?.[0]}"`);
  }
});

check("Given mapCatalog and forceBranchCatalog, When checked for OBS-20-16 credits and Conventional labels, Then full attributions are preserved", () => {
  const allAttr = mapMod.BASEMAP_CATALOG.map((b) => b.attribution).join(" | ");
  for (const credit of ["Garmin", "Earthstar Geographics", "Copernicus", "CC-BY-SA", "NatGeo", "OpenStreetMap contributors"]) {
    assert.ok(allAttr.includes(credit), `mapCatalog attribution missing ${credit}`);
  }
  const allClasses = branchMod.SERVICE_BRANCH_CATALOG.flatMap((b) => b.classes);
  for (const cid of ["StrikeBomberConventional", "AircraftCarrier", "AttackSubmarineNuclearPowered", "ConventionalTheaterMissileEw"]) {
    const row = allClasses.find((c) => c.id === cid);
    assert.ok(row && row.label.includes("Conventional"), `${cid} label must retain Conventional: got ${row?.label}`);
  }
});

check("Given CI workflow and advisory configs, When audited, Then P-9 Gates 8-9, Linux-only cargo-deny, and time-bounded RUSTSEC-2026-0543 are wired", () => {
  const ci = readFileSync(resolve(repoRoot, ".github/workflows/ci.yml"), "utf8");
  assert.ok(ci.includes("node tools/test-roster-reducer.mjs"), "ci.yml must run test-roster-reducer.mjs");
  assert.ok(ci.includes("node tools/test-staff-brief.mjs"), "ci.yml must run test-staff-brief.mjs");
  assert.ok(ci.includes("node tools/test-research-workflow.mjs"), "ci.yml must run test-research-workflow.mjs");
  assert.ok(ci.includes("node tools/check-license-leaks.mjs"), "ci.yml must run check-license-leaks.mjs");
  assert.ok(ci.includes("node tools/check-provenance-integrity.mjs"), "ci.yml must run check-provenance-integrity.mjs");
  assert.ok(!ci.includes("\u2014"), "ci.yml must contain zero em dashes");
  const [linuxJob, winJob] = ci.split("rust-determinism-and-verification:");
  assert.ok(linuxJob && linuxJob.includes("EmbarkStudios/cargo-deny-action@v2"), "cargo-deny-action must run in ubuntu-latest job");
  assert.ok(winJob && !winJob.includes("cargo-deny-action"), "cargo-deny-action must not run on windows-latest");
  assert.ok(winJob.includes("for ($attempt = 1; $attempt -le 30; $attempt++)") && !winJob.includes("Start-Sleep -Seconds 1"), "smoke test must poll /healthz readiness instead of fixed 1s sleep");
  const thresholds = JSON.parse(readFileSync(resolve(repoRoot, ".quality/thresholds.json"), "utf8"));
  assert.ok(thresholds.nfr_budgets.workspace_test_pass_floor >= 114, "workspace_test_pass_floor must be ratcheted >= 114");
  const osv = readFileSync(resolve(repoRoot, ".osv-scanner.toml"), "utf8");
  const deny = readFileSync(resolve(repoRoot, "deny.toml"), "utf8");
  assert.ok(osv.includes("RUSTSEC-2026-0543") && osv.includes("2027-06-01"), ".osv-scanner.toml must carry time-bounded RUSTSEC-2026-0543");
  assert.ok(deny.includes("RUSTSEC-2026-0543"), "deny.toml must carry RUSTSEC-2026-0543");
});

console.log(`[RESEARCH-WORKFLOW PASS] ${passed} checks passed`);
