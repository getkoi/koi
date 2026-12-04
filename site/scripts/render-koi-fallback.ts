// Offline art tool. Run `npm i --no-save sharp@0.35.4`, then
// `pnpm tsx scripts/render-koi-fallback.ts` when the engraving or rig changes.
import {
  filmGrid,
  filmPadding,
  type TailContact,
} from "../src/ui/koi-skin-protocol";
import { filmReleaseFrame } from "../src/ui/koi-film-timing";
import { writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { createRig, type Species } from "../src/ui/koi-rig";
import { strokePeriod } from "../src/ui/swim-rhythm";

const sharp = createRequire(import.meta.url)("sharp");
const directory = new URL("../src/assets/pond/", import.meta.url);
const { columns, rows } = filmGrid;
const frameCount = columns * rows;
const bodyWidth = 288;
const { x: padX, y: padY } = filmPadding;
const even = (n: number) => 2 * Math.round(n / 2);
type Rig = ReturnType<typeof createRig>;
type Raster = { width: number; height: number; pixels: Uint8Array };

function paintFrame(source: Raster, target: Raster, rig: Rig) {
  const { indices, uv } = rig;
  const points = rig.positions.map((value, i) =>
    i % 2
      ? ((value + padY) * target.height) / (1 + 2 * padY)
      : ((value + padX) * target.width) / (1 + 2 * padX),
  );
  for (let k = 0; k < indices.length; k += 3) {
    const a = 2 * indices[k],
      b = 2 * indices[k + 1],
      c = 2 * indices[k + 2];
    const ax = points[a],
      ay = points[a + 1];
    const bx = points[b],
      by = points[b + 1];
    const cx = points[c],
      cy = points[c + 1];
    const area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
    if (Math.abs(area) < 0.00001) continue;
    const left = Math.max(0, Math.floor(Math.min(ax, bx, cx)));
    const right = Math.min(target.width, Math.ceil(Math.max(ax, bx, cx)));
    const top = Math.max(0, Math.floor(Math.min(ay, by, cy)));
    const bottom = Math.min(target.height, Math.ceil(Math.max(ay, by, cy)));
    for (let y = top; y < bottom; y++) {
      for (let x = left; x < right; x++) {
        const px = x + 0.5 - ax,
          py = y + 0.5 - ay;
        const wB = (px * (cy - ay) - py * (cx - ax)) / area;
        const wC = ((bx - ax) * py - (by - ay) * px) / area;
        const wA = 1 - wB - wC;
        if (Math.min(wA, wB, wC) < -0.000001) continue;
        const u = uv[a] * wA + uv[b] * wB + uv[c] * wC;
        const v = uv[a + 1] * wA + uv[b + 1] * wB + uv[c + 1] * wC;
        const sx = Math.max(
          0,
          Math.min(source.width - 1, Math.floor(u * source.width)),
        );
        const sy = Math.max(
          0,
          Math.min(source.height - 1, Math.floor(v * source.height)),
        );
        const from = 4 * (sy * source.width + sx);
        const to = 4 * (y * target.width + x);
        if (!source.pixels[from + 3]) continue;
        for (let channel = 0; channel < 4; channel++) {
          target.pixels[to + channel] = source.pixels[from + channel];
        }
      }
    }
  }
}

async function bake(species: Species) {
  const art = await sharp(
    fileURLToPath(new URL(species + "-960.webp", directory)),
  )
    .ensureAlpha()
    .raw()
    .toBuffer({ resolveWithObject: true });
  const original: Raster = {
    pixels: art.data,
    width: art.info.width,
    height: art.info.height,
  };
  const tileWidth = even(bodyWidth * (1 + 2 * padX));
  const tileHeight = even(
    ((bodyWidth * original.height) / original.width) * (1 + 2 * padY),
  );
  // Supersample before downscaling to preserve the fine black engraving.
  const frame: Raster = {
    width: tileWidth * 3,
    height: tileHeight * 3,
    pixels: new Uint8Array(tileWidth * tileHeight * 9 * 4),
  };
  const rig = createRig(species, { loop: true });
  const release = filmReleaseFrame(species);
  const returnFrame = filmReleaseFrame(species, true);
  const contacts = {} as Record<"push" | "return", TailContact>;
  const tip = new Float32Array(2);
  const dt = strokePeriod[species] / frameCount;
  rig.pose(-dt, 0);
  rig.writeTailTip(tip);
  const tiles = [];
  for (let i = 0; i < frameCount; i++) {
    frame.pixels.fill(0);
    rig.pose((i / frameCount) * strokePeriod[species], 0);
    const previousU = tip[0],
      previousV = tip[1];
    rig.writeTailTip(tip);
    if (i === release || i === returnFrame) {
      contacts[i === release ? "push" : "return"] = {
        u: tip[0],
        v: tip[1],
        du: (tip[0] - previousU) / dt,
        dv: (tip[1] - previousV) / dt,
      };
    }
    paintFrame(original, frame, rig);
    const input = await sharp(frame.pixels, {
      raw: { width: frame.width, height: frame.height, channels: 4 },
    })
      .resize(tileWidth, tileHeight)
      .png()
      .toBuffer();
    tiles.push({
      input,
      left: (i % columns) * tileWidth,
      top: Math.floor(i / columns) * tileHeight,
    });
  }
  const width = tileWidth * columns;
  const height = tileHeight * rows;
  const { size } = await sharp({
    create: { width, height, channels: 4, background: "#00000000" },
  })
    .composite(tiles)
    .webp({ quality: 67, alphaQuality: 76, effort: 5 })
    .toFile(fileURLToPath(new URL(species + "-swim.webp", directory)));
  console.log(
    `${species}: ${width}×${height}, ${size} bytes, ${frameCount} poses over ${strokePeriod[species]} s`,
  );
  return contacts;
}

const tips = { sumi: await bake("sumi"), gin: await bake("gin") };
await writeFile(
  new URL("../src/ui/koi-film-tips.json", import.meta.url),
  JSON.stringify(tips, null, 2) + "\n",
);
