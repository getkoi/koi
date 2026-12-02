import { expect, test } from "bun:test";
import { legacyTarget } from "../src/lib/legacy";
import { isMedia, vercelConfig } from "./vercel";

test("vercel.json matches scripts/vercel.ts", async () => {
  const onDisk = await Bun.file("vercel.json").json();
  expect(onDisk).toEqual(JSON.parse(JSON.stringify(vercelConfig())));
});

test("vercel.json serves the prerendered client build", () => {
  expect(vercelConfig().outputDirectory).toBe("dist/client");
});

// Each literal (parameter-free) Vercel redirect must agree with legacyTarget,
// the rule the Bun server applies.
test("literal redirects agree with legacyTarget", () => {
  for (const { source, destination } of vercelConfig().redirects) {
    if (source.includes(":")) continue;
    expect(legacyTarget(source)).toBe(destination);
  }
});

test("pattern redirects agree with legacyTarget on samples", () => {
  expect(legacyTarget("/read/en/yokai/build.md")).toBe("/read/en/architecture/build-loop.md");
  expect(legacyTarget("/koi/docs")).toBe("/en/docs/koi");
  expect(legacyTarget("/junji/docs/verbs/next")).toBe("/en/docs/junji/verbs/next");
});

test("art and photos get a day of cache, pages none", () => {
  expect(isMedia("/art/verbs/next-card-320.webp")).toBe(true);
  expect(isMedia("/blog/harvest-engineering/01-fertile-soil.webp")).toBe(true);
  expect(isMedia("/yoru-koi-grey.svg")).toBe(true);
  expect(isMedia("/en/docs/junji")).toBe(false);
  expect(isMedia("/llms.txt")).toBe(false);
});
