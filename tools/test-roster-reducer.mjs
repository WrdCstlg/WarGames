#!/usr/bin/env node
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import ts from "typescript";

const __dirname = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(__dirname, "..");
const reducerPath = resolve(repoRoot, "packages/ui-client/src/rosterReducer.ts");

const tsSource = readFileSync(reducerPath, "utf8");
const jsCode = ts.transpileModule(tsSource, {
  compilerOptions: {
    module: ts.ModuleKind.ESNext,
    target: ts.ScriptTarget.ES2022,
  },
}).outputText;

const modUrl = `data:text/javascript;base64,${Buffer.from(jsCode, "utf8").toString("base64")}`;
const { INITIAL_ROSTER_STATE, applyRosterAction } = await import(modUrl);

const known = new Set(["USA", "POL", "LTU", "RUS", "BLR", "FIN", "GBR", "FRA", "SWE", "JPN", "CHN", "KOR", "AUS"]);

function assertDisjointInvariants(s) {
  const seen = new Set();
  for (const list of [s.sideA, s.sideB, s.neutrals]) {
    for (const iso of list) {
      assert.ok(!seen.has(iso), `SG-6 disjointness violated: ${iso} appears in multiple lists`);
      seen.add(iso);
      assert.ok(known.has(iso), `SG-6 known-ISO3 invariant violated: ${iso}`);
    }
  }
}

// SG-2: Manual edit pauses party auto-select visibly and preserves lastSuggestion.
const edited1 = applyRosterAction(INITIAL_ROSTER_STATE, {
  type: "ADD_COUNTRY",
  side: "B",
  iso3: "GBR",
  knownIso3: known,
});
assert.equal(edited1.mode, "edited");
assert.ok(edited1.pauseNotice.includes("paused"), "SG-2 visible pause notice required");
assert.deepEqual(edited1.sideB, ["RUS", "BLR", "GBR"]);
assert.ok(!edited1.autoIso3.includes("GBR"), "User-added GBR must have 'yours' provenance");
assert.ok(edited1.lastSuggestion !== null, "SG-2 lastSuggestion must remain available for Restore");
assertDisjointInvariants(edited1);

// SG-1: Requesting suggestion, flashpoint, restore, or Auto-Solve All while edited prompts confirm first.
const askSuggest = applyRosterAction(edited1, {
  type: "REQUEST_SUGGEST_FOCUS",
  iso3: "JPN",
  countryName: "Japan",
});
assert.ok(askSuggest.pendingConfirm !== null, "SG-1 pendingConfirm must be set");
assert.ok(askSuggest.pendingConfirm.label.includes("Japan"));
assert.deepEqual(askSuggest.sideB, ["RUS", "BLR", "GBR"], "SG-1 roster unchanged before confirm");

// SG-7: Incoming auto-plan response while pendingConfirm !== null or with stale requestSeq is ignored.
const blockedWhilePending = applyRosterAction(askSuggest, {
  type: "APPLY_AUTO_PLAN",
  requestSeq: askSuggest.activeRequestSeq + 10,
  sideA: ["JPN", "USA"],
  sideB: ["CHN"],
  neutrals: [],
  basis: "solver",
});
assert.deepEqual(blockedWhilePending.sideB, ["RUS", "BLR", "GBR"], "SG-7 must ignore responses while confirm pending");

// SG-1 Cancel keeps user's parties; Confirm replaces and records undo history.
const kept = applyRosterAction(askSuggest, { type: "CANCEL_CONFIRM" });
assert.equal(kept.pendingConfirm, null);
assert.deepEqual(kept.sideB, ["RUS", "BLR", "GBR"]);

const askAgain = applyRosterAction(kept, {
  type: "REQUEST_FLASHPOINT",
  preset: {
    dyad_id: "east_china_sea",
    theater_ref: "east_china_sea",
    side_a_hint: ["JPN", "USA"],
    side_b_hint: ["CHN"],
    neutral_hint: ["KOR"],
  },
});
const confirmed = applyRosterAction(askAgain, { type: "CONFIRM_REPLACE" });
assert.equal(confirmed.mode, "auto");
assert.equal(confirmed.pendingConfirm, null);
assert.deepEqual(confirmed.sideA, ["JPN", "USA"]);
assert.deepEqual(confirmed.sideB, ["CHN"]);

// SG-3: Undo restores previous edited roster, mode, and provenance; supports >= 30 steps.
const undone = applyRosterAction(confirmed, { type: "UNDO" });
assert.equal(undone.mode, "edited");
assert.deepEqual(undone.sideB, ["RUS", "BLR", "GBR"]);
assert.ok(!undone.autoIso3.includes("GBR"));

let chain = INITIAL_ROSTER_STATE;
const pool = ["GBR", "FRA", "SWE", "JPN", "CHN", "KOR", "AUS"];
for (let i = 0; i < 32; i++) {
  const iso = pool[i % pool.length];
  const side = i % 2 === 0 ? "A" : "B";
  chain = applyRosterAction(chain, {
    type: chain.sideA.includes(iso) || chain.sideB.includes(iso) ? "REMOVE_COUNTRY" : "ADD_COUNTRY",
    side,
    iso3: iso,
    knownIso3: known,
  });
}
assert.ok(chain.history.length >= 30, `SG-3 expected >= 30 undo snapshots, got ${chain.history.length}`);

