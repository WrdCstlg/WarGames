#!/usr/bin/env node
// D-036 / UX-T10..UX-T12: Given/When/Then checks for the pure staff-brief model.
// Run: node tools/test-staff-brief.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import ts from "typescript";

const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");

/** Transpiles one pure UI module to a data URL, pointing its runtime imports at already-loaded modules. */
function loadUiModule(file, imports = {}) {
  let js = ts.transpileModule(readFileSync(resolve(repoRoot, "packages/ui-client/src", file), "utf8"), {
    compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 },
  }).outputText;
  for (const [spec, url] of Object.entries(imports)) js = js.replaceAll(`"${spec}"`, JSON.stringify(url));
  return `data:text/javascript;base64,${Buffer.from(js, "utf8").toString("base64")}`;
}

const briefUrl = loadUiModule("staffBriefModel.ts");
const m = {
  ...(await import(briefUrl)),
  ...(await import(loadUiModule("resultsCsv.ts", { "./staffBriefModel.js": briefUrl }))),
};

let passed = 0;
function check(name, fn) {
  fn();
  passed += 1;
  console.log(`  ok  ${name}`);
}

const liveSide = (over) => ({
  faction_id: 1, initial_hulls: 15438, surviving_hulls: 14780, lost_hulls: 658, loss_ratio: 0.0426,
  mean_readiness_pct: 0.916, munition_remaining_ratio: 0.99, flot_progress_km: 17.77,
  active_doctrine: "JointMultiDomainShaping", campaign_phase: "CombinedArmsManeuver",
  nuclear_backed: true, existential_threshold: 0.52,
  branches: [{ branch: "GroundForces", initial_hulls: 11356, surviving_hulls: 11342, lost_hulls: 14 }],
  ...over,
});

// The Baltic default run observed on 2026-11-19 (140 runs, both sides nuclear-backed).
const balticSweep = {
  exploratory_notice: "", run_count: 140,
  regime_probabilities: {
    ExistentialDeterrenceStandoff: 134 / 140, OperationalStalemate: 0,
    SideAConventionalAdvantage: 6 / 140, SideBConventionalAdvantage: 0,
  },
  conventional_outcome_probabilities: {
    OperationalStalemate: 0, SideAConventionalAdvantage: 1, SideBConventionalAdvantage: 0,
  },
  side_a_combat_power_mode: 2.0, side_b_combat_power_mode: 1.0,
  side_a_loss_ratio_p10_p50_p90: [0.109, 0.151, 0.211],
  side_b_loss_ratio_p10_p50_p90: [0.509, 0.569, 0.611],
  deterrence_summary: {
    side_a_nuclear_backed: true, side_b_nuclear_backed: true,
    side_a_existential_threshold: 0.52, side_b_existential_threshold: 0.48,
    existential_standoff_probability: 134 / 140, mean_escalation_shadow_index: 0.998,
    p90_escalation_shadow_index: 1, deterrence_mechanism_note: "",
  },
  tornado_bars: [
    { parameter_name: "Side A Salvo Pk", low_metric: 0.222, base_metric: 0.325, high_metric: 0.394, swing_magnitude: 0.172 },
    { parameter_name: "Side A Committed Force", low_metric: 0.249, base_metric: 0.325, high_metric: 0.387, swing_magnitude: 0.139 },
    { parameter_name: "Side B Readiness", low_metric: 0.407, base_metric: 0.325, high_metric: 0.276, swing_magnitude: 0.131 },
  ],
  rdm_regret_table: [
    { strategy_id: "calibrated_denial", description: "Calibrated conventional denial", utility_by_future: {}, max_regret: 0.091, mean_regret: 0.04 },
    { strategy_id: "defense_in_depth", description: "Dispersed resilient defense-in-depth", utility_by_future: {}, max_regret: 0, mean_regret: 0 },
    { strategy_id: "maximal_counter_offensive", description: "High-commitment surge", utility_by_future: {}, max_regret: 0.407, mean_regret: 0.218 },
  ],
};

const balticInputs = {
  nameA: "United States + 8", nameB: "Russia + 1", sweep: balticSweep,
  committedA: 15438, committedB: 8019, dataYear: 2025, reference: "Run r-1; data snapshot abc; replication number 7",
  live: {
    sim_elapsed_seconds: 3600,
    side_a: liveSide({}),
    side_b: liveSide({
      faction_id: 2, initial_hulls: 8019, surviving_hulls: 6968, lost_hulls: 1051, loss_ratio: 0.131,
      flot_progress_km: -7.13, active_doctrine: "DefenseInDepthDenial", campaign_phase: "DefenseInDepthHold",
      existential_threshold: 0.48,
    }),
    escalation_shadow_index: 0.27, existential_standoff_triggered: false, simulated_outcome_regime: "DefenseInDepthHold",
  },
};

