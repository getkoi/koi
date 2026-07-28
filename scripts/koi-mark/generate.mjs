#!/usr/bin/env node
// Koi mark — site asset generator (yoru night face for footer / OG).
//
// Renders `koi-a.pixels` + `koi-b.pixels` with roles from `palette.mjs` into:
//
//   • scripts/koi-mark/source.svg   flat artwork (grouped)
//   • site/public/yoru-koi.svg      hero SVG with koi--a / --b groups
//   • site/public/yoru-koi.png      1200×630 og:image, yoru
//
//   node scripts/koi-mark/generate.mjs
//   node scripts/koi-mark/generate.mjs --check

import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import zlib from "node:zlib";
import { ROLES_A, ROLES_B, VOID } from "./palette.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const DIR = dirname(fileURLToPath(import.meta.url));
const P = {
  koiA: join(DIR, "koi-a.pixels"),
  koiB: join(DIR, "koi-b.pixels"),
  source: join(DIR, "source.svg"),
  svg: join(ROOT, "site/public/yoru-koi.svg"),
  og: join(ROOT, "site/public/yoru-koi.png"),
};

const CHECK = process.argv.includes("--check");

function loadGrid(path) {
  const raw = readFileSync(path, "utf8").split("\n");
  while (raw.length && raw[raw.length - 1] === "") raw.pop();
  const rows = raw;
  const GW = Math.max(0, ...rows.map((r) => r.replace(/\s+$/, "").length));
  return { rows, GW, GH: rows.length };
}

const gridA = loadGrid(P.koiA);
const gridB = loadGrid(P.koiB);
const GW = Math.max(gridA.GW, gridB.GW);
const GH = Math.max(gridA.GH, gridB.GH);

const OX = 4, OY = 4;
const hex = (c) => "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");

function palOf(roles) {
  return Object.fromEntries(Object.entries(roles).map(([ch, { rgb }]) => [ch, rgb]));
}
const PAL_A = palOf(ROLES_A);
const PAL_B = palOf(ROLES_B);

function fillFor(ch, roles) {
  const role = roles[ch];
  if (role?.css) return role.css;
  return hex(role.rgb);
}

function collectRects(grid, roles, { cssAccent = true, ox = OX, oy = OY } = {}) {
  const pal = palOf(roles);
  const rects = [];
  grid.rows.forEach((row, gy) => {
    let x = 0;
    while (x < row.length) {
      const ch = row[x];
      if (!pal[ch]) { x++; continue; }
      let w = 1;
      while (x + w < row.length && row[x + w] === ch) w++;
      const fill = cssAccent ? fillFor(ch, roles) : hex(roles[ch].rgb);
      if (cssAccent && ch === "e" && w >= 2) {
        for (let i = 0; i < w; i++) {
          const core = w >= 3 && i === Math.floor(w / 2);
          rects.push(
            `<rect x="${ox + x + i}" y="${oy + gy}" width="1" height="1" fill="${core ? "var(--accent-core, #f5c2e7)" : fill}"/>`,
          );
        }
      } else {
        rects.push(`<rect x="${ox + x}" y="${oy + gy}" width="${w}" height="1" fill="${fill}"/>`);
      }
      x += w;
    }
  });
  return rects;
}

function buildSvg({ cssAccent, grouped }) {
  const vbW = GW + OX * 2;
  const vbH = GH + OY * 2;
  const rectsA = collectRects(gridA, ROLES_A, { cssAccent });
  const rectsB = collectRects(gridB, ROLES_B, { cssAccent });
  const body = grouped
    ? `<g class="koi koi--a">\n${rectsA.join("\n")}\n</g>\n<g class="koi koi--b">\n${rectsB.join("\n")}\n</g>`
    : [...rectsA, ...rectsB].join("\n");
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${vbW} ${vbH}" shape-rendering="crispEdges" role="img" aria-label="koi — two fish circling head to tail in pixel art">
${body}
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
  blitGrid(grid, pal, px, py, scale) {
    for (let gy = 0; gy < grid.GH; gy++) {
      const y0 = py + Math.floor(gy * scale), y1 = py + Math.floor((gy + 1) * scale);
      const row = grid.rows[gy];
      for (let gx = 0; gx < grid.GW; gx++) {
        const c = pal[gx < row.length ? row[gx] : " "];
        if (!c) continue;
        const x0 = px + Math.floor(gx * scale), x1 = px + Math.floor((gx + 1) * scale);
        this.fillRect(x0, y0, x1, y1, c);
      }
    }
  }
  glow(cx, cy, r, strength, rgb) {
    for (let y = 0; y < this.h; y++)
      for (let x = 0; x < this.w; x++) {
        const f = Math.max(0, 1 - Math.hypot(x - cx, y - cy) / r) ** 2 * strength;
        if (f <= 0) continue;
        const i = (y * this.w + x) * 3;
        for (let k = 0; k < 3; k++)
          this.buf[i + k] = Math.round(this.buf[i + k] * (1 - f) + rgb[k] * f);
      }
  }
  ring(cx, cy, r, c, alpha = 0.06) {
    for (let y = 0; y < this.h; y++)
      for (let x = 0; x < this.w; x++) {
        const d = Math.abs(Math.hypot(x - cx, y - cy) - r);
        if (d > 2.5) continue;
        const f = Math.max(0, 1 - d / 2.5) * alpha;
        const i = (y * this.w + x) * 3;
        for (let k = 0; k < 3; k++)
          this.buf[i + k] = Math.round(this.buf[i + k] * (1 - f) + c[k] * f);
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
  const W = 1200, H = 630, scale = 9;
  const cv = new Canvas(W, H, VOID);
  const px = centered(W, GW, scale), py = centered(H, GH, scale);
  const cx = px + (GW * scale) / 2, cy = py + (GH * scale) / 2;
  cv.ring(cx, cy, (GW * scale) * 0.38, ROLES_B.e.rgb, 0.08);
  cv.glow(cx, cy - scale * 6, 320, 0.14, ROLES_B.e.rgb);
  cv.glow(cx + scale * 8, cy + scale * 10, 260, 0.1, [204, 57, 71]);
  cv.blitGrid(gridA, PAL_A, px, py, scale);
  cv.blitGrid(gridB, PAL_B, px, py, scale);
  return cv.png();
}

const outputs = [
  [P.source, Buffer.from(buildSvg({ cssAccent: false, grouped: true }), "utf8")],
  [P.svg, Buffer.from(buildSvg({ cssAccent: true, grouped: true }), "utf8")],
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
  console.error(`\n${stale} asset(s) out of date — run: node scripts/koi-mark/generate.mjs`);
  process.exit(1);
}

console.error(`grid ${GW}×${GH} (koi-a + koi-b)`);
