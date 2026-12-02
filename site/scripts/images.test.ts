import { expect, test } from "bun:test";
import { existsSync, readdirSync } from "node:fs";
import placeholders from "../src/data/placeholders.json";
import { cardSrcSet, storySrcSet, portraitOf } from "../src/lib/images";

const pub = (path: string) => "public" + path;
const sources = (set: string) => set.split(", ").map((s) => s.split(" ")[0]);

test("every card has its widths and a placeholder", () => {
  const cards = readdirSync("public/art/verbs").filter((f) =>
    /^[a-z]+-card\.webp$/.test(f),
  );
  expect(cards.length).toBeGreaterThan(10);
  for (const file of cards) {
    const verb = file.replace("-card.webp", "");
    for (const src of sources(cardSrcSet(verb))) expect(existsSync(pub(src))).toBe(true);
    expect(Object.hasOwn(placeholders, "/art/verbs/" + file)).toBe(true);
  }
});

test("every story image has its widths and a placeholder", () => {
  const dir = "/blog/harvest-engineering/";
  for (const file of readdirSync("public" + dir).filter((f) => /^\d\d-[a-z-]+\.webp$/.test(f))) {
    for (const src of sources(storySrcSet(dir + file))) expect(existsSync(pub(src))).toBe(true);
    expect(Object.hasOwn(placeholders, dir + file)).toBe(true);
  }
});

test("placeholders are small inline SVGs", () => {
  for (const url of Object.values(placeholders)) {
    expect(url.startsWith("data:image/svg+xml,")).toBe(true);
    expect(url.length).toBeLessThan(1200);
  }
});

test("docs portraits: verb cards and the two tool cards", () => {
  expect(portraitOf("junji/plan")).toBe("plan");
  expect(portraitOf("yokai")).toBe("yokai");
  expect(portraitOf("junji/guide")).toBeUndefined();
  expect(portraitOf("architecture/files")).toBeUndefined();
});