console.log("staffBriefModel (D-036)");

check("Given 3600 s elapsed, When formatted, Then the clock reads H+1:00 (never ticks or minutes of 30 s)", () => {
  assert.equal(m.fmtHPlus(3600), "H+1:00");
  assert.equal(m.fmtHPlus(0), "H+0:00");
  assert.equal(m.fmtHPlus(300), "H+0:05");
  assert.equal(m.fmtHPlus(90000), "H+25:00");
  assert.equal(m.fmtHPlus(-5), "H+0:00");
});

check("Given 140 of 140 runs, When the interval is computed, Then certainty is not claimed", () => {
  const [lo, hi] = m.wilson95(140, 140);
  assert.ok(lo > 0.97 && lo < 0.98, `lower bound ${lo} should sit near 97.3%`);
  assert.equal(hi, 1);
  const [lo0, hi0] = m.wilson95(0, 140);
  assert.equal(lo0, 0);
  assert.ok(hi0 > 0.02 && hi0 < 0.03, `0 of 140 still allows up to ${hi0}`);
  assert.deepEqual(m.wilson95(0, 0), [0, 1]);
});

check("Given a probability and run count, When described, Then it reads as a run frequency with a range", () => {
  const o = m.describeOdds(1, 140);
  assert.equal(o.runs, 140);
  assert.equal(o.text, "140 of 140 runs (95% confidence 97% to 100%)");
  assert.ok(!o.text.includes("100.0"), "no false decimal precision");
  assert.equal(m.describeOdds(134 / 140, 140).runs, 134);
});

check("Given engine identifiers, When labelled, Then they read as military prose with acronyms kept", () => {
  assert.equal(m.plainLabel("JointMultiDomainShaping"), "Joint multi domain shaping");
  assert.equal(m.plainLabel("SEAD_STRIKE"), "SEAD strike");
  assert.equal(m.plainLabel("IsrAndSeadShaping"), "ISR and SEAD shaping");
  assert.equal(m.plainLabel("defense_in_depth"), "Defense in depth");
  assert.equal(m.plainLabel("SHORAD_BOUND"), "SHORAD bound");
  assert.equal(m.plainLabel("SideAConventionalAdvantage"), "Side A conventional advantage");
  assert.equal(m.plainLabel("CYBER_C2_DISRUPTION"), "Cyber C2 disruption");
  assert.equal(m.plainLabel("ANALYST_AUTHORED"), "Analyst authored");
});

check("Given a small but real loss, When shown as a share, Then it never reads as zero", () => {
  assert.equal(m.shareOf(14, 11356), "under 1%");
  assert.equal(m.shareOf(0, 11356), "0%");
  assert.equal(m.shareOf(493, 2929), "17%");
  assert.equal(m.shareOf(5, 0), "0%");
  assert.equal(m.plainLabel(""), "");
});

check("Given a conventional win that almost always crosses a nuclear threshold, When briefed, Then the BLUF leads with the standoff", () => {
  const b = m.buildStaffBrief(balticInputs);
  assert.ok(b.bluf.includes("140 of 140"), "conventional result stated as a run count");
  assert.ok(b.bluf.includes("134 of 140"), "escalation count stated beside it");
  assert.ok(
    b.bluf.includes("the most likely end state is a nuclear-shadow standoff, not a conventional decision"),
    "when most runs cross a threshold the BLUF must say the standoff, not the conventional win, is the likely end state",
  );
  assert.equal(b.tone, "amber", "escalation overrides the winner's colour");
  assert.ok(!/100\.0%/.test(JSON.stringify(b)), "no bare 100.0% anywhere in the brief");
});

check("Given the same run, When briefed, Then most likely and most dangerous outcomes are both named", () => {
  const b = m.buildStaffBrief(balticInputs);
  const heads = b.lines.map((l) => l.head);
  for (const h of ["Most likely outcome", "Most dangerous outcome", "Correlation of forces", "Expected losses", "Observed in this playthrough", "Posture", "What drives the result", "Most robust course of action", "Confidence and limits", "Reference"]) {
    assert.ok(heads.includes(h), `brief must carry a "${h}" line, got ${heads.join(" | ")}`);
  }
  const likely = b.lines.find((l) => l.head === "Most likely outcome").body;
  assert.ok(/standoff/i.test(likely) && likely.includes("134 of 140"));
  const cof = b.lines.find((l) => l.head === "Correlation of forces").body;
  assert.ok(cof.startsWith("2.0 : 1") && cof.includes("United States + 8"));
});

