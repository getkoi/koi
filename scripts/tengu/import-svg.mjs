#!/usr/bin/env node
// Quantize detailed pixel-art SVG → the tengu role grid.
//
//   node scripts/tengu/import-svg.mjs
//   node scripts/tengu/import-svg.mjs art.svg
//   node scripts/tengu/import-svg.mjs --stdout

import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import { ROLES } from "./palette.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const DIR = dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2).filter((a) => a !== "--stdout");
const STDOUT = process.argv.includes("--stdout");
const SRC = args[0] ? join(process.cwd(), args[0]) : join(DIR, "source.svg");
const OUT = join(DIR, "tengu.pixels");

const hexOf = (rgb) => "#" + rgb.map((v) => v.toString(16).padStart(2, "0")).join("");

function role(hex) {
  for (const [ch, { rgb }] of Object.entries(ROLES)) {
    if (hex.toLowerCase() === hexOf(rgb)) return ch;
  }
  // Fallback heuristics for richer re-import artwork (many shades).
  const r = parseInt(hex.slice(1, 3), 16);
  const g = parseInt(hex.slice(3, 5), 16);
  const b = parseInt(hex.slice(5, 7), 16);
  const L = (r + g + b) / 3;
  if (r > 180 && g > 130 && b > 210) return "e";
  if (L > 170 && b > r + 20) return "w";
  if (L < 40) return "b";
  if (L < 110 && b >= r) return "s";
  if (L >= 55 && L <= 95 && b >= g) return ".";
  if (r - Math.max(g, b) > 24) {
    if (r >= 195) return "#";
    if (r >= 145) return "=";
    if (r >= 85) return ":";
    return "r";
  }
  return ".";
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
  console.error(`wrote ${OUT.slice(ROOT.length + 1)} — now run: node scripts/tengu/generate.mjs`);
}
