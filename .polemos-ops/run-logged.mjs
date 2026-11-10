#!/usr/bin/env node
import { spawn, execSync } from "node:child_process";
import { appendFileSync, mkdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import os from "node:os";

const __dirname = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(__dirname, "..");
const eventsPath = resolve(__dirname, "events.jsonl");

const args = process.argv.slice(2);
if (args.length < 2) {
  console.error("Usage: node .polemos-ops/run-logged.mjs <TASK_ID> <CMD...>");
  process.exit(2);
}

const [taskId, ...cmdParts] = args;
const cmdString = cmdParts
  .map((part) => (/\s/.test(part) && !/^".*"$/.test(part) ? `"${part.replace(/"/g, '\\"')}"` : part))
  .join(" ");

const homeDir = os.homedir();
const cargoBin = resolve(homeDir, ".cargo", "bin");
const appDataNpm = process.env.APPDATA
  ? resolve(process.env.APPDATA, "npm")
  : resolve(homeDir, "AppData", "Roaming", "npm");
const localToolsBin = resolve(repoRoot, ".tools", "bin");

const pathSep = process.platform === "win32" ? ";" : ":";
const augmentedPath = [
  cargoBin,
  appDataNpm,
  localToolsBin,
  process.env.PATH || process.env.Path || "",
].join(pathSep);

const env = {
  ...process.env,
  PATH: augmentedPath,
  Path: augmentedPath,
};

function getGitStat() {
  let dirtyFileCount = 0;
  let headSha = "UNCOMMITTED";
  try {
    const porcelain = execSync("git status --porcelain", {
      cwd: repoRoot,
      env,
      stdio: ["ignore", "pipe", "ignore"],
    })
      .toString("utf8")
      .trim();
    dirtyFileCount = porcelain ? porcelain.split(/\r?\n/).filter(Boolean).length : 0;
  } catch {
    dirtyFileCount = -1;
  }
  try {
    headSha = execSync("git rev-parse --short HEAD", {
      cwd: repoRoot,
      env,
      stdio: ["ignore", "pipe", "ignore"],
    })
      .toString("utf8")
      .trim();
  } catch {
    headSha = "UNCOMMITTED";
  }
  return { dirtyFileCount, headSha };
}

const startMs = Date.now();
const child = spawn(cmdString, {
  cwd: repoRoot,
  env,
  shell: true,
  stdio: "inherit",
});

child.on("close", (code) => {
  const durationMs = Date.now() - startMs;
  const exitCode = code ?? 1;
  const { dirtyFileCount, headSha } = getGitStat();
  const record = {
    ts: new Date().toISOString(),
    task_id: taskId,
    cmd: cmdString,
    duration_ms: durationMs,
    exit_code: exitCode,
    dirty_file_count: dirtyFileCount,
    head_sha: headSha,
  };
  mkdirSync(dirname(eventsPath), { recursive: true });
  appendFileSync(eventsPath, `${JSON.stringify(record)}\n`, "utf8");
  process.exit(exitCode);
});
