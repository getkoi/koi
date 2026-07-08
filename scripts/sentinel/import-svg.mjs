#!/usr/bin/env node
// Quantize detailed pixel-art SVG → the sentinel role grid.
//
// This is the *import* step of the pipeline: it takes a rich, many-shade pixel-art
// SVG (one `<rect>` per pixel, e.g. `scripts/sentinel/source.svg`) and collapses each
// pixel into one of the seven sentinel roles by colour, writing the result to
// `crates/junji/src/sentinel.pixels`. Run `generate.mjs` afterwards to reflow the
// assets, and the TUI picks the new grid up on its next build.
//
//   node scripts/sentinel/import-svg.mjs                 # from source.svg → sentinel.pixels
//   node scripts/sentinel/import-svg.mjs art.svg         # from a different source
//   node scripts/sentinel/import-svg.mjs --stdout        # preview, don't write
//
// NOTE: feed it *detailed* artwork. Running it on the already-flat generated SVG is a
// no-op at best and lossy at worst — the quantizer expects the original shades.

import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const args = process.argv.slice(2).filter((a) => a !== "--stdout");
const STDOUT = process.argv.includes("--stdout");
const SRC = args[0] ? join(process.cwd(), args[0]) : join(ROOT, "scripts/sentinel/source.svg");
const OUT = join(ROOT, "crates/junji/src/sentinel.pixels");

// Quantize a hex colour into a role. Red family (crest, cords, eyes) is split by
// brightness; everything else is grey, banded into four steel tones by luminance.
function role(hex) {
  const r = parseInt(hex.slice(1, 3), 16);
  const g = parseInt(hex.slice(3, 5), 16);
  const b = parseInt(hex.slice(5, 7), 16);
  if (r - g > 24 && r >= 64) {
    if (r >= 200) return "e"; // ember (eyes / brightest red)
    if (r >= 128) return "R"; // blood
    return "r"; // dark lacquer
  }
  const L = (r + g + b) / 3;
  if (L < 30) return "."; // outline / deep shadow
  if (L < 44) return ":"; // dark armour
  if (L < 58) return "="; // mid armour
  return "#"; // bright steel
}

const svg = readFileSync(SRC, "utf8");
const rects = [];
const re = /<rect x="(\d+)" y="(\d+)" width="(\d+)" height="(\d+)" fill="(#[0-9a-fA-F]{6})"\/>/g;
let m;
while ((m = re.exec(svg))) {
  rects.push({ x: +m[1], y: +m[2], w: +m[3], h: +m[4], fill: m[5] });
}
if (!rects.length) throw new Error(`no <rect> pixels found in ${SRC}`);

let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
for (const r of rects) {
  minX = Math.min(minX, r.x); minY = Math.min(minY, r.y);
  maxX = Math.max(maxX, r.x + r.w); maxY = Math.max(maxY, r.y + r.h);
}

const grid = Array.from({ length: maxY - minY }, () => Array(maxX - minX).fill(" "));
for (const r of rects) {
  const role_ = role(r.fill);
  for (let y = r.y; y < r.y + r.h; y++)
    for (let x = r.x; x < r.x + r.w; x++) grid[y - minY][x - minX] = role_;
}

// Trailing spaces are transparent, so trim them (the renderer treats a short row as
// padded with transparency). Leading spaces are kept — they place the figure.
const out = grid.map((row) => row.join("").replace(/\s+$/, "")).join("\n") + "\n";

console.error(
  `${SRC.slice(ROOT.length + 1)}: ${rects.length} rects → ${maxX - minX}×${maxY - minY} grid`,
);
if (STDOUT) {
  process.stdout.write(out);
} else {
  writeFileSync(OUT, out);
  console.error(`wrote ${OUT.slice(ROOT.length + 1)} — now run: node scripts/sentinel/generate.mjs`);
}
