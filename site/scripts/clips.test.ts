import { expect, test } from "bun:test";
import { existsSync, statSync } from "node:fs";
import { checkClips } from "./content.ts";
import { clips, clipHtml, withClips } from "../src/lib/clips.ts";

test("a page embeds the same clips in both languages", () => {
  const line = '<Clip name="home-plan" />';
  expect(() => checkClips("x", line, line)).not.toThrow();
  expect(() => checkClips("x", line, "")).toThrow("home-plan in English");
  expect(() => checkClips("x", '<Clip name="nope" />', '<Clip name="nope" />')).toThrow("Unknown clip");
});

test("a clip renders one accessible HTML block with a poster and two sources", () => {
  const html = clipHtml("yokai-setup", "pt");
  expect(html).not.toContain("\n");
  expect(html).toContain('preload="none"');
  expect(html).toContain('poster="/media/yokai-setup.webp"');
  expect(html).toContain('type="video/webm"');
  expect(html).toContain('type="video/mp4"');
  expect(html).toContain('aria-describedby="clip-yokai-setup-desc"');
  expect(html).toContain("Reproduzir");
  expect(withClips('<Clip name="yokai-setup" />', "en", "text")).toStartWith("_Video: ");
});

test("every clip has its three files, each under 1.5 MB", () => {
  for (const name of Object.keys(clips))
    for (const ext of ["webm", "mp4", "webp"]) {
      const file = `public/media/${name}.${ext}`;
      expect(existsSync(file)).toBe(true);
      expect(statSync(file).size).toBeLessThan(1.5 * 1024 * 1024);
    }
});
