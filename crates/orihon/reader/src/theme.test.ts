import { readFile } from "node:fs/promises";
import { resolve } from "node:path";

import { describe, expect, it } from "vitest";

const hours = {
  yoru: { canvas: "#131a2a", ink: "#cbc5ec", muted: "#aba6c6" },
  yoi: { canvas: "#232839", ink: "#d5caf1", muted: "#aea5c4" },
  asa: { canvas: "#353648", ink: "#d6c1e6", muted: "#b4a3c1" },
  hiru: { canvas: "#e5edff", ink: "#3a3c4c", muted: "#555768" },
} as const;

describe("Dotto reading hours", () => {
  it.each(Object.entries(hours))("%s body and muted text meet WCAG AA", (_, colors) => {
    expect(contrast(colors.ink, colors.canvas)).toBeGreaterThanOrEqual(4.5);
    expect(contrast(colors.muted, colors.canvas)).toBeGreaterThanOrEqual(4.5);
  });

  it("pins the reading measure, body size, leading, and reduced motion", async () => {
    const css = await readFile(resolve(import.meta.dirname, "theme.css"), "utf8");

    expect(css).toContain("@getkoi/dotto/tokens.css");
    expect(css).toContain("@getkoi/dotto/styles.css");
    expect(css).toContain("font-size: 17px");
    expect(css).toContain("line-height: 1.7");
    expect(css).toContain("minmax(0, 72ch)");
    expect(css).toContain("@media (prefers-reduced-motion: reduce)");
  });
});

const contrast = (foreground: string, background: string): number => {
  const [lighter, darker] = [luminance(foreground), luminance(background)].sort(
    (left, right) => right - left,
  );
  return (lighter + 0.05) / (darker + 0.05);
};

const luminance = (hex: string): number => {
  const channels = hex
    .slice(1)
    .match(/.{2}/gu)
    ?.map((value) => Number.parseInt(value, 16) / 255)
    .map((value) =>
      value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4,
    );
  if (!channels || channels.length !== 3) throw new Error(`Invalid color: ${hex}`);
  return channels[0] * 0.2126 + channels[1] * 0.7152 + channels[2] * 0.0722;
};
