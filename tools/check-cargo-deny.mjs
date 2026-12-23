#!/usr/bin/env node
// D-050 / CI-T03: Pinned local container gate for cargo-deny matching Linux CI (H9).
// Runs EmbarkStudios/cargo-deny-action pinned to commit bb119f768ea239e765aeaef5769558d4f21213aa
// (p26-cargo-deny:bb119f7) against a clean git archive export or an already-exported directory.
//
// Usage:
//   node tools/check-cargo-deny.mjs [--commit <ref>]
//   node tools/check-cargo-deny.mjs --dir <exported-dir>
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const ACTION_REPO = "https://github.com/EmbarkStudios/cargo-deny-action.git";
const ACTION_COMMIT = "bb119f768ea239e765aeaef5769558d4f21213aa";
const IMAGE_TAG = "p26-cargo-deny:bb119f7";
const SUMMARY_RE =
  /advisories\s+(ok|FAILED),\s*bans\s+(ok|FAILED),\s*licenses\s+(ok|FAILED),\s*sources\s+(ok|FAILED)/;
const ANSI_RE = /\x1b\[[0-9;]*[A-Za-z]/g;

function usageError(msg) {
  console.error(`[CARGO-DENY-GATE USAGE] ${msg}`);
  console.error("Usage: node tools/check-cargo-deny.mjs [--commit <ref> | --dir <exported-dir>]");
  process.exit(2);
}

function parseArgs(argv) {
  let commitRef = null;
  let dirPath = null;

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--commit") {
      if (commitRef !== null) {
        usageError("Duplicate --commit flag");
      }
      if (dirPath !== null) {
        usageError("Cannot combine --commit and --dir");
      }
      const next = argv[i + 1];
      if (!next || next.startsWith("--")) {
        usageError("Missing value after --commit");
      }
      commitRef = next;
      i += 1;
    } else if (arg === "--dir") {
      if (dirPath !== null) {
        usageError("Duplicate --dir flag");
      }
      if (commitRef !== null) {
        usageError("Cannot combine --commit and --dir");
      }
      const next = argv[i + 1];
      if (!next || next.startsWith("--")) {
        usageError("Missing value after --dir");
      }
      dirPath = next;
      i += 1;
    } else {
      usageError(`Unknown argument: ${arg}`);
    }
  }

  if (commitRef !== null && dirPath !== null) {
    usageError("Cannot combine --commit and --dir");
  }

  if (dirPath !== null) {
    return { mode: "dir", dirPath };
  }
  return { mode: "commit", commitRef: commitRef ?? "HEAD" };
}

function runCmd(cmd, args, opts = {}) {
  return spawnSync(cmd, args, {
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    ...opts,
  });
}

function checkDockerDaemon() {
  const res = runCmd("docker", ["info", "--format", "{{.ServerVersion}}"]);
  if (res.error || res.status !== 0) {
    const detail = (res.stderr || res.stdout || res.error?.message || "docker info failed").trim();
    console.error(
      "[CARGO-DENY-GATE NOT-RUN] Docker daemon is not running; Gate 11 requires Docker Desktop / engine running (OD-5 blocks G-SHIP-GATE)"
    );
    if (detail) {
      console.error(`Docker detail: ${detail}`);
    }
    process.exit(1);
  }
  return (res.stdout || "").trim();
}

function ensurePinnedImage() {
  const inspect = runCmd("docker", ["image", "inspect", IMAGE_TAG]);
  if (!inspect.error && inspect.status === 0) {
    return;
  }

  const cloneDir = fs.mkdtempSync(path.join(os.tmpdir(), "p26-cda-"));
  try {
    console.log(`[CARGO-DENY-GATE] Building pinned image ${IMAGE_TAG} from ${ACTION_COMMIT}...`);
    const cloneRes = runCmd("git", [
      "clone",
      "--no-checkout",
      "-c",
      "core.autocrlf=false",
      ACTION_REPO,
      cloneDir,
    ]);
    if (cloneRes.error || cloneRes.status !== 0) {
      throw new Error(
        `git clone failed: ${(cloneRes.stderr || cloneRes.stdout || cloneRes.error?.message || "").trim()}`
      );
    }

    const checkoutRes = runCmd(
      "git",
      ["-C", cloneDir, "-c", "core.autocrlf=false", "checkout", ACTION_COMMIT],
      {}
    );
    if (checkoutRes.error || checkoutRes.status !== 0) {
      throw new Error(
        `git checkout ${ACTION_COMMIT} failed: ${(checkoutRes.stderr || checkoutRes.stdout || checkoutRes.error?.message || "").trim()}`
      );
    }

    const buildRes = runCmd("docker", ["build", "-t", IMAGE_TAG, cloneDir]);
    if (buildRes.error || buildRes.status !== 0) {
      throw new Error(
        `docker build failed: ${(buildRes.stderr || buildRes.stdout || buildRes.error?.message || "").trim()}`
      );
    }
  } finally {
    fs.rmSync(cloneDir, { recursive: true, force: true });
  }
}

