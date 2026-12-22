#!/usr/bin/env node
// D-048 / PV-T02: Provenance-integrity gate for bundled data files.
// Rejects any non-MODEL_PRIOR quantitative value (or competing_estimates row) unless its manifest
// entry pins a real raw upstream snapshot (raw_source_sha256 distinct from the output JSON hash
// plus an existing raw_source_file whose SHA-256 matches). Rejects misleading external source
// locators on MODEL_PRIOR records and ensures MODEL_PRIOR always carries Low confidence.
//
// D-049 / PV-T07: also reads flashpoint_dyads.json. A dyad file must name a dataset this project
// authored itself, or a dataset with a pinned raw receipt; it may not sit under an external name.
//
// Run: node tools/check-provenance-integrity.mjs [--root <repo-root>]
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";

const PRIOR_ID = "SRC-POLEMOS-MODEL-PRIOR";
const SELF_AUTHORED_DYAD_ID = "SRC-POLEMOS-SCENARIO-HINTS";
const DYAD_FILE = "flashpoint_dyads.json";
const LEGACY_DYAD_FILE = "ucdp_dyad_summary.json";
const FORBIDDEN_PRIOR_LOCATOR_SUBSTRINGS = [
  "SP.POP.TOTL",
  "NY.GDP.MKTP.CD",
  "OPEN-ORBAT",
  "NATO-PR-DEF-EXP",
  "DIA-MILPOWER",
  "MOD-WHITEPAPER",
  "CRS-DEF-ASSESS",
  "CRS-READINESS",
  "USGOV-OPEN-ORBAT",
  "FAS-ALLIANCE-STATUS",
  "FAS-NOTEBOOK-CTX",
  "countries/",
  "MILEX-OPEN",
  "READY-BAND",
  "RR-3144",
  "RR-2341",
];

function resolveRoot() {
  const idx = process.argv.indexOf("--root");
  if (idx !== -1 && process.argv[idx + 1]) {
    return path.resolve(process.argv[idx + 1]);
  }
  return process.cwd();
}

function sha256File(absPath) {
  return crypto.createHash("sha256").update(fs.readFileSync(absPath)).digest("hex");
}

function isHex64(s) {
  return typeof s === "string" && /^[0-9a-f]{64}$/i.test(s);
}

