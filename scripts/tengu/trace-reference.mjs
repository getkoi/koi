#!/usr/bin/env node
// Dependency-free tracer for a user-supplied Tengu reference. The reference
// owns silhouette and planes; palette.mjs owns the koi colour treatment.
//
//   sips -s format bmp reference.png --out /tmp/koi-tengu.bmp
//   node scripts/tengu/trace-reference.mjs /tmp/koi-tengu.bmp
//   node scripts/tengu/generate.mjs

import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const input = process.argv[2];
if (!input) {
  console.error("usage: trace-reference.mjs <24-bit-bmp> [grid-size]");
  process.exit(2);
}
const size = Number.parseInt(process.argv[3] ?? "72", 10);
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

const outside = new Uint8Array(width * height);
const queueX = new Int32Array(width * height);
const queueY = new Int32Array(width * height);
let head = 0;
let tail = 0;
function enqueue(x, y) {
  const index = indexOf(x, y);
  if (outside[index]) return;
  if (!isPaper(...colorAt(x, y))) return;
  outside[index] = 1;
  queueX[tail] = x;
  queueY[tail] = y;
  tail++;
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
while (head < tail) {
  const x = queueX[head];
  const y = queueY[head];
  head++;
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

const contentWidth = maxX - minX + 1;
const contentHeight = maxY - minY + 1;
const side = Math.ceil(Math.max(contentWidth, contentHeight) * 1.06);
const centerX = (minX + maxX + 1) / 2;
const centerY = (minY + maxY + 1) / 2;
const cropX = Math.max(0, Math.min(width - side, Math.floor(centerX - side / 2)));
const cropY = Math.max(0, Math.min(height - side, Math.floor(centerY - side / 2)));

function roleFor(stats) {
  const { count, dark, neutral, red, lightSum, redLightSum } = stats;
  if (!count) return " ";
  // Preserve the broad lacquer planes before resolving black line work.
  // The source uses chunky black outlines, so prioritising dark coverage
  // would collapse the face into one ink silhouette at a small grid.
  if (red / count > 0.14) {
    const light = redLightSum / Math.max(red, 1);
    if (light > 150) return "#";
    if (light > 108) return "=";
    if (light > 68) return "r";
    return ":";
  }
  if (dark / count > 0.42) return "b";
  if (neutral / count > 0.3) {
    const light = lightSum / count;
    return light > 205 ? "w" : "s";
  }
  const light = lightSum / count;
  if (light < 92) return "b";
  if (light < 135) return ".";
  return "s";
}

const rows = [];
for (let gy = 0; gy < size; gy++) {
  let row = "";
  const sy0 = Math.floor(cropY + (gy * side) / size);
  const sy1 = Math.max(sy0 + 1, Math.floor(cropY + ((gy + 1) * side) / size));
  for (let gx = 0; gx < size; gx++) {
    const sx0 = Math.floor(cropX + (gx * side) / size);
    const sx1 = Math.max(sx0 + 1, Math.floor(cropX + ((gx + 1) * side) / size));
    const stats = {
      count: 0,
      dark: 0,
      neutral: 0,
      red: 0,
      lightSum: 0,
      redLightSum: 0,
    };
    for (let sy = sy0; sy < sy1 && sy < height; sy++) {
      for (let sx = sx0; sx < sx1 && sx < width; sx++) {
        const source = indexOf(sx, sy);
        if (!foreground[source]) continue;
        const [r, g, b] = colorAt(sx, sy);
        const light = (r * 299 + g * 587 + b * 114) / 1000;
        const chroma = Math.max(r, g, b) - Math.min(r, g, b);
        const isRed = r > 62 && r > g * 1.2 && r > b * 1.12;
        stats.count++;
        stats.lightSum += light;
        if (light < 78) stats.dark++;
        if (chroma < 28 && light > 115) stats.neutral++;
        if (isRed) {
          stats.red++;
          stats.redLightSum += light;
        }
      }
    }
    const cellArea = (sx1 - sx0) * (sy1 - sy0);
    row += stats.count / cellArea >= 0.1 ? roleFor(stats) : " ";
  }
  rows.push(row.replace(/\s+$/, ""));
}

const dir = dirname(fileURLToPath(import.meta.url));
writeFileSync(join(dir, "tengu.pixels"), `${rows.join("\n")}\n`);
console.error(
  `traced ${width}×${height} reference crop ${side}×${side} at (${cropX},${cropY}) → ${size}×${size}`,
);
