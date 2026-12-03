// Offline art tool. Run `npm i --no-save sharp@0.35.4`, then
// `pnpm tsx scripts/scene-ink.ts` when a drawing in public/art/scene/source
// changes. Each grey drawing on white becomes ink with alpha, black for the
// light page and white for the dark one: alpha = 1 - grey, with the paper's
// last few levels cut so the sheet leaves no edge on the page. The sky is
// drawn so pale that its dragons need more ink than the rest to be seen.
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const sharp = createRequire(import.meta.url)("sharp");
const dir = fileURLToPath(new URL("../public/art/scene/", import.meta.url));

const gain: Record<string, number> = { sky: 1.9, castle: 1, cherry: 1, pond: 1 };
for (const name of Object.keys(gain)) {
  const { data, info } = await sharp(dir + "source/" + name + ".png")
    .greyscale()
    .raw()
    .toBuffer({ resolveWithObject: true });
  for (const [tone, ink] of [
    ["ink", 0],
    ["dark", 255],
  ] as const) {
    const pixels = Buffer.alloc(data.length * 4, ink);
    for (let i = 0; i < data.length; i++)
      pixels[i * 4 + 3] = Math.max(0, Math.min(255, (250 - data[i]) * 1.06 * gain[name]));
    await sharp(pixels, {
      raw: { width: info.width, height: info.height, channels: 4 },
    })
      .webp({ quality: 60, alphaQuality: 70, effort: 6 })
      .toFile(dir + name + "-" + tone + ".webp");
  }
}