// SG-6: ADD_BLOC performs a UNION (preserving existing lead & members) and moves FIN out of neutrals; rejects unknown ISO3.
const withCustomA = applyRosterAction(INITIAL_ROSTER_STATE, {
  type: "ADD_COUNTRY",
  side: "A",
  iso3: "JPN",
  knownIso3: known,
});
const afterUnionBloc = applyRosterAction(withCustomA, {
  type: "ADD_BLOC",
  side: "A",
  members: ["GBR", "FIN", "ZZZ_INVALID"],
  knownIso3: known,
});
assert.equal(afterUnionBloc.sideA[0], "USA", "SG-6 lead nation at index 0 preserved");
assert.ok(afterUnionBloc.sideA.includes("JPN"), "SG-6 union preserves existing user member JPN");
assert.ok(afterUnionBloc.sideA.includes("GBR") && afterUnionBloc.sideA.includes("FIN"));
assert.ok(!afterUnionBloc.sideA.includes("ZZZ_INVALID"), "SG-6 unknown ISO3 rejected");
assert.ok(!afterUnionBloc.neutrals.includes("FIN"), "SG-6 FIN moved out of neutrals (no duplicate membership)");
assertDisjointInvariants(afterUnionBloc);

// SG-7: Stale requestSeq discarded.
const bumped = applyRosterAction(INITIAL_ROSTER_STATE, { type: "BUMP_REQUEST_SEQ", requestSeq: 12 });
const staleIgnored = applyRosterAction(bumped, {
  type: "APPLY_AUTO_PLAN",
  requestSeq: 11,
  sideA: ["CHN"],
  sideB: ["JPN"],
  neutrals: [],
  basis: "stale",
});
assert.deepEqual(staleIgnored.sideA, INITIAL_ROSTER_STATE.sideA, "SG-7 stale response must be discarded");

// SG-9: Complete with allies keeps user-pinned provenance ("yours") and marks solver-added allies "auto".
let pinState = applyRosterAction(INITIAL_ROSTER_STATE, { type: "REMOVE_COUNTRY", iso3: "POL" });
pinState = applyRosterAction(pinState, { type: "ADD_COUNTRY", side: "A", iso3: "JPN", knownIso3: known });
pinState = applyRosterAction(pinState, { type: "REQUEST_COMPLETE_ALLIES" });
const completed = applyRosterAction(pinState, {
  type: "APPLY_AUTO_PLAN",
  requestSeq: pinState.activeRequestSeq,
  sideA: ["USA", "LTU", "JPN", "AUS", "KOR"],
  sideB: ["RUS", "BLR"],
  neutrals: ["FIN"],
  basis: "complete_allies",
  fromCompleteAllies: true,
});
assert.equal(completed.mode, "edited");
assert.ok(!completed.autoIso3.includes("JPN"), "SG-9 user-pinned JPN keeps 'yours' provenance");
assert.ok(completed.autoIso3.includes("AUS") && completed.autoIso3.includes("KOR"), "SG-9 solver-added allies marked 'auto'");
assertDisjointInvariants(completed);

// SG-6 Property fuzz: 400 deterministic pseudo-random actions preserve strict disjointness & known-ISO3 invariants.
let seed = 0x51f15e;
const nextRand = () => {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
  return seed;
};
const knownArr = [...known, "BAD1", "BAD2"];
let fuzz = INITIAL_ROSTER_STATE;
for (let step = 0; step < 400; step++) {
  const kind = nextRand() % 8;
  const iso = knownArr[nextRand() % knownArr.length];
  const side = ["A", "B", "N"][nextRand() % 3];
  if (kind === 0) fuzz = applyRosterAction(fuzz, { type: "ADD_COUNTRY", side, iso3: iso, knownIso3: known });
  else if (kind === 1) fuzz = applyRosterAction(fuzz, { type: "REMOVE_COUNTRY", iso3: iso });
  else if (kind === 2) fuzz = applyRosterAction(fuzz, { type: "MAKE_LEAD", side: side === "B" ? "B" : "A", iso3: iso });
  else if (kind === 3) fuzz = applyRosterAction(fuzz, { type: "ADD_BLOC", side: side === "B" ? "B" : "A", members: ["GBR", "FIN", "BAD1"], knownIso3: known });
  else if (kind === 4) fuzz = applyRosterAction(fuzz, { type: "SWAP_SIDES" });
  else if (kind === 5) fuzz = applyRosterAction(fuzz, { type: "REQUEST_SUGGEST_FOCUS", iso3: "USA", countryName: "United States" });
  else if (kind === 6) fuzz = applyRosterAction(fuzz, { type: nextRand() % 2 === 0 ? "CONFIRM_REPLACE" : "CANCEL_CONFIRM" });
  else fuzz = applyRosterAction(fuzz, { type: "UNDO" });
  assertDisjointInvariants(fuzz);
}

console.log("[ROSTER-REDUCER-SG PASS] SG-1, SG-2, SG-3, SG-6 (400-step fuzz), SG-7, and SG-9 invariants verified.");
