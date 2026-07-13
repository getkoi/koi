#!/usr/bin/env node
// The Sentinel asset generator (yoru night face for OG / TUI / mood-anchor).
//
// Renders the one canonical sentinel — the pixel grid in
// `crates/yokai/src/sentinel.pixels`, coloured by the palette in
// `crates/yokai/src/mascot.rs` — into every downstream asset:
//
//   • site/public/yoru-sentinel.svg        the hero (scalable; eyes use CSS --accent)
//   • site/public/yoru-sentinel.png        the og:image social card (1200×630, yoru)
//   • .impeccable/refs/yoru-sentinel.png   the design mood-anchor (1024×1024, yoru)
//
// The TUI reads the same grid + palette directly (mascot.rs). Site hero inlines
// the SVG so eyes follow the hour. No dependencies — just `node`.
//
//   node scripts/sentinel/generate.mjs            # write the assets
//   node scripts/sentinel/generate.mjs --check    # verify they're up to date (CI)

import { readFileSync, writeFileSync, unlinkSync, existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import zlib from "node:zlib";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const P = {
  pixels: join(ROOT, "crates/yokai/src/sentinel.pixels"),
  mascot: join(ROOT, "crates/yokai/src/mascot.rs"),
  svg: join(ROOT, "site/public/yoru-sentinel.svg"),
  og: join(ROOT, "site/public/yoru-sentinel.png"),
  ref: join(ROOT, ".impeccable/refs/yoru-sentinel.png"),
};

const CHECK = process.argv.includes("--check");

const rows = readFileSync(P.pixels, "utf8").split("\n").filter((l) => l.length > 0);
const GW = Math.max(...rows.map((r) => r.length));
const GH = rows.length;

const ROLE_CONST = {
  ".": "OUTLINE",
  ":": "ARMOR_DARK",
  "=": "ARMOR_MID",
  "#": "ARMOR_LIGHT",
  r: "LACQUER",
  R: "BLOOD",
  e: "ACCENT_EYE",
};
const mascot = readFileSync(P.mascot, "utf8");
const rgbOf = (name) => {
  const m = mascot.match(
    new RegExp(`const ${name}: Color = Color::Rgb\\(\\s*(\\d+),\\s*(\\d+),\\s*(\\d+)\\s*\\)`),
  );
  if (!m) throw new Error(`palette const ${name} not found in mascot.rs`);
  return [+m[1], +m[2], +m[3]];
};
const PAL = Object.fromEntries(
  Object.entries(ROLE_CONST).map(([ch, name]) => [ch, rgbOf(name)]),
);
const VOID = rgbOf("VOID");
const GLOW = [203, 166, 247];

const OX = 8, OY = 6;
const hex = (c) => "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");

function eyeFill(indexInRun, runWidth) {
  const isCore = runWidth >= 3 && indexInRun === Math.floor(runWidth / 2);
  return isCore ? "var(--accent-core, #f5c2e7)" : "var(--accent, #cba6f7)";
}

function buildSvg() {
  const rects = [];
  rows.forEach((row, gy) => {
    let x = 0;
    while (x < row.length) {
      const ch = row[x];
      if (!PAL[ch]) { x++; continue; }
      let w = 1;
      while (x + w < row.length && row[x + w] === ch) w++;
      if (ch === "e") {
        for (let i = 0; i < w; i++) {
          rects.push(
            `<rect x="${OX + x + i}" y="${OY + gy}" width="1" height="1" fill="${eyeFill(i, w)}"/>`,
          );
        }
      } else {
        rects.push(`<rect x="${OX + x}" y="${OY + gy}" width="${w}" height="1" fill="${hex(PAL[ch])}"/>`);
      }
      x += w;
    }
  });
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="5.5 5 39 39" shape-rendering="crispEdges" role="img" aria-label="The Sentinel — an armored samurai rendered in pixel art with glowing eyes">
${rects.join("\n")}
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
  glow(cx, cy, r, strength) {
    for (let y = 0; y < this.h; y++)
      for (let x = 0; x < this.w; x++) {
        const f = Math.max(0, 1 - Math.hypot(x - cx, y - cy) / r) ** 2 * strength;
        if (f <= 0) continue;
        const i = (y * this.w + x) * 3;
        for (let k = 0; k < 3; k++)
          this.buf[i + k] = Math.round(this.buf[i + k] * (1 - f) + GLOW[k] * f);
      }
  }
  grid(step, c) {
    for (let x = 0; x < this.w; x += step) for (let y = 0; y < this.h; y++) this.set(x, y, c);
    for (let y = 0; y < this.h; y += step) for (let x = 0; x < this.w; x++) this.set(x, y, c);
  }
  sentinel(px, py, scale) {
    for (let gy = 0; gy < GH; gy++) {
      const y0 = py + Math.floor(gy * scale), y1 = py + Math.floor((gy + 1) * scale);
      const row = rows[gy];
      for (let gx = 0; gx < GW; gx++) {
        const c = PAL[gx < row.length ? row[gx] : " "];
        if (!c) continue;
        const x0 = px + Math.floor(gx * scale), x1 = px + Math.floor((gx + 1) * scale);
        this.fillRect(x0, y0, x1, y1, c);
      }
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
      this.buf.copy(raw, y * stride + 1, y * this.w * 3, (y + 1) * this.w * 3);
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
  const W = 1200, H = 630, scale = 10.5;
  const cv = new Canvas(W, H, VOID);
  const px = centered(W, GW, scale), py = centered(H, GH, scale);
  cv.glow(W / 2, py + (GH * scale) / 2 - 20, 440, 0.22);
  cv.sentinel(px, py, scale);
  return cv.png();
}

function buildRef() {
  const W = 1024, H = 1024, scale = 18;
  const cv = new Canvas(W, H, VOID);
  cv.grid(64, [36, 39, 58]);
  cv.glow(W / 2, H / 2 - 30, 540, 0.16);
  const px = centered(W, GW, scale), py = centered(H, GH, scale);
  cv.sentinel(px, py, scale);
  return cv.png();
}

const outputs = [
  [P.svg, Buffer.from(buildSvg(), "utf8")],
  [P.og, buildOg()],
  [P.ref, buildRef()],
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

if (!CHECK) {
  for (const legacy of [
    join(ROOT, "site/public/ember-sentinel.svg"),
    join(ROOT, "site/public/ember-sentinel.png"),
    join(ROOT, ".impeccable/refs/ember-sentinel.png"),
  ]) {
    if (existsSync(legacy)) {
      unlinkSync(legacy);
      console.log(`removed ${legacy.slice(ROOT.length + 1)}`);
    }
  }
}

if (CHECK && stale) {
  console.error(`\n${stale} asset(s) out of date — run: node scripts/sentinel/generate.mjs`);
  process.exit(1);
}
