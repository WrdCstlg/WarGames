#!/usr/bin/env node
// Deterministic Project Polemos C4ISR multi-resolution PNG + Win32 ICO generator (D-026 / GW-T09).
// Zero external dependencies; bit-exact across platforms via IEEE CRC-32 and fixed zlib level 9.

import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import crypto from "node:crypto";
import { fileURLToPath } from "node:url";

const REPO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const ICONS_DIR = path.join(REPO_ROOT, "apps", "desktop-tauri", "icons");

const CRC_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n += 1) {
    let c = n;
    for (let k = 0; k < 8; k += 1) {
      c = (c & 1) !== 0 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    }
    table[n] = c >>> 0;
  }
  return table;
})();

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i += 1) {
    c = CRC_TABLE[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  }
  return (c ^ 0xffffffff) >>> 0;
}

function pngChunk(typeAscii, dataBuf) {
  const typeBuf = Buffer.from(typeAscii, "ascii");
  const lenBuf = Buffer.alloc(4);
  lenBuf.writeUInt32BE(dataBuf.length, 0);
  const crcInput = Buffer.concat([typeBuf, dataBuf]);
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc32(crcInput), 0);
  return Buffer.concat([lenBuf, typeBuf, dataBuf, crcBuf]);
}

function encodeRgbaPng(size, rgba) {
  const sig = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8; // 8-bit channel depth
  ihdr[9] = 6; // RGBA color type
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;

  const stride = size * 4;
  const raw = Buffer.alloc((stride + 1) * size);
  for (let y = 0; y < size; y += 1) {
    const rowOff = y * (stride + 1);
    raw[rowOff] = 0; // filter None
    rgba.copy(raw, rowOff + 1, y * stride, (y + 1) * stride);
  }
  const compressed = zlib.deflateSync(raw, { level: 9 });
  return Buffer.concat([
    sig,
    pngChunk("IHDR", ihdr),
    pngChunk("IDAT", compressed),
    pngChunk("IEND", Buffer.alloc(0)),
  ]);
}

function clamp01(v) {
  return v < 0 ? 0 : v > 1 ? 1 : v;
}

function blend(bg, fg, alpha) {
  const a = clamp01(alpha);
  return [
    bg[0] * (1 - a) + fg[0] * a,
    bg[1] * (1 - a) + fg[1] * a,
    bg[2] * (1 - a) + fg[2] * a,
  ];
}

function sampleIconSubpixel(nx, ny, pxWidth) {
  // Normalized coordinates nx, ny in [-1, 1], y pointing down.
  const ax = Math.abs(nx);
  const ay = Math.abs(ny);
  const cornerR = 0.34;
  const qx = Math.max(ax - (0.94 - cornerR), 0);
  const qy = Math.max(ay - (0.94 - cornerR), 0);
  const sdfBox = Math.hypot(qx, qy) - cornerR;

  const aa = Math.max(pxWidth * 1.35, 0.004);
  const badgeAlpha = clamp01(0.5 - sdfBox / aa);
  if (badgeAlpha <= 0) {
    return [0, 0, 0, 0];
  }

  const r = Math.hypot(nx, ny);
  const radialGlow = clamp01(1 - r / 1.05);
  let rgb = [
    7 + 16 * radialGlow,
    18 + 38 * radialGlow,
    34 + 62 * radialGlow,
  ];

  // Subtle radar sweep wedge in upper-right quadrant (azimuth 20..75 deg).
  const ang = Math.atan2(-ny, nx);
  if (r < 0.72 && ang > 0.22 && ang < 1.28) {
    const wedge = ((ang - 0.22) / 1.06) * (1 - r / 0.72);
    rgb = blend(rgb, [34, 211, 238], wedge * 0.34);
  }

  // Outer badge bezel.
  const bezelDist = Math.abs(sdfBox + 0.035);
  rgb = blend(rgb, [56, 189, 248], clamp01(1 - bezelDist / Math.max(aa * 1.4, 0.018)) * 0.85);

  // WGS-84 geodesic rings + meridian + equator + crosshair ticks.
  const stroke = Math.max(pxWidth * 1.55, 0.022);
  const outerRing = Math.abs(r - 0.70);
  const innerRing = Math.abs(r - 0.43);
  const meridian = r <= 0.70 ? Math.abs(Math.hypot(nx / 0.42, ny) - 1.0) * 0.42 : 1.0;
  const axisLine = r <= 0.76 && r >= 0.11 ? Math.min(ax, ay) : 1.0;

  const cyanGrid = Math.max(
    clamp01(1 - outerRing / stroke),
    clamp01(1 - innerRing / (stroke * 0.85)) * 0.82,
    clamp01(1 - meridian / (stroke * 0.85)) * 0.65,
    clamp01(1 - axisLine / (stroke * 0.80)) * 0.72,
  );
  rgb = blend(rgb, [56, 189, 248], cyanGrid);

  // Great-circle salvo/coalition arc from SW Blue unit (-0.34, +0.28) to NE Red contact (+0.34, -0.28).
  const proj = nx * 0.34 + ny * -0.28;
  if (proj >= -0.195 && proj <= 0.195) {
    const lineDist = Math.abs(nx * 0.28 + ny * 0.34 - 0.04 * (0.195 - Math.abs(proj)) * 4.0) / 0.44;
    rgb = blend(rgb, [251, 191, 36], clamp01(1 - lineDist / (stroke * 1.05)) * 0.92);
  }

  // MIL-STD-2525E Friendly Blue rectangle frame at (-0.33, +0.27).
  const bx = Math.abs(nx + 0.33) - 0.145;
  const by = Math.abs(ny - 0.27) - 0.105;
  const bSdf = Math.max(bx, by);
  if (bSdf < aa) {
    rgb = blend(rgb, [14, 165, 233], clamp01(0.5 - bSdf / aa));
    const bBorder = Math.abs(bSdf + 0.024);
    rgb = blend(rgb, [224, 242, 254], clamp01(1 - bBorder / (stroke * 0.9)));
  }

  // MIL-STD-2525E Hostile Red diamond frame at (+0.33, -0.27).
  const dx = Math.abs(nx - 0.33);
  const dy = Math.abs(ny + 0.27);
  const dSdf = (dx + dy - 0.175) * 0.7071;
  if (dSdf < aa) {
    rgb = blend(rgb, [239, 68, 68], clamp01(0.5 - dSdf / aa));
    const dBorder = Math.abs(dSdf + 0.022);
    rgb = blend(rgb, [254, 202, 202], clamp01(1 - dBorder / (stroke * 0.9)));
  }

  // Center gold C4ISR reticle core.
  const coreAlpha = clamp01(1 - (r - 0.055) / aa);
  rgb = blend(rgb, [251, 191, 36], coreAlpha);

  return [
    Math.round(clamp01(rgb[0] / 255) * 255),
    Math.round(clamp01(rgb[1] / 255) * 255),
    Math.round(clamp01(rgb[2] / 255) * 255),
    Math.round(badgeAlpha * 255),
  ];
}

