import { expect, test } from "vitest";
import { existsSync, readFileSync, statSync } from "node:fs";
import { checkClips } from "./content.ts";
import { clipCodecs, clips, clipHtml, withClips } from "../src/lib/clips.ts";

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
  // MP4 (H.264, hardware-decoded everywhere) before WebM, with codecs.
  const mp4 = html.indexOf(`type='${clipCodecs.mp4}'`);
  const webm = html.indexOf(`type='${clipCodecs.webm}'`);
  expect(mp4).toBeGreaterThan(-1);
  expect(webm).toBeGreaterThan(mp4);
  expect(html).toContain('aria-describedby="clip-yokai-setup-desc"');
  expect(html).toContain("Reproduzir");
  expect(withClips('<Clip name="yokai-setup" />', "en", "text").startsWith("_Video: ")).toBe(true);
});

test("every clip has its three files, each under 1.5 MB", () => {
  for (const name of Object.keys(clips))
    for (const ext of ["webm", "mp4", "webp"]) {
      const file = `public/media/${name}.${ext}`;
      expect(existsSync(file)).toBe(true);
      expect(statSync(file).size).toBeLessThan(1.5 * 1024 * 1024);
    }
});

test("the MP4 codec string matches the encoded files", () => {
  const codec = clipCodecs.mp4.match(/avc1\.([0-9a-f]{6})/)?.[1];
  for (const name of Object.keys(clips)) {
    const data = readFileSync(`public/media/${name}.mp4`);
    const box = data.indexOf("avcC");
    expect(box).toBeGreaterThan(-1);
    // avcC: 4-byte type, configurationVersion, then profile, compatibility, level.
    expect(data.subarray(box + 5, box + 8).toString("hex")).toBe(codec!);
  }
});