check("Given observed playthrough data, When briefed, Then losses are platforms, the clock is H-hour and FLOT movement is stated", () => {
  const b = m.buildStaffBrief(balticInputs);
  const obs = b.lines.find((l) => l.head === "Observed in this playthrough").body;
  assert.ok(obs.includes("H+1:00"));
  assert.ok(obs.includes("658 of 15,438 platforms"));
  assert.ok(obs.includes("advanced 17.8 km") && obs.includes("gave up 7.1 km"));
  assert.ok(!/\bunits\b/.test(JSON.stringify(b)), "equipment counts are never called units");
  const post = b.lines.find((l) => l.head === "Posture").body;
  assert.ok(post.includes("Joint multi domain shaping") && post.includes("Defense in depth denial"));
});

check("Given the regret table, When briefed, Then the most robust course of action is the lowest worst-case regret and is attributed to Side A", () => {
  const b = m.buildStaffBrief(balticInputs);
  const coa = b.lines.find((l) => l.head === "Most robust course of action").body;
  assert.ok(coa.startsWith("Defense in depth"));
  assert.ok(coa.includes("Side A"), "the reader must be told whose course of action this is");
});

check("Given an enemy side redacted by fog of war, When briefed, Then its losses are not invented", () => {
  const fow = structuredClone(balticInputs);
  fow.live.side_b = liveSide({
    faction_id: 2, initial_hulls: 0, surviving_hulls: 0, lost_hulls: 140, loss_ratio: 0, flot_progress_km: 0,
    active_doctrine: "SENSOR_FOW_REDACTED", campaign_phase: "SENSOR_FOW_REDACTED", branches: [],
  });
  const b = m.buildStaffBrief(fow);
  const obs = b.lines.find((l) => l.head === "Observed in this playthrough").body;
  assert.ok(obs.includes("hidden by fog of war") && obs.includes("140 destroyed in recent engagements"));
  assert.ok(!obs.includes("of 0 platforms"), "never print a ratio against a redacted total");
  const post = b.lines.find((l) => l.head === "Posture").body;
  assert.ok(!/redacted/i.test(post) && post.includes("hidden by fog of war"));
});

check("Given a gateway without live outcome data, When briefed, Then playthrough lines are omitted, not faked", () => {
  const b = m.buildStaffBrief({ ...balticInputs, live: null });
  const heads = b.lines.map((l) => l.head);
  assert.ok(!heads.includes("Observed in this playthrough") && !heads.includes("Posture"));
  assert.ok(heads.includes("Expected losses"));
});

check("Given two conventional-only sides at parity, When briefed, Then stalemate leads and no nuclear outcome is asserted", () => {
  const sw = structuredClone(balticSweep);
  sw.regime_probabilities = { ExistentialDeterrenceStandoff: 0, OperationalStalemate: 0.7, SideAConventionalAdvantage: 0.2, SideBConventionalAdvantage: 0.1 };
  sw.conventional_outcome_probabilities = { OperationalStalemate: 0.7, SideAConventionalAdvantage: 0.2, SideBConventionalAdvantage: 0.1 };
  sw.deterrence_summary = { ...sw.deterrence_summary, side_a_nuclear_backed: false, side_b_nuclear_backed: false, existential_standoff_probability: 0 };
  const b = m.buildStaffBrief({ ...balticInputs, sweep: sw, live: null });
  assert.equal(b.tone, "amber");
  assert.ok(/Neither side/.test(b.bluf) && b.bluf.includes("98 of 140"));
  assert.ok(!/nuclear-shadow standoff/i.test(b.bluf));
  const danger = b.lines.find((l) => l.head === "Most dangerous outcome").body;
  assert.ok(/No party is nuclear-backed/.test(danger));
});

