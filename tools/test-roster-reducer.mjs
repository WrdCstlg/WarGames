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

const known = new Set(["USA", "POL", "LTU", "RUS", "BLR", "FIN", "GBR", "FRA", "SWE"]);

// 1. Assign side moves country to target and disables autoBelligerents.
const afterAssign = applyRosterAction(INITIAL_ROSTER_STATE, {
  type: "ASSIGN_SIDE",
  iso3: "GBR",
  target: "B",
});
assert.equal(afterAssign.autoBelligerents, false);
assert.deepEqual(afterAssign.sideB, ["RUS", "BLR", "GBR"]);
assert.deepEqual(afterAssign.sideA, ["USA", "POL", "LTU"]);

// 2. Pin current BP behavior of APPLY_BLOC (replaces target side and leaves neutrals untouched).
const afterBloc = applyRosterAction(INITIAL_ROSTER_STATE, {
  type: "APPLY_BLOC",
  members: ["GBR", "FIN"],
  target: "A",
  knownIso3: known,
});
assert.equal(afterBloc.autoBelligerents, false);
assert.deepEqual(afterBloc.sideA, ["GBR", "FIN"]);
assert.deepEqual(afterBloc.neutrals, ["FIN"]);

// 3. Pin current BP behavior of SET_FOCUS_ISO3 + APPLY_AUTO_PLAN (silent re-enable + overwrite).
const reenabled = applyRosterAction(afterAssign, { type: "SET_FOCUS_ISO3", iso3: "GBR" });
assert.equal(reenabled.autoBelligerents, true);
const overwritten = applyRosterAction(reenabled, {
  type: "APPLY_AUTO_PLAN",
  sideA: ["GBR", "USA"],
  sideB: ["RUS"],
  neutrals: [],
});
assert.deepEqual(overwritten.sideA, ["GBR", "USA"]);
assert.deepEqual(overwritten.sideB, ["RUS"]);

// 4. Swap sides preserves members and disables autoBelligerents.
const swapped = applyRosterAction(INITIAL_ROSTER_STATE, { type: "SWAP_SIDES" });
assert.equal(swapped.autoBelligerents, false);
assert.deepEqual(swapped.sideA, ["RUS", "BLR"]);
assert.deepEqual(swapped.sideB, ["USA", "POL", "LTU"]);

console.log("[ROSTER-REDUCER-BP PASS] 4 / 4 baseline behavior assertions verified.");
