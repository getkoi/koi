import { expect, test } from "bun:test";
import { rewriteInput, rewriteOutput, translated, translatePath } from "./i18n";
import { legacyTarget } from "./legacy";
test("every public route round-trips through the router and switches language", () => {
  for (const names of Object.values(translated)) {
    for (const l of ["pt", "en"] as const) {
      const other = l === "pt" ? "en" : "pt",
        path = names[l].replace(/\/\$$/, "/yokai/sandbox/launch");
      const initial = new URL(path + "?view=all#part", "https://koi.test");
      const rewritten = rewriteInput({ url: new URL(initial) });
      expect(rewritten.pathname.startsWith("/" + l)).toBe(true);
      expect(rewriteOutput({ url: rewritten }).href).toBe(initial.href);
      expect(translatePath(translatePath(path, other), l)).toBe(path);
    }
  }
});
test("old story, guide and recipe links keep their destinations", () => {
  expect(legacyTarget("/blog/harvest-engineering")).toBe(
    "/en/stories/harvest-engineering",
  );
  expect(legacyTarget("/yokai/docs/sandbox/launch")).toBe(
    "/en/docs/yokai/sandbox#start-the-sandbox",
  );
  expect(legacyTarget("/yokai/recipes")).toBe("/en/recipes");
});
test("pages moved into Architecture keep their old links", () => {
  expect(legacyTarget("/en/docs/yokai/build")).toBe(
    "/en/docs/architecture/build-loop",
  );
  expect(legacyTarget("/docs/koi/project-home")).toBe("/docs/architecture/files");
  expect(legacyTarget("/read/en/yokai/recovery.md")).toBe(
    "/read/en/architecture/recovery.md",
  );
  expect(legacyTarget("/yokai/docs/architecture")).toBe(
    "/en/docs/architecture/phases",
  );
});
