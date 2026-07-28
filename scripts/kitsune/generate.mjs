#!/usr/bin/env node
// The Kitsune asset generator (yoru night face for site / OG).
//
// Renders `crates/yokai/src/kitsune.pixels`, coloured by the palette in
// `crates/yokai/src/kitsune.rs`, into:
//
//   • site/public/yoru-kitsune.svg        the /yokai hero
//   • site/public/yoru-kitsune.png        og:image for /yokai (1200×630, yoru)
//
//   node scripts/kitsune/generate.mjs
//   node scripts/kitsune/generate.mjs --check

import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import zlib from "node:zlib";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const P = {
  pixels: join(ROOT, "crates/yokai/src/kitsune.pixels"),
  palette: join(ROOT, "crates/yokai/src/kitsune.rs"),
  svg: join(ROOT, "site/public/yoru-kitsune.svg"),
  og: join(ROOT, "site/public/yoru-kitsune.png"),
};

const CHECK = process.argv.includes("--check");

const rows = readFileSync(P.pixels, "utf8").split("\n").filter((l) => l.length > 0);
const GW = Math.max(...rows.map((r) => r.length));
const GH = rows.length;

const ROLE_CONST = {
  ".": "OUTLINE",
  ":": "FACE_DARK",
  "=": "FACE_MID",
  "#": "FACE_BRIGHT",
  r: "LACQUER",
  R: "BLOOD",
};
const src = readFileSync(P.palette, "utf8");
const rgbOf = (name) => {
  const m = src.match(
    new RegExp(`const ${name}: Color = Color::Rgb\\(\\s*(\\d+),\\s*(\\d+),\\s*(\\d+)\\s*\\)`),
  );
  if (!m) throw new Error(`palette const ${name} not found in kitsune.rs`);
  return [+m[1], +m[2], +m[3]];
};
const PAL = Object.fromEntries(
  Object.entries(ROLE_CONST).map(([ch, name]) => [ch, rgbOf(name)]),
);
const VOID = rgbOf("VOID");

const OX = 4, OY = 3;
const hex = (c) => "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");

function buildSvg() {
  const rects = [];
  rows.forEach((row, gy) => {
    let x = 0;
    while (x < row.length) {
      const ch = row[x];
      if (!PAL[ch]) { x++; continue; }
      let w = 1;
      while (x + w < row.length && row[x + w] === ch) w++;
      rects.push(`<rect x="${OX + x}" y="${OY + gy}" width="${w}" height="1" fill="${hex(PAL[ch])}"/>`);
      x += w;
    }
  });
  const vbW = GW + OX * 2;
  const vbH = GH + OY * 2;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${vbW} ${vbH}" shape-rendering="crispEdges" role="img" aria-label="The Kitsune — a three-quarter kitsune mask rendered in pixel art">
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
  kitsune(px, py, scale) {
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
  cv.kitsune(px, py, scale);
  return cv.png();
}

const outputs = [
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
  console.error(`\n${stale} asset(s) out of date — run: node scripts/kitsune/generate.mjs`);
  process.exit(1);
}
