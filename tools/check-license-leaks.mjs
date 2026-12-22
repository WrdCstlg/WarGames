import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { execFileSync } from "node:child_process";

const ROOT = process.cwd();
const BUNDLED_DIR = path.join(ROOT, "data", "bundled");
const MANIFEST_PATH = path.join(BUNDLED_DIR, "manifest.json");
const RELEASE_BUNDLE_DIR = path.join(ROOT, "target", "release-bundle");

const BUNDLED_DATASET_FILE_MAP = {
  "SRC-CIA-WFB-2026": "countries_tier_b.json",
  "SRC-WDI-MACRO": "countries_tier_b.json",
  "SRC-NE-110M": "countries_tier_b.json",
  "SRC-NATO-COMMUNIQUE-2025": "countries_tier_b.json",
  "SRC-FAS-DETERRENCE-CTX": "countries_tier_b.json",
  "SRC-POLEMOS-MODEL-PRIOR": "countries_tier_b.json",
  "SRC-USGOV-CRS-DOD": "force_inventories_seed.json",
  "SRC-DIA-MILPOWER": "force_inventories_seed.json",
  "SRC-MOD-WHITEPAPERS-2025": "force_inventories_seed.json",
  "SRC-UNROCA-UNODA": "force_inventories_seed.json",
  "SRC-POLEMOS-SCENARIO-HINTS": "flashpoint_dyads.json",
};

const BANNED_BUNDLED_DATA_MARKERS = [
  "NON_COMMERCIAL_RESTRICTED",
  "PROPRIETARY_SUBSCRIPTION",
  "PERMISSION_REQUIRED",
  "\"LOCAL_IMPORT\"",
  "\"INSTITUTION_IMPORT\"",
  "MS.MIL.TOTL.P1",
  "MS.MIL.XPND",
];

function sha256File(absPath) {
  const bytes = fs.readFileSync(absPath);
  return crypto.createHash("sha256").update(bytes).digest("hex");
}

function main() {
  const failures = [];

  // 1. Zero git-tracked files under data/local/ (GWS-2)
  const tracked = execFileSync("git", ["ls-files"], { cwd: ROOT, encoding: "utf8" })
    .split(/\r?\n/)
    .filter(Boolean);
  for (const rel of tracked) {
    if (rel.startsWith("data/local/")) {
      failures.push(`Prohibited Tier L file tracked by git under data/local/: ${rel}`);
    }
  }

  // 2. Verify data/bundled/manifest.json & every physical file in data/bundled/
  if (!fs.existsSync(MANIFEST_PATH)) {
    failures.push("Missing data/bundled/manifest.json");
  } else {
    const manifest = JSON.parse(fs.readFileSync(MANIFEST_PATH, "utf8"));
    const datasets = Array.isArray(manifest.datasets) ? manifest.datasets : [];
    if (datasets.length === 0) {
      failures.push("data/bundled/manifest.json contains zero dataset entries");
    }

    const allowedBundledFiles = new Set(["manifest.json"]);
    for (const ds of datasets) {
      if (ds.commercial_build_allowed !== false) {
        failures.push(
          `Dataset ${ds.dataset_id} violates D-016 / SL-15: commercial_build_allowed must be false`
        );
      }
      if (ds.storage_scope === "BUNDLED") {
        if (ds.redistribution_allowed !== true) {
          failures.push(`BUNDLED dataset ${ds.dataset_id} must set redistribution_allowed=true`);
        }
        if (
          ds.license_tier !== "PUBLIC_DOMAIN" &&
          ds.license_tier !== "CC_BY" &&
          ds.license_tier !== "CC0"
        ) {
          failures.push(
            `BUNDLED dataset ${ds.dataset_id} has disallowed license_tier=${ds.license_tier}`
          );
        }
        const mappedFile = BUNDLED_DATASET_FILE_MAP[ds.dataset_id];
        if (!mappedFile) {
          failures.push(`Unmapped BUNDLED dataset_id in manifest.json: ${ds.dataset_id}`);
        } else {
          allowedBundledFiles.add(mappedFile);
          const targetAbs = path.join(BUNDLED_DIR, mappedFile);
          if (!fs.existsSync(targetAbs)) {
            failures.push(`Missing bundled file ${mappedFile} for ${ds.dataset_id}`);
          } else {
            const actualSha = sha256File(targetAbs);
            if (actualSha !== ds.sha256_hex) {
              failures.push(
                `SHA-256 mismatch on ${mappedFile} for ${ds.dataset_id}: expected ${ds.sha256_hex}, measured ${actualSha}`
              );
            }
          }
        }
      } else if (ds.storage_scope === "LOCAL_ONLY") {
        if (ds.redistribution_allowed !== false) {
          failures.push(`LOCAL_ONLY dataset ${ds.dataset_id} must set redistribution_allowed=false`);
        }
      } else {
        failures.push(`Unknown storage_scope=${ds.storage_scope} on ${ds.dataset_id}`);
      }
    }

    for (const entry of fs.readdirSync(BUNDLED_DIR, { withFileTypes: true })) {
      if (!entry.isFile()) {
        failures.push(`Unexpected subdirectory inside data/bundled/: ${entry.name}`);
        continue;
      }
      if (!allowedBundledFiles.has(entry.name)) {
        failures.push(`Unregistered file inside data/bundled/: ${entry.name}`);
        continue;
      }
      if (entry.name === "manifest.json") continue;
      const raw = fs.readFileSync(path.join(BUNDLED_DIR, entry.name), "utf8");
      for (const marker of BANNED_BUNDLED_DATA_MARKERS) {
        if (raw.includes(marker)) {
          failures.push(
            `Restricted license/tier marker ${marker} detected inside data/bundled/${entry.name}`
          );
        }
      }
    }

    if (fs.existsSync(RELEASE_BUNDLE_DIR)) {
      const leakLocalDir = path.join(RELEASE_BUNDLE_DIR, "data", "local");
      if (fs.existsSync(leakLocalDir)) {
        failures.push("Prohibited data/local directory found inside target/release-bundle");
      }
      const relBundledDir = path.join(RELEASE_BUNDLE_DIR, "data", "bundled");
      if (fs.existsSync(relBundledDir)) {
        for (const entry of fs.readdirSync(relBundledDir, { withFileTypes: true })) {
          if (!entry.isFile() || !allowedBundledFiles.has(entry.name)) {
            failures.push(`Unregistered file inside target/release-bundle/data/bundled/: ${entry.name}`);
            continue;
          }
          if (entry.name === "manifest.json") continue;
          const raw = fs.readFileSync(path.join(relBundledDir, entry.name), "utf8");
          for (const marker of BANNED_BUNDLED_DATA_MARKERS) {
            if (raw.includes(marker)) {
              failures.push(
                `Restricted marker ${marker} detected inside target/release-bundle/data/bundled/${entry.name}`
              );
            }
          }
        }
      }
    }
  }

  if (failures.length > 0) {
    console.error(`[LICENSE-GATE FAIL] ${failures.length} violation(s):`);
    for (const f of failures) {
      console.error(`  - ${f}`);
    }
    process.exit(1);
  }

  console.log(
    "[LICENSE-GATE PASS] Zero Tier L git leaks, exact Tier B SHA-256 parity, and D-016/D-017/D-023 redistribution rules verified."
  );
}

main();