function main() {
  const root = resolveRoot();
  const bundledDir = path.join(root, "data", "bundled");
  const manifestPath = path.join(bundledDir, "manifest.json");
  const countriesPath = path.join(bundledDir, "countries_tier_b.json");
  const inventoriesPath = path.join(bundledDir, "force_inventories_seed.json");
  const dyadPath = path.join(bundledDir, DYAD_FILE);

  const failures = [];
  for (const p of [manifestPath, countriesPath, inventoriesPath, dyadPath]) {
    if (!fs.existsSync(p)) {
      failures.push(`Missing required bundled file: ${p}`);
    }
  }
  if (failures.length > 0) {
    reportAndExit(failures);
  }

  const manifestRaw = fs.readFileSync(manifestPath, "utf8");
  if (manifestRaw.includes("\u2014")) {
    failures.push("data/bundled/manifest.json contains a prohibited em dash (U+2014)");
  }
  const manifest = JSON.parse(manifestRaw);
  const datasetsById = new Map();
  for (const ds of manifest.datasets || []) {
    datasetsById.set(ds.dataset_id, ds);
  }

  const outputShas = new Set([sha256File(countriesPath), sha256File(inventoriesPath), sha256File(dyadPath)]);
  const countries = JSON.parse(fs.readFileSync(countriesPath, "utf8"));
  const inventories = JSON.parse(fs.readFileSync(inventoriesPath, "utf8"));

  let priorCount = 0;
  let verifiedEmpiricalCount = 0;

  function checkVerifiedRawReceipt(sourceId, ctx) {
    if (sourceId === PRIOR_ID) {
      failures.push(`${ctx}: non-MODEL_PRIOR entry cannot reference ${PRIOR_ID}`);
      return false;
    }
    const ds = datasetsById.get(sourceId);
    if (!ds) {
      failures.push(`${ctx}: source_id ${sourceId} is not registered in manifest.json`);
      return false;
    }
    if (!isHex64(ds.raw_source_sha256)) {
      failures.push(
        `${ctx}: non-prior source_id ${sourceId} lacks a 64-hex raw_source_sha256 receipt in manifest.json`
      );
      return false;
    }
    if (outputShas.has(ds.raw_source_sha256.toLowerCase())) {
      failures.push(
        `${ctx}: raw_source_sha256 for ${sourceId} equals a generated output file hash instead of an upstream snapshot`
      );
      return false;
    }
    if (typeof ds.raw_source_file !== "string" || ds.raw_source_file.trim() === "") {
      failures.push(`${ctx}: non-prior source_id ${sourceId} lacks raw_source_file in manifest.json`);
      return false;
    }
    const rawAbs = path.resolve(root, ds.raw_source_file);
    const allowedBase = path.resolve(root, "data");
    if (!rawAbs.startsWith(allowedBase + path.sep) || !fs.existsSync(rawAbs)) {
      failures.push(
        `${ctx}: raw_source_file '${ds.raw_source_file}' for ${sourceId} is missing or outside data/`
      );
      return false;
    }
    const actualRawSha = sha256File(rawAbs);
    if (actualRawSha !== ds.raw_source_sha256.toLowerCase()) {
      failures.push(
        `${ctx}: raw_source_file SHA-256 mismatch for ${sourceId}: expected ${ds.raw_source_sha256}, got ${actualRawSha}`
      );
      return false;
    }
    return true;
  }

  function checkSourcedValue(sv, ctx) {
    if (!sv || typeof sv !== "object") {
      failures.push(`${ctx}: missing SourcedValue object`);
      return;
    }
    if (sv.tier === "MODEL_PRIOR") {
      priorCount += 1;
      if (sv.source_id !== PRIOR_ID) {
        failures.push(`${ctx}: MODEL_PRIOR must use source_id=${PRIOR_ID}, got ${sv.source_id}`);
      }
      if (sv.confidence !== "Low") {
        failures.push(`${ctx}: MODEL_PRIOR must carry confidence=Low, got ${sv.confidence}`);
      }
      if (
        typeof sv.locator !== "string" ||
        (!sv.locator.startsWith("MODEL-PRIOR-") && !sv.locator.startsWith("MODEL-ASSUMPTION-"))
      ) {
        failures.push(
          `${ctx}: MODEL_PRIOR locator '${sv.locator}' must start with MODEL-PRIOR- or MODEL-ASSUMPTION-`
        );
      }
      for (const bad of FORBIDDEN_PRIOR_LOCATOR_SUBSTRINGS) {
        if (typeof sv.locator === "string" && sv.locator.includes(bad)) {
          failures.push(`${ctx}: MODEL_PRIOR locator '${sv.locator}' contains external marker '${bad}'`);
        }
      }
      return;
    }

    if (checkVerifiedRawReceipt(sv.source_id, `${ctx} (tier=${sv.tier})`)) {
      verifiedEmpiricalCount += 1;
    }
  }

  for (const prof of countries) {
    const tag = `countries_tier_b.json:${prof.iso3}:${prof.as_of_year}`;
    for (const grp of ["national_resources", "national_performance", "military_capability"]) {
      for (const [field, sv] of Object.entries(prof[grp] || {})) {
        checkSourcedValue(sv, `${tag}.${grp}.${field}`);
      }
    }
    const dp = prof.deterrence_posture || {};
    checkSourcedValue(dp.existential_threat_threshold, `${tag}.deterrence_posture.existential_threat_threshold`);
    if (dp.source_id === PRIOR_ID) {
      if (typeof dp.locator !== "string" || !dp.locator.startsWith("MODEL-PRIOR-")) {
        failures.push(`${tag}.deterrence_posture.locator '${dp.locator}' must start with MODEL-PRIOR-`);
      }
    } else {
      checkVerifiedRawReceipt(dp.source_id, `${tag}.deterrence_posture`);
    }
    const competing = Array.isArray(prof.competing_estimates) ? prof.competing_estimates : [];
    for (let i = 0; i < competing.length; i += 1) {
      const est = competing[i]?.estimate;
      const ctx = `${tag}.competing_estimates[${i}]`;
      if (!est || est.tier === "MODEL_PRIOR") {
        failures.push(`${ctx}: competing_estimates must contain only verified independent sources, not MODEL_PRIOR`);
      } else {
        checkVerifiedRawReceipt(est.source_id, `${ctx} (tier=${est.tier})`);
      }
    }
  }

  for (const inv of inventories) {
    const tag = `force_inventories_seed.json:${inv.iso3}:${inv.as_of_year}`;
    for (const entry of inv.entries || []) {
      checkSourcedValue(entry.inventory_count, `${tag}.${entry.equipment_class}.inventory_count`);
      checkSourcedValue(entry.readiness_rate, `${tag}.${entry.equipment_class}.readiness_rate`);
    }
  }

  if (fs.existsSync(path.join(bundledDir, LEGACY_DYAD_FILE))) {
    failures.push(`${LEGACY_DYAD_FILE}: hand-authored dyads may not ship under a UCDP file name (D-049)`);
  }
  const dyadDoc = JSON.parse(fs.readFileSync(dyadPath, "utf8"));
  const dyadCount = Array.isArray(dyadDoc.flashpoint_dyads) ? dyadDoc.flashpoint_dyads.length : 0;
  if (dyadCount === 0) {
    failures.push(`${DYAD_FILE}: flashpoint_dyads is missing or empty`);
  }
  if ("citation" in dyadDoc) {
    failures.push(`${DYAD_FILE}: a citation field claims an external source; use provenance_note or a pinned raw receipt`);
  }
  if (dyadDoc.dataset_id === SELF_AUTHORED_DYAD_ID) {
    const ds = datasetsById.get(SELF_AUTHORED_DYAD_ID);
    if (!ds) {
      failures.push(`${DYAD_FILE}: dataset_id ${SELF_AUTHORED_DYAD_ID} is not registered in manifest.json`);
    } else if (ds.sha256_hex !== sha256File(dyadPath)) {
      failures.push(`${DYAD_FILE}: manifest sha256_hex for ${SELF_AUTHORED_DYAD_ID} does not match the file`);
    }
  } else {
    checkVerifiedRawReceipt(dyadDoc.dataset_id, `${DYAD_FILE} (dataset_id=${dyadDoc.dataset_id})`);
  }

  if (failures.length > 0) {
    reportAndExit(failures);
  }
  console.log(
    `[PROVENANCE-GATE PASS] model_priors=${priorCount} verified_raw_backed=${verifiedEmpiricalCount} competing_unverified=0 dyads=${dyadCount} dyad_dataset=${dyadDoc.dataset_id}`
  );
}

function reportAndExit(failures) {
  console.error(`[PROVENANCE-GATE FAIL] ${failures.length} violation(s):`);
  for (const f of failures.slice(0, 25)) {
    console.error(`  - ${f}`);
  }
  if (failures.length > 25) {
    console.error(`  ... and ${failures.length - 25} more violation(s)`);
  }
  process.exit(1);
}

main();
