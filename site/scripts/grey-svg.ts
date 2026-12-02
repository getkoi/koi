import { readFileSync, writeFileSync } from "node:fs";

// The site shows images in grey, baked into the files rather than applied
// with a CSS filter (WebKit re-applies filters on every repaint). The yoru
// pixel-art SVGs stay in colour for the TUI and the README, so the page uses
// grey copies made here. Run `pnpm tsx scripts/grey-svg.ts` after regenerating a
// source SVG; scripts/grey-svg.test.ts fails while a copy is stale.
export const greySources = ["yoru-sentinel", "yoru-kitsune"] as const;

const hex = (n: number) => n.toString(16).padStart(2, "0");

// The same luminance weights as CSS grayscale(1), on sRGB values.
export function greySvg(svg: string) {
  return svg.replace(/#([0-9a-f]{6})\b/gi, (_, rgb: string) => {
    const [r, g, b] = [0, 2, 4].map((i) => parseInt(rgb.slice(i, i + 2), 16));
    const v = hex(Math.round(0.2126 * r + 0.7152 * g + 0.0722 * b));
    return "#" + v + v + v;
  });
}

export const greyPath = (name: string) => `public/${name}-grey.svg`;

if (import.meta.main)
  for (const name of greySources)
    writeFileSync(
      greyPath(name),
      greySvg(readFileSync(`public/${name}.svg`, "utf8")),
    );
