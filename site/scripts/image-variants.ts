// Offline art tool. Run `npm i --no-save sharp@0.35.4`, then
// `pnpm tsx scripts/image-variants.ts` when a card or story image changes.
// It writes the smaller widths beside each original and the blurred
// placeholders in src/data/placeholders.json.
import { readdir, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { variantWidths } from "../src/lib/images";

const sharp = createRequire(import.meta.url)("sharp");
const publicDir = fileURLToPath(new URL("../public", import.meta.url));

async function originals(dir: string, pattern: RegExp) {
  return (await readdir(publicDir + dir))
    .filter((name) => pattern.test(name))
    .map((name) => dir + "/" + name);
}

// A tiny copy of the image, blurred by the browser inside an SVG. The
// discrete alpha keeps the blur from fading the edges.
async function placeholder(src: string) {
  const image = sharp(publicDir + src),
    { width, height } = await image.metadata(),
    w = 12,
    h = Math.max(1, Math.round((w * height) / width)),
    tiny = await image.clone().resize(w, h).webp({ quality: 50 }).toBuffer(),
    vw = 320,
    vh = Math.round((vw * height) / width),
    svg =
      `<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 ${vw} ${vh}'>` +
      `<filter id='b' color-interpolation-filters='sRGB'>` +
      `<feGaussianBlur stdDeviation='18'/>` +
      `<feComponentTransfer><feFuncA type='discrete' tableValues='1 1'/></feComponentTransfer>` +
      `</filter>` +
      `<image width='100%' height='100%' preserveAspectRatio='none' filter='url(#b)' ` +
      `href='data:image/webp;base64,${tiny.toString("base64")}'/></svg>`;
  return "data:image/svg+xml," + encodeURIComponent(svg).replace(/%20/g, " ");
}

const storyPlate = /^\d\d-[a-z-]+\.webp$/;
const groups = [
  ...(await originals("/art/verbs", /^[a-z]+-card\.webp$/)).map((src) => ({
    src,
    widths: variantWidths.card,
  })),
  ...[
    ...(await originals("/blog/harvest-engineering", storyPlate)),
    ...(await originals("/blog/koi-paths", storyPlate)),
    ...(await originals("/blog/not-a-hammer", storyPlate)),
  ].map((src) => ({ src, widths: variantWidths.story })),
  { src: "/authors/matheusps.webp", widths: [] as readonly number[] },
];

const placeholders: Record<string, string> = {};
for (const { src, widths } of groups) {
  for (const width of widths) {
    const out = src.replace(/\.webp$/, `-${width}.webp`);
    await sharp(publicDir + src)
      .resize({ width })
      .webp({ quality: 78, effort: 6 })
      .toFile(publicDir + out);
  }
  placeholders[src] = await placeholder(src);
}

await writeFile(
  new URL("../src/data/placeholders.json", import.meta.url),
  JSON.stringify(placeholders, null, 2) + "\n",
);
console.log(`wrote ${groups.length} placeholders`);
