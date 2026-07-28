#!/usr/bin/env node
// Convert a user-supplied koi reference into the two role grids used by the
// koi mark. Shape comes from the reference; colour remains owned by
// palette.mjs. The input is an uncompressed 24-bit BMP so the tracer stays
// dependency-free:
//
//   sips -s format bmp reference.png --out /tmp/koi.bmp
//   node scripts/koi-mark/trace-reference.mjs /tmp/koi.bmp
//   node scripts/koi-mark/generate.mjs

import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const input = process.argv[2];
if (!input) {
  console.error("usage: trace-reference.mjs <24-bit-bmp> [grid-size]");
  process.exit(2);
}

const size = Number.parseInt(process.argv[3] ?? "64", 10);
if (!Number.isInteger(size) || size < 48 || size > 96) {
  throw new Error("grid-size must be an integer between 48 and 96");
}

const bmp = readFileSync(input);
if (bmp.toString("ascii", 0, 2) !== "BM") throw new Error("input is not a BMP");

const pixelOffset = bmp.readUInt32LE(10);
const width = bmp.readInt32LE(18);
const signedHeight = bmp.readInt32LE(22);
const height = Math.abs(signedHeight);
const topDown = signedHeight < 0;
const bitsPerPixel = bmp.readUInt16LE(28);
const compression = bmp.readUInt32LE(30);
if (width <= 0 || height <= 0 || bitsPerPixel !== 24 || compression !== 0) {
  throw new Error("expected an uncompressed 24-bit BMP");
}

const rowStride = Math.ceil((width * 3) / 4) * 4;
const rgb = new Uint8Array(width * height * 3);
for (let y = 0; y < height; y++) {
  const sourceY = topDown ? y : height - 1 - y;
  const row = pixelOffset + sourceY * rowStride;
  for (let x = 0; x < width; x++) {
    const source = row + x * 3;
    const target = (y * width + x) * 3;
    rgb[target] = bmp[source + 2];
    rgb[target + 1] = bmp[source + 1];
    rgb[target + 2] = bmp[source];
  }
}

const indexOf = (x, y) => y * width + x;
const colorAt = (x, y) => {
  const index = indexOf(x, y) * 3;
  return [rgb[index], rgb[index + 1], rgb[index + 2]];
};
const isPaper = (r, g, b) => {
  const min = Math.min(r, g, b);
  const max = Math.max(r, g, b);
  return min >= 232 && max - min <= 18;
};

// Flood the paper from the image edge. Near-white pixels enclosed by a dark
// fish outline remain foreground, preserving the white kohaku body.
const outside = new Uint8Array(width * height);
const queueX = new Int32Array(width * height);
const queueY = new Int32Array(width * height);
let queueHead = 0;
let queueTail = 0;

function enqueue(x, y) {
  const index = indexOf(x, y);
  if (outside[index]) return;
  const [r, g, b] = colorAt(x, y);
  if (!isPaper(r, g, b)) return;
  outside[index] = 1;
  queueX[queueTail] = x;
  queueY[queueTail] = y;
  queueTail++;
}

for (let x = 0; x < width; x++) {
  enqueue(x, 0);
  enqueue(x, height - 1);
}
for (let y = 0; y < height; y++) {
  enqueue(0, y);
  enqueue(width - 1, y);
}

const neighbors = [
  [-1, 0],
  [1, 0],
  [0, -1],
  [0, 1],
];
while (queueHead < queueTail) {
  const x = queueX[queueHead];
  const y = queueY[queueHead];
  queueHead++;
  for (const [dx, dy] of neighbors) {
    const nx = x + dx;
    const ny = y + dy;
    if (nx >= 0 && ny >= 0 && nx < width && ny < height) enqueue(nx, ny);
  }
}

const foreground = new Uint8Array(width * height);
let minX = width;
let minY = height;
let maxX = 0;
let maxY = 0;
for (let y = 0; y < height; y++) {
  for (let x = 0; x < width; x++) {
    const index = indexOf(x, y);
    const [r, g, b] = colorAt(x, y);
    const chroma = Math.max(r, g, b) - Math.min(r, g, b);
    const ink = Math.min(r, g, b) < 226 || chroma > 22;
    if (!outside[index] || ink) {
      foreground[index] = 1;
      minX = Math.min(minX, x);
      minY = Math.min(minY, y);
      maxX = Math.max(maxX, x);
      maxY = Math.max(maxY, y);
    }
  }
}
if (minX > maxX || minY > maxY) throw new Error("reference has no visible foreground");

