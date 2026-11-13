import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { execFileSync } from "node:child_process";

const ROOT = process.cwd();
const RELEASE_DIR = path.join(ROOT, "target", "release");
const BUNDLE_DIR = path.join(ROOT, "target", "release-bundle");

function sha256File(absPath) {
  const hash = crypto.createHash("sha256");
  hash.update(fs.readFileSync(absPath));
  return hash.digest("hex");
}

function copyDirRecursive(srcDir, dstDir) {
  fs.mkdirSync(dstDir, { recursive: true });
  const entries = fs.readdirSync(srcDir, { withFileTypes: true });
  entries.sort((a, b) => a.name.localeCompare(b.name));
  for (const entry of entries) {
    const srcPath = path.join(srcDir, entry.name);
    const dstPath = path.join(dstDir, entry.name);
    if (entry.isDirectory()) {
      copyDirRecursive(srcPath, dstPath);
    } else if (entry.isFile()) {
      fs.copyFileSync(srcPath, dstPath);
    }
  }
}

function collectBundleFiles(dirAbs, out = []) {
  const entries = fs.readdirSync(dirAbs, { withFileTypes: true });
  entries.sort((a, b) => a.name.localeCompare(b.name));
  for (const entry of entries) {
    const full = path.join(dirAbs, entry.name);
    if (entry.isDirectory()) {
      collectBundleFiles(full, out);
    } else if (entry.isFile()) {
      out.push(full);
    }
  }
  return out;
}

function readWorkspaceVersion() {
  const cargoToml = fs.readFileSync(path.join(ROOT, "Cargo.toml"), "utf8");
  const match = cargoToml.match(/^version\s*=\s*"([^"]+)"/m);
  if (!match) {
    throw new Error("Unable to parse workspace version from Cargo.toml");
  }
  return match[1];
}

function main() {
  const exeSuffix = process.platform === "win32" ? ".exe" : "";
  const gatewayOnly = process.argv.includes("--gateway-only");
  const requiredBins = gatewayOnly
    ? [`cloud-gateway${exeSuffix}`]
    : [`cloud-gateway${exeSuffix}`, `desktop-tauri${exeSuffix}`];

  for (const binName of requiredBins) {
    const binPath = path.join(RELEASE_DIR, binName);
    if (!fs.existsSync(binPath)) {
      console.error(
        `[RELEASE FAIL] Missing prebuilt release binary ${binPath}. Build once via cargo build --release before promotion (R-VERSIONED).`
      );
      process.exit(1);
    }
  }

  const uiDistDir = path.join(ROOT, "packages", "ui-client", "dist");
  if (!fs.existsSync(path.join(uiDistDir, "index.html"))) {
    console.error(
      "[RELEASE FAIL] Missing packages/ui-client/dist/index.html. Run pnpm -r build before promotion."
    );
    process.exit(1);
  }

  fs.rmSync(BUNDLE_DIR, { recursive: true, force: true });
  const binOutDir = path.join(BUNDLE_DIR, "bin");
  fs.mkdirSync(binOutDir, { recursive: true });

  for (const binName of requiredBins) {
    fs.copyFileSync(path.join(RELEASE_DIR, binName), path.join(binOutDir, binName));
  }

  copyDirRecursive(uiDistDir, path.join(BUNDLE_DIR, "ui-dist"));
  copyDirRecursive(
    path.join(ROOT, "packages", "schemas", "flatbuffers"),
    path.join(BUNDLE_DIR, "schemas", "flatbuffers")
  );
  copyDirRecursive(
    path.join(ROOT, "packages", "schemas", "json"),
    path.join(BUNDLE_DIR, "schemas", "json")
  );
  copyDirRecursive(
    path.join(ROOT, "data", "bundled"),
    path.join(BUNDLE_DIR, "data", "bundled")
  );

  const bundleFiles = collectBundleFiles(BUNDLE_DIR);
  const artifacts = bundleFiles.map((abs) => {
    const rel = path.relative(BUNDLE_DIR, abs).split(path.sep).join("/");
    return {
      path: rel,
      size_bytes: fs.statSync(abs).size,
      sha256: sha256File(abs),
    };
  });
  artifacts.sort((a, b) => a.path.localeCompare(b.path));

  const sumsLines = artifacts.map((a) => `${a.sha256}  ${a.path}`).join("\n") + "\n";
  const sumsPath = path.join(BUNDLE_DIR, "SHA256SUMS.txt");
  fs.writeFileSync(sumsPath, sumsLines, "utf8");

  const gitCommit = execFileSync("git", ["rev-parse", "HEAD"], {
    cwd: ROOT,
    encoding: "utf8",
  }).trim();
  const gitPorcelain = execFileSync("git", ["status", "--porcelain"], {
    cwd: ROOT,
    encoding: "utf8",
  }).trim();

  const manifest = {
    schema_version: "1.0.0",
    decision_ref: "D-011 / R-VERSIONED",
    project: "polemos",
    version: readWorkspaceVersion(),
    git_commit: gitCommit,
    git_tree_clean: gitPorcelain.length === 0,
    platform: `${process.platform}-${process.arch}`,
    artifact_count: artifacts.length,
    sha256sums_digest: sha256File(sumsPath),
    artifacts,
  };

  const manifestPath = path.join(BUNDLE_DIR, "release-manifest.json");
  fs.writeFileSync(manifestPath, JSON.stringify(manifest, null, 2) + "\n", "utf8");

  // Self-verify SHA256SUMS.txt round-trip integrity before succeeding
  const verifyLines = fs
    .readFileSync(sumsPath, "utf8")
    .split(/\r?\n/)
    .filter(Boolean);
  for (const line of verifyLines) {
    const [expectedHex, relPath] = line.split("  ");
    const actualHex = sha256File(path.join(BUNDLE_DIR, relPath));
    if (expectedHex !== actualHex) {
      console.error(`[RELEASE FAIL] Checksum mismatch for ${relPath}`);
      process.exit(1);
    }
  }

  console.log(
    `[RELEASE PASS] Packaged ${artifacts.length} verified artifacts into target/release-bundle (SHA256SUMS=${manifest.sha256sums_digest})`
  );
}

main();
