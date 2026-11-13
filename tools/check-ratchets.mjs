import fs from "node:fs";
import path from "node:path";
import { execFileSync } from "node:child_process";

const ROOT = process.cwd();
const THRESHOLDS_PATH = path.join(ROOT, ".quality", "thresholds.json");

function normalizeRel(absPath) {
  return path.relative(ROOT, absPath).split(path.sep).join("/");
}

function countLines(absPath) {
  const raw = fs.readFileSync(absPath, "utf8");
  if (raw.length === 0) return 0;
  return raw.replace(/\r?\n$/, "").split(/\r?\n/).length;
}

function walkFiles(dirAbs, out = []) {
  if (!fs.existsSync(dirAbs)) return out;
  const entries = fs.readdirSync(dirAbs, { withFileTypes: true });
  entries.sort((a, b) => a.name.localeCompare(b.name));
  for (const entry of entries) {
    const full = path.join(dirAbs, entry.name);
    if (entry.isDirectory()) {
      walkFiles(full, out);
    } else if (entry.isFile()) {
      out.push(full);
    }
  }
  return out;
}

function classifySourceFiles() {
  const logic = [];
  const view = [];

  for (const top of ["crates", "services", "apps", "packages"]) {
    const all = walkFiles(path.join(ROOT, top));
    for (const abs of all) {
      const rel = normalizeRel(abs);
      if (
        rel.startsWith("packages/schemas/src/generated/") ||
        rel.startsWith("packages/schemas/ts/generated/") ||
        rel.includes("/dist/") ||
        rel.includes("/node_modules/") ||
        rel.includes("/target/") ||
        rel.includes("/gen/")
      ) {
        continue;
      }

      const isSourceExt = /\.(rs|ts|tsx)$/.test(rel) && !rel.endsWith(".d.ts");
      if (!isSourceExt) continue;

      // Only classify production src/ and ts/ trees (not integration tests/ or build.rs)
      if (
        /^packages\/(ui-client|symbology-msdl)\/src\/.+\.(ts|tsx)$/.test(rel)
      ) {
        view.push(abs);
      } else if (
        /^(crates|services|apps)\/[^/]+\/src\/.+\.rs$/.test(rel) ||
        /^packages\/schemas\/(src|ts)\/.+\.(rs|ts)$/.test(rel)
      ) {
        logic.push(abs);
      }
    }
  }

  return { logic, view };
}

function computeP75(values) {
  if (values.length === 0) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  const idx = Math.min(sorted.length - 1, Math.floor(0.75 * sorted.length));
  return sorted[idx];
}

