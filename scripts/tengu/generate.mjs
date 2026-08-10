#!/usr/bin/env node
// The Tengu asset generator (yoru night face for site / OG).
//
// Renders `tengu.pixels` with roles from `palette.mjs` into:
//
//   • site/public/yoru-tengu.svg
//   • site/public/yoru-tengu.png   (1200×630 og:image, yoru)
//
//   node scripts/tengu/generate.mjs
//   node scripts/tengu/generate.mjs --check

import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import zlib from "node:zlib";
import { ROLES, VOID } from "./palette.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const DIR = dirname(fileURLToPath(import.meta.url));
const P = {
  pixels: join(DIR, "tengu.pixels"),
  source: join(DIR, "source.svg"),
  svg: join(ROOT, "site/public/yoru-tengu.svg"),
  og: join(ROOT, "site/public/yoru-tengu.png"),
};

const CHECK = process.argv.includes("--check");

const rows = readFileSync(P.pixels, "utf8").split("\n").filter((l) => l.length > 0);
const GW = Math.max(...rows.map((r) => r.length));
const GH = rows.length;

const PAL = Object.fromEntries(
  Object.entries(ROLES).map(([ch, { rgb }]) => [ch, rgb]),
);

const OX = 4, OY = 3;
const hex = (c) => "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");

function fillFor(ch) {
  const role = ROLES[ch];
  if (role?.css) return role.css;
  return hex(PAL[ch]);
}

function collectRects({ cssAccent = true } = {}) {
  const rects = [];
  rows.forEach((row, gy) => {
    let x = 0;
    while (x < row.length) {
      const ch = row[x];
      if (!PAL[ch]) { x++; continue; }
      let w = 1;
      while (x + w < row.length && row[x + w] === ch) w++;
      const fill = cssAccent && ch === "e" ? "var(--accent-core, #fbcbff)" : cssAccent ? fillFor(ch) : hex(PAL[ch]);
      rects.push(`<rect x="${OX + x}" y="${OY + gy}" width="${w}" height="1" fill="${fill}"/>`);
      x += w;
    }
  });
  return rects;
}

function buildSvg() {
  const vbW = GW + OX * 2;
  const vbH = GH + OY * 2;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${vbW} ${vbH}" shape-rendering="crispEdges" role="img" aria-label="The Tengu — a three-quarter tengu mask rendered in pixel art">
${collectRects({ cssAccent: true }).join("\n")}
</svg>
`;
}

function buildSourceSvg() {
  const vbW = GW + OX * 2;
  const vbH = GH + OY * 2;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${vbW} ${vbH}" shape-rendering="crispEdges" role="img" aria-label="The Tengu — source artwork">
${collectRects({ cssAccent: false }).join("\n")}
</svg>
`;
}

class Canvas {
  constructor(w, h, bg) {
    this.w = w; this.h = h;
    this.buf = Buffer.alloc(w * h * 3);
    for (let i = 0; i < w * h; i++) this.buf.set(bg, i * 3);
  }
  set(x, y, c) {
    if (x < 0 || y < 0 || x >= this.w || y >= this.h) return;
    this.buf.set(c, (y * this.w + x) * 3);
  }
  fillRect(x0, y0, x1, y1, c) {
    for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) this.set(x, y, c);
  }
  tengu(px, py, scale) {
    for (let gy = 0; gy < GH; gy++) {
      const y0 = py + Math.floor(gy * scale), y1 = py + Math.floor((gy + 1) * scale);
      const row = rows[gy];
      for (let gx = 0; gx < GW; gx++) {
        const ch = gx < row.length ? row[gx] : " ";
        const c = PAL[ch];
        if (!c) continue;
        const x0 = px + Math.floor(gx * scale), x1 = px + Math.floor((gx + 1) * scale);
        this.fillRect(x0, y0, x1, y1, c);
      }
    }
  }
  glow(cx, cy, r, strength) {
    const GLOW = ROLES.e.rgb;
    for (let y = 0; y < this.h; y++)
      for (let x = 0; x < this.w; x++) {
        const f = Math.max(0, 1 - Math.hypot(x - cx, y - cy) / r) ** 2 * strength;
        if (f <= 0) continue;
        const i = (y * this.w + x) * 3;
        for (let k = 0; k < 3; k++)
          this.buf[i + k] = Math.round(this.buf[i + k] * (1 - f) + GLOW[k] * f);
      }
  }
  png() {
    const crc32 = (b) => {
      let c = ~0;
      for (let i = 0; i < b.length; i++) {
        c ^= b[i];
        for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
      }
      return ~c >>> 0;
    };
    const chunk = (type, data) => {
      const len = Buffer.alloc(4); len.writeUInt32BE(data.length);
      const t = Buffer.from(type, "ascii");
      const crc = Buffer.alloc(4); crc.writeUInt32BE(crc32(Buffer.concat([t, data])));
      return Buffer.concat([len, t, data, crc]);
    };
    const ihdr = Buffer.alloc(13);
    ihdr.writeUInt32BE(this.w, 0); ihdr.writeUInt32BE(this.h, 4);
    ihdr[8] = 8; ihdr[9] = 2;
    const stride = 1 + this.w * 3;
    const raw = Buffer.alloc(this.h * stride);
    for (let y = 0; y < this.h; y++)
      this.buf.copy(raw, y * stride + 1, this.w * y * 3, (y + 1) * this.w * 3);
    return Buffer.concat([
      Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
      chunk("IHDR", ihdr),
      chunk("IDAT", zlib.deflateSync(raw, { level: 9 })),
      chunk("IEND", Buffer.alloc(0)),
    ]);
  }
}

const centered = (dim, gridDim, scale) => Math.round((dim - gridDim * scale) / 2);

function buildOg() {
  const W = 1200, H = 630, scale = 10;
  const cv = new Canvas(W, H, VOID);
  const px = centered(W, GW, scale), py = centered(H, GH, scale);
  cv.glow(px + (GW * scale) * 0.22, py + (GH * scale) * 0.52, 420, 0.16);
  cv.tengu(px, py, scale);
  return cv.png();
}

const outputs = [
  [P.source, Buffer.from(buildSourceSvg(), "utf8")],
  [P.svg, Buffer.from(buildSvg(), "utf8")],
  [P.og, buildOg()],
];

let stale = 0;
for (const [path, bytes] of outputs) {
  const rel = path.slice(ROOT.length + 1);
  if (CHECK) {
    let current = null;
    try { current = readFileSync(path); } catch {}
    const ok = current && current.equals(bytes);
    console.log(`${ok ? "ok  " : "STALE"}  ${rel}`);
    if (!ok) stale++;
  } else {
    writeFileSync(path, bytes);
    console.log(`wrote ${rel} (${bytes.length} bytes)`);
  }
}

if (CHECK && stale) {
  console.error(`\n${stale} asset(s) out of date — run: node scripts/tengu/generate.mjs`);
  process.exit(1);
}

console.error(`grid ${GW}×${GH}`);