// Seed each source fish from its original hue, then propagate the identity
// through its connected silhouette. Red/white kohaku is A; gold/orange is B.
const group = new Uint8Array(width * height);
queueHead = 0;
queueTail = 0;
for (let y = minY; y <= maxY; y++) {
  for (let x = minX; x <= maxX; x++) {
    const index = indexOf(x, y);
    if (!foreground[index]) continue;
    const [r, g, b] = colorAt(x, y);
    const redSeed = r > 120 && r > g * 1.45 && r > b * 1.35;
    const goldSeed = r > 135 && g > 62 && g / Math.max(r, 1) > 0.34 && g > b * 1.45;
    const value = goldSeed ? 2 : redSeed ? 1 : 0;
    if (!value) continue;
    group[index] = value;
    queueX[queueTail] = x;
    queueY[queueTail] = y;
    queueTail++;
  }
}

while (queueHead < queueTail) {
  const x = queueX[queueHead];
  const y = queueY[queueHead];
  const value = group[indexOf(x, y)];
  queueHead++;
  for (const [dx, dy] of neighbors) {
    const nx = x + dx;
    const ny = y + dy;
    if (nx < minX || ny < minY || nx > maxX || ny > maxY) continue;
    const index = indexOf(nx, ny);
    if (!foreground[index] || group[index]) continue;
    group[index] = value;
    queueX[queueTail] = nx;
    queueY[queueTail] = ny;
    queueTail++;
  }
}

// Fit a square crop around the fish and leave a little breathing room.
const contentWidth = maxX - minX + 1;
const contentHeight = maxY - minY + 1;
const side = Math.ceil(Math.max(contentWidth, contentHeight) * 1.08);
const centerX = (minX + maxX + 1) / 2;
const centerY = (minY + maxY + 1) / 2;
const cropX = Math.max(0, Math.min(width - side, Math.floor(centerX - side / 2)));
const cropY = Math.max(0, Math.min(height - side, Math.floor(centerY - side / 2)));

function roleFor(groupId, stats) {
  const { dark, red, gold, count, lightSum } = stats;
  if (!count) return " ";
  if (dark / count > 0.28) return ".";
  if (groupId === 1) {
    if (red / count > 0.24) return "p";
    const light = lightSum / count;
    if (light > 216) return "#";
    if (light > 172) return "=";
    return ":";
  }
  const light = lightSum / count;
  if (gold / count > 0.18 && light > 184) return "e";
  if (light > 128) return "R";
  return "r";
}

const rowsA = [];
const rowsB = [];
for (let gy = 0; gy < size; gy++) {
  let rowA = "";
  let rowB = "";
  const sy0 = Math.floor(cropY + (gy * side) / size);
  const sy1 = Math.max(sy0 + 1, Math.floor(cropY + ((gy + 1) * side) / size));
  for (let gx = 0; gx < size; gx++) {
    const sx0 = Math.floor(cropX + (gx * side) / size);
    const sx1 = Math.max(sx0 + 1, Math.floor(cropX + ((gx + 1) * side) / size));
    const stats = [
      { dark: 0, red: 0, gold: 0, count: 0, lightSum: 0 },
      { dark: 0, red: 0, gold: 0, count: 0, lightSum: 0 },
    ];
    for (let sy = sy0; sy < sy1 && sy < height; sy++) {
      for (let sx = sx0; sx < sx1 && sx < width; sx++) {
        const source = indexOf(sx, sy);
        const groupId = group[source];
        if (!foreground[source] || !groupId) continue;
        const [r, g, b] = colorAt(sx, sy);
        const stat = stats[groupId - 1];
        const light = (r * 299 + g * 587 + b * 114) / 1000;
        stat.count++;
        stat.lightSum += light;
        if (light < 92) stat.dark++;
        if (r > 120 && r > g * 1.35 && r > b * 1.25) stat.red++;
        if (r > 135 && g > 62 && g / Math.max(r, 1) > 0.32 && g > b * 1.35) stat.gold++;
      }
    }
    const cellArea = (sx1 - sx0) * (sy1 - sy0);
    rowA += stats[0].count / cellArea >= 0.1 ? roleFor(1, stats[0]) : " ";
    rowB += stats[1].count / cellArea >= 0.1 ? roleFor(2, stats[1]) : " ";
  }
  rowsA.push(rowA.replace(/\s+$/, ""));
  rowsB.push(rowB.replace(/\s+$/, ""));
}

const dir = dirname(fileURLToPath(import.meta.url));
writeFileSync(join(dir, "koi-a.pixels"), `${rowsA.join("\n")}\n`);
writeFileSync(join(dir, "koi-b.pixels"), `${rowsB.join("\n")}\n`);
console.error(
  `traced ${width}×${height} reference crop ${side}×${side} at (${cropX},${cropY}) → ${size}×${size}`,
);
