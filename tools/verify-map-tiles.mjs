#!/usr/bin/env node
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import ts from "typescript";

const __dirname = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(__dirname, "..");

const KNOWN_PLACEHOLDER_SIZES = new Set([2513, 2049]);
const KNOWN_PLACEHOLDER_SHA256 = new Set([
  "cc3f31364a735d9a8179af36b3db7617cdff8bdb0248654ebcc3df91607abedc",
]);

function parseImageDimensions(buf) {
  if (buf.length >= 24 && buf.subarray(0, 8).equals(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]))) {
    return { format: "PNG", width: buf.readUInt32BE(16), height: buf.readUInt32BE(20) };
  }
  if (buf.length >= 4 && buf[0] === 0xff && buf[1] === 0xd8 && buf[2] === 0xff) {
    let offset = 2;
    while (offset + 9 < buf.length) {
      if (buf[offset] !== 0xff) { offset++; continue; }
      const marker = buf[offset + 1];
      if (marker === 0xc0 || marker === 0xc1 || marker === 0xc2) {
        return { format: "JPEG", height: buf.readUInt16BE(offset + 5), width: buf.readUInt16BE(offset + 7) };
      }
      if (marker === 0xd9 || marker === 0xda) break;
      const segLen = buf.readUInt16BE(offset + 2);
      if (segLen < 2) break;
      offset += 2 + segLen;
    }
  }
  return null;
}

export function verifyTileBuffer(buf, label, isSparseOverlay = false) {
  const sha = createHash("sha256").update(buf).digest("hex");
  if (KNOWN_PLACEHOLDER_SIZES.has(buf.length) || KNOWN_PLACEHOLDER_SHA256.has(sha)) {
    throw new Error(`[TILE-REJECT] ${label}: matched watermarked CARTO placeholder signature (bytes=${buf.length}, sha256=${sha})`);
  }
  const ascii = buf.toString("latin1");
  if (ascii.includes("API KEY REQUIRED") || ascii.includes("basemaps/apikey")) {
    throw new Error(`[TILE-REJECT] ${label}: embedded API-key watermark text detected`);
  }
  const dims = parseImageDimensions(buf);
  if (!dims) {
    throw new Error(`[TILE-REJECT] ${label}: invalid PNG/JPEG magic bytes (${buf.length} B)`);
  }
  if (dims.width < 256 || dims.height < 256) {
    throw new Error(`[TILE-REJECT] ${label}: undersized tile ${dims.width}x${dims.height}`);
  }
  const minBytes = isSparseOverlay ? 300 : 3200;
  if (buf.length < minBytes) {
    throw new Error(`[TILE-REJECT] ${label}: suspiciously small payload (${buf.length} B < ${minBytes} B minimum)`);
  }
  return { ...dims, bytes: buf.length, sha256: sha };
}

const args = process.argv.slice(2);
if (args[0] === "--verify-file") {
  const target = args[1];
  if (!target) {
    console.error("Usage: node tools/verify-map-tiles.mjs --verify-file <path>");
    process.exit(2);
  }
  const buf = readFileSync(target);
  const info = verifyTileBuffer(buf, target, false);
  console.log(`[TILE-FILE PASS] ${target}: ${info.format} ${info.width}x${info.height} (${info.bytes} B)`);
  process.exit(0);
}

const catalogPath = resolve(repoRoot, "packages/ui-client/src/mapCatalog.ts");
const catalogTs = readFileSync(catalogPath, "utf8");
if (catalogTs.includes("cartocdn.com")) {
  console.error("[TILE-GATE FAIL] mapCatalog.ts still references keyless cartocdn.com endpoint");
  process.exit(1);
}
const jsCode = ts.transpileModule(catalogTs, {
  compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 },
}).outputText;
const mod = await import(`data:text/javascript;base64,${Buffer.from(jsCode, "utf8").toString("base64")}`);

if (mod.BASEMAP_CATALOG[0]?.id !== "VECTOR") {
  console.error(`[TILE-GATE FAIL] Default first basemap must be VECTOR (Offline Atlas), got ${mod.BASEMAP_CATALOG[0]?.id}`);
  process.exit(1);
}

// z=4, x=8, y=5 covers Central/Eastern Europe & Baltic Sea with rich land/coastline detail.
const z = 4, x = 8, y = 5;
const checks = [];
for (const bm of mod.BASEMAP_CATALOG) {
  if (bm.id === "VECTOR") continue;
  checks.push({ label: `basemap:${bm.id}`, url: mod.buildBasemapTileUrl(bm.id, z, x, y), overlay: false });
}
checks.push(
  { label: "overlay:DARK_LABELS", url: mod.buildLabelOverlayUrl("DARK", z, x, y), overlay: true },
  { label: "overlay:LIGHT_LABELS", url: mod.buildLabelOverlayUrl("ESRI_LIGHT", z, x, y), overlay: true },
  { label: "overlay:HYBRID_BOUNDARIES", url: mod.buildLabelOverlayUrl("ESRI_SAT", z, x, y), overlay: true },
  { label: "overlay:HILLSHADE", url: `https://services.arcgisonline.com/ArcGIS/rest/services/Elevation/World_Hillshade/MapServer/tile/${z}/${y}/${x}`, overlay: false },
  { label: "overlay:SEAMARKS", url: "https://tiles.openseamap.org/seamark/6/34/20.png", overlay: true },
);

for (const c of checks) {
  const res = await fetch(c.url, { headers: { "User-Agent": "Polemos-Cartography-Verifier/1.0" } });
  if (!res.ok) {
    console.error(`[TILE-GATE FAIL] ${c.label} HTTP ${res.status}: ${c.url}`);
    process.exit(1);
  }
  const buf = Buffer.from(await res.arrayBuffer());
  const info = verifyTileBuffer(buf, c.label, c.overlay);
  console.log(`[TILE-OK] ${c.label.padEnd(26)} ${info.format.padEnd(4)} ${info.width}x${info.height} ${String(info.bytes).padStart(7)} B`);
}

console.log(`[TILE-GATE PASS] Verified ${checks.length} live raster basemap & overlay endpoints + Offline Atlas default (zero watermarks).`);
