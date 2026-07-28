#!/usr/bin/env node
// Quantize grouped pixel-art SVG → koi-a.pixels + koi-b.pixels.
//
//   node scripts/koi-mark/import-svg.mjs
//   node scripts/koi-mark/import-svg.mjs art.svg
//   node scripts/koi-mark/import-svg.mjs --stdout

import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import { ROLES_A, ROLES_B } from "./palette.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const DIR = dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2).filter((a) => a !== "--stdout");
const STDOUT = process.argv.includes("--stdout");
const SRC = args[0] ? join(process.cwd(), args[0]) : join(DIR, "source.svg");
const OUT_A = join(DIR, "koi-a.pixels");
const OUT_B = join(DIR, "koi-b.pixels");

const OX = 4, OY = 4;

const hexOf = (rgb) => "#" + rgb.map((v) => v.toString(16).padStart(2, "0")).join("");

function roleFor(hex, fish) {
  const roles = fish === "a" ? ROLES_A : ROLES_B;
  for (const [ch, { rgb }] of Object.entries(roles)) {
    if (hex.toLowerCase() === hexOf(rgb)) return ch;
  }
  const r = parseInt(hex.slice(1, 3), 16);
  const g = parseInt(hex.slice(3, 5), 16);
  const b = parseInt(hex.slice(5, 7), 16);
  const L = (r + g + b) / 3;
  if (fish === "a") {
    if (L > 170 && b > r + 20) return "#";
    if (r - Math.max(g, b) > 20 && r >= 200) return "p";
    if (L < 110) return ".";
    if (L < 160) return "=";
    return ":";
  }
  if (r > 180 && g > 130 && b > 210) return "e";
  if (r - Math.max(g, b) > 20) return r >= 170 ? "R" : "r";
  if (L < 110) return ".";
  return "R";
}

const svg = readFileSync(SRC, "utf8");
const vb = svg.match(/viewBox="0 0 (\d+) (\d+)"/);
const vbW = vb ? +vb[1] : 0;
const vbH = vb ? +vb[2] : 0;
const gW = vbW ? vbW - OX * 2 : 58;
const gH = vbH ? vbH - OY * 2 : 58;

function parseRects(section) {
  const rects = [];
  const re = /<rect x="(\d+)" y="(\d+)" width="(\d+)" height="(\d+)" fill="(#[0-9a-fA-F]{6})"\/>/g;
  let m;
  while ((m = re.exec(section))) {
    rects.push({ x: +m[1], y: +m[2], w: +m[3], h: +m[4], fill: m[5] });
  }
  return rects;
}

const groupA = svg.match(/class="koi koi--a"[^>]*>([\s\S]*?)<\/g>/);
const groupB = svg.match(/class="koi koi--b"[^>]*>([\s\S]*?)<\/g>/);
const rectsA = groupA ? parseRects(groupA[1]) : [];
const rectsB = groupB ? parseRects(groupB[1]) : [];
if (!rectsA.length && !rectsB.length) throw new Error(`no grouped rects found in ${SRC}`);

function rasterize(rects, fish) {
  const grid = Array.from({ length: gH }, () => Array(gW).fill(" "));
  for (const r of rects) {
    const role_ = roleFor(r.fill, fish);
    for (let y = r.y; y < r.y + r.h; y++)
      for (let x = r.x; x < r.x + r.w; x++) {
        const gx = x - OX, gy = y - OY;
        if (gx >= 0 && gy >= 0 && gx < gW && gy < gH) grid[gy][gx] = role_;
      }
  }
  return grid.map((row) => row.join("").replace(/\s+$/, "")).join("\n") + "\n";
}

const outA = rasterize(rectsA, "a");
const outB = rasterize(rectsB, "b");

console.error(
  `${SRC.slice(ROOT.length + 1)}: ${rectsA.length}+${rectsB.length} rects → ${gW}×${gH}`,
);
if (STDOUT) {
  process.stdout.write(`--- koi-a ---\n${outA}--- koi-b ---\n${outB}`);
} else {
  writeFileSync(OUT_A, outA);
  writeFileSync(OUT_B, outB);
  console.error(`wrote koi-a.pixels + koi-b.pixels — run: node scripts/koi-mark/generate.mjs`);
}
