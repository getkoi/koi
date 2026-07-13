#!/usr/bin/env node
// Quantize detailed pixel-art SVG → the kitsune role grid.
//
//   node scripts/kitsune/import-svg.mjs                 # from source.svg → kitsune.pixels
//   node scripts/kitsune/import-svg.mjs art.svg         # from a different source
//   node scripts/kitsune/import-svg.mjs --stdout        # preview, don't write

import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const args = process.argv.slice(2).filter((a) => a !== "--stdout");
const STDOUT = process.argv.includes("--stdout");
const SRC = args[0] ? join(process.cwd(), args[0]) : join(ROOT, "scripts/kitsune/source.svg");
const OUT = join(ROOT, "crates/yokai/src/kitsune.pixels");

// White+red kitsune: red family → blood/lacquer; greys → face ladder / outline.
// No accent-eye role — eyes stay outline.
function role(hex) {
  const r = parseInt(hex.slice(1, 3), 16);
  const g = parseInt(hex.slice(3, 5), 16);
  const b = parseInt(hex.slice(5, 7), 16);
  if (r - Math.max(g, b) > 20 && r >= 64) {
    if (r >= 200) return "R"; // blood
    return "r"; // dark lacquer
  }
  const L = (r + g + b) / 3;
  if (L < 110) return "."; // outline / eyes
  if (L < 160) return ":"; // face shade
  if (L < 200) return "="; // face mid
  return "#"; // face bright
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

const out = grid.map((row) => row.join("").replace(/\s+$/, "")).join("\n") + "\n";

console.error(
  `${SRC.slice(ROOT.length + 1)}: ${rects.length} rects → ${maxX - minX}×${maxY - minY} grid`,
);
if (STDOUT) {
  process.stdout.write(out);
} else {
  writeFileSync(OUT, out);
  console.error(`wrote ${OUT.slice(ROOT.length + 1)} — now run: node scripts/kitsune/generate.mjs`);
}
