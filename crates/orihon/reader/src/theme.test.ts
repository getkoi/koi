import { readFile } from "node:fs/promises";
import { resolve } from "node:path";

import { describe, expect, it } from "vitest";

describe("overlay B reading tokens", () => {
  it("pins light paper, course ink, and the reading measure", async () => {
    const css = await readFile(resolve(import.meta.dirname, "theme.css"), "utf8");

    expect(css).toContain("--color-primary: #422752");
    expect(css).toContain("html[data-theme=\"light\"]");
    expect(css).not.toContain("@getkoi/dotto");
    expect(css).toContain("--measure: 68ch");
    expect(css).toContain("@media (prefers-reduced-motion: reduce)");
    expect(css).toContain("::selection");
    expect(css).toContain("caret-color");
    expect(css).toContain("scrollbar-color");
  });

  it("keeps paper ink above AA against the pastel ground", () => {
    expect(contrast("#2a1838", "#f7f4f0")).toBeGreaterThanOrEqual(4.5);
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