function renderIconPng(size) {
  const rgba = Buffer.alloc(size * size * 4);
  const pxWidth = 2.0 / size;
  const offsets = [
    [-0.25, -0.25],
    [0.25, -0.25],
    [-0.25, 0.25],
    [0.25, 0.25],
  ];

  for (let y = 0; y < size; y += 1) {
    for (let x = 0; x < size; x += 1) {
      let rAcc = 0;
      let gAcc = 0;
      let bAcc = 0;
      let aAcc = 0;
      for (const [ox, oy] of offsets) {
        const nx = ((x + 0.5 + ox) / size) * 2 - 1;
        const ny = ((y + 0.5 + oy) / size) * 2 - 1;
        const [r, g, b, a] = sampleIconSubpixel(nx, ny, pxWidth);
        const w = a / 255;
        rAcc += r * w;
        gAcc += g * w;
        bAcc += b * w;
        aAcc += a;
      }
      const aMean = Math.round(aAcc / 4);
      const idx = (y * size + x) * 4;
      if (aMean === 0) {
        rgba[idx] = 0;
        rgba[idx + 1] = 0;
        rgba[idx + 2] = 0;
        rgba[idx + 3] = 0;
      } else {
        const wSum = aAcc / 255;
        rgba[idx] = Math.min(255, Math.round(rAcc / wSum));
        rgba[idx + 1] = Math.min(255, Math.round(gAcc / wSum));
        rgba[idx + 2] = Math.min(255, Math.round(bAcc / wSum));
        rgba[idx + 3] = aMean;
      }
    }
  }
  return encodeRgbaPng(size, rgba);
}

function packMultiResIco(entries) {
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2); // Type = 1 (ICO)
  header.writeUInt16LE(entries.length, 4);

  const dir = Buffer.alloc(entries.length * 16);
  let offset = 6 + dir.length;
  entries.forEach(({ size, png }, idx) => {
    const base = idx * 16;
    dir[base] = size >= 256 ? 0 : size;
    dir[base + 1] = size >= 256 ? 0 : size;
    dir[base + 2] = 0;
    dir[base + 3] = 0;
    dir.writeUInt16LE(1, base + 4); // planes
    dir.writeUInt16LE(32, base + 6); // 32 bpp RGBA
    dir.writeUInt32LE(png.length, base + 8);
    dir.writeUInt32LE(offset, base + 12);
    offset += png.length;
  });

  return Buffer.concat([header, dir, ...entries.map((e) => e.png)]);
}

fs.mkdirSync(ICONS_DIR, { recursive: true });
const png16 = renderIconPng(16);
const png32 = renderIconPng(32);
const png48 = renderIconPng(48);
const png128 = renderIconPng(128);
const png256 = renderIconPng(256);
const png512 = renderIconPng(512);
const ico = packMultiResIco([
  { size: 16, png: png16 },
  { size: 32, png: png32 },
  { size: 48, png: png48 },
  { size: 256, png: png256 },
]);

const outputs = [
  ["32x32.png", png32],
  ["128x128.png", png128],
  ["128x128@2x.png", png256],
  ["icon.png", png512],
  ["icon.ico", ico],
];

for (const [name, buf] of outputs) {
  const outPath = path.join(ICONS_DIR, name);
  fs.writeFileSync(outPath, buf);
  const sha = crypto.createHash("sha256").update(buf).digest("hex");
  console.log(`ICON_GENERATED|${name}|bytes=${buf.length}|sha256=${sha}`);
}
