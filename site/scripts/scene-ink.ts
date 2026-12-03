// Offline art tool. Run `npm i --no-save sharp@0.35.4`, then
// `pnpm tsx scripts/scene-ink.ts` when a drawing under public/art/scene/source
// or the water print changes. Each grey drawing on paper becomes ink with
// alpha, black for the light page and white for the dark one: alpha = gain x
// (paper - grey), so the sheet itself leaves no edge on the page. The sky is
// drawn so pale that its dragons need more ink than the rest to be seen; the
// water print sits on grey paper and is printed lighter than it was engraved.
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const sharp = createRequire(import.meta.url)("sharp");
const art = fileURLToPath(new URL("../public/art/", import.meta.url));

const drawings = [
  { from: "scene/source/sky.png", to: "scene/sky", paper: 250, gain: 2 },
  { from: "scene/source/castle.png", to: "scene/castle", paper: 250, gain: 1.06 },
  { from: "scene/source/cherry.png", to: "scene/cherry", paper: 250, gain: 1.06 },
  { from: "scene/source/pond.png", to: "scene/pond", paper: 250, gain: 1.06 },
  { from: "pond/water-1320.webp", to: "pond/water", paper: 232, gain: 0.95 },
];
for (const { from, to, paper, gain } of drawings) {
  const { data, info } = await sharp(art + from)
    .greyscale()
    .raw()
    .toBuffer({ resolveWithObject: true });
  for (const [tone, ink] of [
    ["ink", 0],
    ["dark", 255],
  ] as const) {
    const pixels = Buffer.alloc(data.length * 4, ink);
    for (let i = 0; i < data.length; i++)
      pixels[i * 4 + 3] = Math.max(0, Math.min(255, (paper - data[i]) * gain));
    await sharp(pixels, {
      raw: { width: info.width, height: info.height, channels: 4 },
    })
      .webp({ quality: 60, alphaQuality: 80, effort: 6 })
      .toFile(art + to + "-" + tone + ".webp");
  }
}
