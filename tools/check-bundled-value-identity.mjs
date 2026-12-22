#!/usr/bin/env node
// D-049 / PV-T08: read-only audit tool. Proves that between a git ref and the working tree the
// bundled data changed only in its provenance labels: every number, name and coordinate is identical
// once source_id, locator, confidence, tier and competing_estimates are set aside. Writes nothing.
//
// Run: node tools/check-bundled-value-identity.mjs <git-ref>
// Example: node tools/check-bundled-value-identity.mjs 3f04ac6   (the commit before D-048)
import { execFileSync } from "node:child_process";
import fs from "node:fs";

const ref = process.argv[2];
if (!ref) {
  console.error("Usage: node tools/check-bundled-value-identity.mjs <git-ref>");
  process.exit(2);
}
const LABELS = ["source_id", "locator", "confidence", "tier"];
const DYAD_FILES = ["flashpoint_dyads.json", "ucdp_dyad_summary.json"];

function atRef(file) {
  try {
    const out = execFileSync("git", ["show", `${ref}:data/bundled/${file}`], {
      maxBuffer: 256 * 1024 * 1024,
      stdio: ["ignore", "pipe", "ignore"],
    });
    return JSON.parse(out.toString("utf8"));
  } catch {
    return null;
  }
}

function atHead(file) {
  const p = `data/bundled/${file}`;
  return fs.existsSync(p) ? JSON.parse(fs.readFileSync(p, "utf8")) : null;
}

// Drops provenance labels and competing estimates, keeps every other field.
function strip(node) {
  if (Array.isArray(node)) return node.map(strip);
  if (!node || typeof node !== "object") return node;
  const out = {};
  for (const [k, v] of Object.entries(node)) {
    if (k === "competing_estimates") continue;
    if ("source_id" in node && LABELS.includes(k)) continue;
    out[k] = strip(v);
  }
  return out;
}

const labelChanges = {};
let attributed = 0;
function countLabelChanges(a, b) {
  if (Array.isArray(a)) return a.forEach((x, i) => countLabelChanges(x, b?.[i]));
  if (!a || typeof a !== "object") return;
  if ("source_id" in a && b && "source_id" in b) {
    attributed += 1;
    for (const k of LABELS) {
      if (a[k] !== b[k]) labelChanges[k] = (labelChanges[k] ?? 0) + 1;
    }
  }
  for (const [k, v] of Object.entries(a)) {
    if (k !== "competing_estimates") countLabelChanges(v, b?.[k]);
  }
}

let failures = 0;
for (const file of ["countries_tier_b.json", "force_inventories_seed.json"]) {
  const a = atRef(file);
  const b = atHead(file);
  if (!a || !b) {
    console.log(`${file}: missing at ${a ? "working tree" : ref}`);
    failures += 1;
    continue;
  }
  const key = (r) => `${r.iso3}:${r.as_of_year}`;
  const byKey = new Map(b.map((r) => [key(r), r]));
  const differing = [];
  for (const r of a) {
    const o = byKey.get(key(r));
    if (!o || JSON.stringify(strip(r)) !== JSON.stringify(strip(o))) differing.push(key(r));
    else countLabelChanges(r, o);
  }
  const competing = (rows) => rows.reduce((n, r) => n + (r.competing_estimates?.length ?? 0), 0);
  console.log(
    `${file}: records ${a.length} -> ${b.length}; identical apart from labels: ${a.length - differing.length}; differing: ${differing.length}; competing_estimates ${competing(a)} -> ${competing(b)}`
  );
  if (differing.length > 0 || a.length !== b.length) {
    failures += 1;
    console.log(`  differing records: ${differing.slice(0, 8).join(", ")}`);
  }
}

const dyadsAt = (read) => DYAD_FILES.map(read).find(Boolean)?.flashpoint_dyads ?? null;
const dyadsRef = dyadsAt(atRef);
const dyadsHead = dyadsAt(atHead);
const dyadsSame = dyadsRef !== null && JSON.stringify(dyadsRef) === JSON.stringify(dyadsHead);
console.log(`flashpoint_dyads: ${dyadsRef?.length ?? 0} -> ${dyadsHead?.length ?? 0}; identical: ${dyadsSame}`);
if (!dyadsSame) failures += 1;

console.log(`attributed objects compared: ${attributed}; label fields changed: ${JSON.stringify(labelChanges)}`);
if (failures > 0) {
  console.error(`[VALUE-IDENTITY FAIL] values differ between ${ref} and the working tree`);
  process.exit(1);
}
console.log(`[VALUE-IDENTITY PASS] only provenance labels and competing_estimates differ from ${ref}`);