function exportCommit(commitRef) {
  const exportDir = fs.mkdtempSync(path.join(os.tmpdir(), "p26-exp-"));
  const tarPath = `${exportDir}.tar`;
  try {
    const archRes = runCmd("git", [
      "archive",
      "--format=tar",
      `--output=${tarPath}`,
      commitRef,
    ]);
    if (archRes.error || archRes.status !== 0) {
      throw new Error(
        `git archive ${commitRef} failed: ${(archRes.stderr || archRes.stdout || archRes.error?.message || "").trim()}`
      );
    }

    const tarRes = runCmd("tar", ["-xf", tarPath, "-C", exportDir]);
    if (tarRes.error || tarRes.status !== 0) {
      throw new Error(
        `tar extract failed: ${(tarRes.stderr || tarRes.stdout || tarRes.error?.message || "").trim()}`
      );
    }
    return exportDir;
  } catch (err) {
    fs.rmSync(exportDir, { recursive: true, force: true });
    throw err;
  } finally {
    fs.rmSync(tarPath, { force: true });
  }
}

function formatCounts(countsMap) {
  const entries = [...countsMap.entries()].sort((a, b) => a[0].localeCompare(b[0]));
  if (entries.length === 0) {
    return "none";
  }
  return entries.map(([code, n]) => `${code}=${n}`).join(", ");
}

function tallyDiagnostics(cleanOutput) {
  const errorCounts = new Map();
  const warningCounts = new Map();
  const diagRe = /^(error|warning)\[([A-Za-z0-9_-]+)\]/gm;
  let match;
  while ((match = diagRe.exec(cleanOutput)) !== null) {
    const kind = match[1];
    const code = match[2];
    const target = kind === "error" ? errorCounts : warningCounts;
    target.set(code, (target.get(code) || 0) + 1);
  }
  return { errorCounts, warningCounts };
}

function main() {
  const parsed = parseArgs(process.argv.slice(2));
  checkDockerDaemon();

  let mountDir;
  let shouldCleanupMount = false;

  try {
    if (parsed.mode === "dir") {
      mountDir = path.resolve(parsed.dirPath);
      if (!fs.existsSync(mountDir) || !fs.statSync(mountDir).isDirectory()) {
        console.error(`[CARGO-DENY-GATE FAIL] Export directory not found: ${mountDir}`);
        process.exitCode = 1;
        return;
      }
      if (
        !fs.existsSync(path.join(mountDir, "Cargo.toml")) ||
        !fs.existsSync(path.join(mountDir, "deny.toml"))
      ) {
        console.error(
          `[CARGO-DENY-GATE FAIL] Directory must contain Cargo.toml and deny.toml: ${mountDir}`
        );
        process.exitCode = 1;
        return;
      }
    } else {
      mountDir = exportCommit(parsed.commitRef);
      shouldCleanupMount = true;
    }

    ensurePinnedImage();

    const containerRes = runCmd("docker", [
      "run",
      "--rm",
      "-v",
      `${mountDir}:/github/workspace`,
      "-w",
      "/github/workspace",
      IMAGE_TAG,
      "",
      "",
      "",
      "",
      "--log-level",
      "warn",
      "--manifest-path",
      "./Cargo.toml",
      "--all-features",
      "check",
    ]);

    const combinedRaw = `${containerRes.stdout || ""}\n${containerRes.stderr || ""}`;
    const cleanOutput = combinedRaw.replace(ANSI_RE, "");
    const summaryMatch = cleanOutput.match(SUMMARY_RE);
    const { errorCounts, warningCounts } = tallyDiagnostics(cleanOutput);
    const totalErrors = [...errorCounts.values()].reduce((acc, n) => acc + n, 0);

    const summaryLine = summaryMatch
      ? summaryMatch[0].replace(/\s+/g, " ")
      : "MISSING_SUMMARY_LINE";
    console.log(`cargo-deny summary: ${summaryLine}`);
    console.log(`error counts: ${formatCounts(errorCounts)}`);
    console.log(`warning counts: ${formatCounts(warningCounts)}`);

    const allOk =
      summaryMatch !== null &&
      summaryMatch[1] === "ok" &&
      summaryMatch[2] === "ok" &&
      summaryMatch[3] === "ok" &&
      summaryMatch[4] === "ok";

    if (
      containerRes.error ||
      containerRes.status !== 0 ||
      !allOk ||
      totalErrors > 0
    ) {
      const exitStatus = containerRes.status ?? 1;
      console.error(
        `[CARGO-DENY-GATE FAIL] status=${exitStatus} summary="${summaryLine}" total_errors=${totalErrors}`
      );
      if (!summaryMatch) {
        const tail = cleanOutput.trim().split(/\r?\n/).slice(-30).join("\n");
        if (tail) {
          console.error(tail);
        }
      }
      process.exitCode = 1;
      return;
    }

    console.log(`[CARGO-DENY-GATE PASS] ${summaryLine}`);
  } catch (err) {
    console.error(`[CARGO-DENY-GATE FAIL] ${err instanceof Error ? err.message : String(err)}`);
    process.exitCode = 1;
  } finally {
    if (shouldCleanupMount && mountDir) {
      fs.rmSync(mountDir, { recursive: true, force: true });
    }
  }
}

main();