function countWorkspaceRustTests() {
  let count = 0;
  for (const top of ["crates", "services", "apps", "packages/schemas"]) {
    for (const abs of walkFiles(path.join(ROOT, top))) {
      const rel = normalizeRel(abs);
      if (!rel.endsWith(".rs") || rel.startsWith("packages/schemas/src/generated/")) {
        continue;
      }
      const txt = fs.readFileSync(abs, "utf8");
      const matches = txt.match(/#\[(?:tokio::)?test(?:\([^\]]*\))?\]/g);
      if (matches) count += matches.length;
    }
  }
  return count;
}

function main() {
  if (!fs.existsSync(THRESHOLDS_PATH)) {
    console.error(`[RATCHET FAIL] Missing thresholds config at ${THRESHOLDS_PATH}`);
    process.exit(1);
  }

  const config = JSON.parse(fs.readFileSync(THRESHOLDS_PATH, "utf8"));
  const { logic, view } = classifySourceFiles();
  const failures = [];

  const classMap = {
    Logic: logic,
    View: view,
  };

  for (const [className, files] of Object.entries(classMap)) {
    const spec = config.classes?.[className]?.max_lines;
    if (!spec) {
      failures.push(`Missing class definition for ${className}.max_lines`);
      continue;
    }

    const { T, N, H, last_p75: lastP75, per_file_baselines: baselines = {} } = spec;
    if (N < T || N > H) {
      failures.push(`${className}.max_lines N=${N} violates clamp bounds [${T}, ${H}]`);
    }

    const counts = [];
    const seenFiles = new Set();
    let filesOverN = 0;

    for (const abs of files) {
      const rel = normalizeRel(abs);
      seenFiles.add(rel);
      const lines = countLines(abs);
      counts.push(lines);

      if (lines > N) {
        filesOverN += 1;
        if (Object.prototype.hasOwnProperty.call(baselines, rel)) {
          const bf = baselines[rel];
          if (lines > bf) {
            failures.push(
              `${className} baseline regression: ${rel} has ${lines} lines > B_f=${bf} (N=${N})`
            );
          }
        } else {
          failures.push(
            `${className} new-code limit violation: ${rel} has ${lines} lines > N=${N}`
          );
        }
      } else if (Object.prototype.hasOwnProperty.call(baselines, rel)) {
        failures.push(
          `${className} stale baseline: ${rel} (${lines} lines) now meets N=${N}; remove its B_f=${baselines[rel]} entry`
        );
      }
    }

    for (const baseRel of Object.keys(baselines)) {
      if (!seenFiles.has(baseRel)) {
        failures.push(`${className} orphan baseline entry for missing file: ${baseRel}`);
      }
    }

    const p75 = computeP75(counts);
    const delta = typeof lastP75 === "number" ? p75 - lastP75 : 0;
    const trend = delta === 0 ? "steady (0)" : delta < 0 ? `improved (${delta})` : `up (+${delta})`;

    console.log(
      `[RATCHET] class=${className} metric=max_lines files=${counts.length} T=${T} N=${N} H=${H} current_p75=${p75} files_over_N=${filesOverN} trend=${trend}`
    );
  }

  // NFR budgets (P-5 / ENGINEERING_METHODS 4.6.3 #7)
  const nfr = config.nfr_budgets ?? {};

  // 1. UI bundle size budgets (D-018: initial entry JS + total JS across lazy chunks)
  const indexHtmlPath = path.join(ROOT, "packages", "ui-client", "dist", "index.html");
  const assetsDir = path.join(ROOT, "packages", "ui-client", "dist", "assets");
  if (!fs.existsSync(assetsDir) || !fs.existsSync(indexHtmlPath)) {
    failures.push("Missing packages/ui-client/dist/index.html or dist/assets (run `pnpm -r build` before check-ratchets)");
  } else {
    const jsFiles = fs.readdirSync(assetsDir).filter((f) => f.endsWith(".js"));
    if (jsFiles.length === 0) {
      failures.push("No .js bundle found in packages/ui-client/dist/assets");
    } else {
      const indexHtml = fs.readFileSync(indexHtmlPath, "utf8");
      const initialAssetNames = new Set();
      for (const m of indexHtml.matchAll(/<(?:script[^>]+type=["']module["'][^>]+src|link[^>]+rel=["']modulepreload["'][^>]+href)=["']([^"']+\.js)["']/g)) {
        const base = path.posix.basename(m[1]);
        if (fs.existsSync(path.join(assetsDir, base))) {
          initialAssetNames.add(base);
        }
      }
      if (initialAssetNames.size === 0) {
        failures.push("Could not resolve initial module .js chunk from packages/ui-client/dist/index.html");
      }
      const initialBytes = [...initialAssetNames].reduce(
        (acc, f) => acc + fs.statSync(path.join(assetsDir, f)).size,
        0
      );
      const totalBytes = jsFiles.reduce(
        (acc, f) => acc + fs.statSync(path.join(assetsDir, f)).size,
        0
      );
      const initialCeil = nfr.ui_initial_js_max_bytes ?? nfr.ui_bundle_js_max_bytes;
      const totalCeil = nfr.ui_total_js_max_bytes ?? nfr.ui_bundle_js_max_bytes;
      console.log(
        `[RATCHET] nfr=ui_initial_js_bytes measured=${initialBytes} ceiling=${initialCeil} chunks=${initialAssetNames.size}`
      );
      console.log(
        `[RATCHET] nfr=ui_total_js_bytes measured=${totalBytes} ceiling=${totalCeil} chunks=${jsFiles.length}`
      );
      if (initialBytes > initialCeil) {
        failures.push(
          `UI initial JS payload ${initialBytes} B exceeds ceiling ${initialCeil} B`
        );
      }
      if (totalBytes > totalCeil) {
        failures.push(
          `UI total JS chunks ${totalBytes} B exceeds ceiling ${totalCeil} B`
        );
      }
    }
  }

  // 2. Workspace #[test] floor
  const rustTestCount = countWorkspaceRustTests();
  console.log(
    `[RATCHET] nfr=workspace_rust_tests measured=${rustTestCount} floor=${nfr.workspace_test_pass_floor}`
  );
  if (rustTestCount < nfr.workspace_test_pass_floor) {
    failures.push(
      `Workspace Rust #[test] count ${rustTestCount} dropped below floor ${nfr.workspace_test_pass_floor}`
    );
  }

  // 3. Handwritten unsafe ceiling (must be 0)
  let unsafeHits = 0;
  for (const top of ["crates", "services", "apps", "packages/schemas"]) {
    for (const abs of walkFiles(path.join(ROOT, top))) {
      const rel = normalizeRel(abs);
      if (!rel.endsWith(".rs") || rel.startsWith("packages/schemas/src/generated/")) {
        continue;
      }
      const txt = fs.readFileSync(abs, "utf8");
      if (/\bunsafe\b/.test(txt)) {
        unsafeHits += 1;
        failures.push(`Handwritten unsafe keyword detected in ${rel}`);
      }
    }
  }
  console.log(
    `[RATCHET] nfr=handwritten_unsafe_files measured=${unsafeHits} ceiling=${nfr.handwritten_unsafe_max}`
  );

  // 4. Em-dash ceiling across tracked files (P-8)
  const trackedRaw = execFileSync("git", ["ls-files"], {
    cwd: ROOT,
    encoding: "utf8",
  });
  let emDashFiles = 0;
  for (const rel of trackedRaw.split(/\r?\n/).filter(Boolean)) {
    if (/\.(png|ico|lock)$/.test(rel)) continue;
    const abs = path.join(ROOT, rel);
    if (!fs.existsSync(abs)) continue;
    const txt = fs.readFileSync(abs, "utf8");
    if (txt.includes("\u2014")) {
      emDashFiles += 1;
      failures.push(`Em-dash (U+2014) detected in tracked file ${rel}`);
    }
  }
  console.log(
    `[RATCHET] nfr=em_dash_tracked_files measured=${emDashFiles} ceiling=${nfr.em_dash_max}`
  );

  if (failures.length > 0) {
    console.error(`[RATCHET FAIL] ${failures.length} violation(s):`);
    for (const msg of failures) {
      console.error(`  - ${msg}`);
    }
    process.exit(1);
  }

  console.log("[RATCHET PASS] All D-H13 code-health and P-5 NFR ratchets satisfied.");
}

main();