check("Given a clear Side B advantage without escalation, When briefed, Then the tone is red and Side B is named", () => {
  const sw = structuredClone(balticSweep);
  sw.regime_probabilities = { ExistentialDeterrenceStandoff: 0.05, OperationalStalemate: 0.15, SideAConventionalAdvantage: 0.1, SideBConventionalAdvantage: 0.7 };
  sw.conventional_outcome_probabilities = { OperationalStalemate: 0.15, SideAConventionalAdvantage: 0.1, SideBConventionalAdvantage: 0.75 };
  sw.deterrence_summary = { ...sw.deterrence_summary, existential_standoff_probability: 0.05 };
  sw.side_a_combat_power_mode = 1; sw.side_b_combat_power_mode = 1.6;
  const b = m.buildStaffBrief({ ...balticInputs, sweep: sw, live: null });
  assert.equal(b.tone, "red");
  assert.ok(b.bluf.startsWith("Russia + 1 holds the conventional advantage in 105 of 140"));
  assert.ok(
    b.bluf.includes("7 of 140 runs end in a nuclear-shadow standoff instead; treat escalation as the most dangerous outcome"),
    "a minority escalation risk is flagged as most dangerous, not as most likely",
  );
  assert.ok(!b.bluf.includes("most likely end state is a nuclear-shadow standoff"));
  assert.ok(b.lines.find((l) => l.head === "Correlation of forces").body.includes("Russia + 1"));
});

check("Given a brief, When exported as text, Then it is a pasteable staff note with no em dash", () => {
  const txt = m.briefToText("Baltic 2025", m.buildStaffBrief(balticInputs));
  const lines = txt.split("\n");
  assert.equal(lines[0], "COMMANDER'S SUMMARY: Baltic 2025");
  assert.ok(lines[1].startsWith("BLUF: "));
  assert.ok(lines.some((l) => l.startsWith("Most dangerous outcome: ")));
  assert.ok(!txt.includes(String.fromCharCode(0x2014)), "P-8 forbids em dashes");
});

check("Given run results, When exported as CSV, Then every row is machine-readable and carries counts and intervals", () => {
  const csv = m.buildResultsCsv({ ...balticInputs, runId: "r-1", scenarioName: 'USA "plus" 8, vs RUS', seed: 7, horizonS: 3600 });
  const rows = csv.split("\n");
  assert.equal(rows[0], "section,item,value,low,high,note");
  assert.ok(rows.every((r) => r.split(/,(?=(?:[^"]*"[^"]*")*[^"]*$)/).length === 6), "six columns on every row");
  assert.ok(rows.some((r) => r.startsWith("run,scenario,\"USA \"\"plus\"\" 8, vs RUS\"")), "quotes and commas are escaped");
  const adv = rows.find((r) => r.startsWith("conventional_outcome,SideAConventionalAdvantage,"));
  assert.ok(adv && adv.includes(",140 of 140 runs"), "outcome rows carry the run count");
  assert.ok(rows.some((r) => r.startsWith("loss_share,side_a,0.151,0.109,0.211")));
  assert.ok(rows.some((r) => r.startsWith("observed_branch_losses,side_a GroundForces,14,")));
  assert.ok(rows.some((r) => r.startsWith("sensitivity,Side A Salvo Pk,0.172,0.222,0.394")));
});

check("Given the bundled reader's guide, When loaded, Then every entry is complete and the citation warnings are present", () => {
  const raw = readFileSync(resolve(repoRoot, "packages/ui-client/public/reader-guide.json"), "utf8");
  assert.ok(!raw.includes(String.fromCharCode(0x2014)), "P-8 forbids em dashes");
  const guide = JSON.parse(raw);
  assert.ok(guide.title && Array.isArray(guide.sections) && guide.sections.length >= 6);
  const titles = guide.sections.map((s) => s.title);
  assert.equal(new Set(titles).size, titles.length, "section titles are React keys and must be unique");
  for (const s of guide.sections) {
    assert.ok(s.items.length > 0, `section "${s.title}" has no entries`);
    const terms = s.items.map((it) => it.term);
    assert.equal(new Set(terms).size, terms.length, `duplicate term in "${s.title}"`);
    for (const it of s.items) assert.ok(it.term && it.text && it.text.length > 20, `incomplete entry in "${s.title}"`);
  }
  for (const needed of ["How to read the results", "How the numbers are produced", "Known limits", "Before you cite the tool's sources"]) {
    assert.ok(titles.includes(needed), `guide must keep the "${needed}" section`);
  }
  const cite = guide.sections.find((s) => s.title === "Before you cite the tool's sources");
  const rr3144 = cite.items.find((it) => it.term === "RAND RR-3144-A");
  assert.ok(rr3144 && rr3144.text.includes("What Deters and Why"), "RR-3144-A must carry its catalogue title");
  assert.ok(cite.items.some((it) => it.term === "Not checked"), "unchecked sources must be declared");
});

console.log(`staffBriefModel: ${passed} checks passed`);
