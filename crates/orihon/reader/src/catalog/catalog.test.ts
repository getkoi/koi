import { readFile } from "node:fs/promises";
import { resolve } from "node:path";

import { describe, expect, it } from "vitest";

import { catalog } from "./catalog";

type FixtureIndex = {
  format: string;
  cases: Array<{
    name: string;
    file: string;
    archetype: string;
    valid: boolean;
    rules: string[];
  }>;
};

const fixtureRoot = resolve(import.meta.dirname, "../../../tests/fixtures");

describe("catalog contract", () => {
  it("contains unique component names", () => {
    const names = catalog.components.map(({ name }) => name);

    expect(new Set(names).size).toBe(names.length);
  });

  it("requires an id prop on every commentable component", () => {
    const missingIds = catalog.components
      .filter(({ commentable }) => commentable)
      .filter(
        ({ props }) =>
          !props.some(({ name, required }) => name === "id" && required),
      )
      .map(({ name }) => name);

    expect(missingIds).toEqual([]);
  });

  it("has a static reader implementation for every catalog component", async () => {
    const renderer = await readFile(
      resolve(import.meta.dirname, "../reader/render.tsx"),
      "utf8",
    );
    const missing = catalog.components
      .filter(({ name }) => !renderer.includes(`case "${name}":`))
      .map(({ name }) => name);

    expect(missing).toEqual([]);
  });
});

describe("shared fixture harness", () => {
  it("loads every indexed MDX source", async () => {
    const index = JSON.parse(
      await readFile(resolve(fixtureRoot, "cases.json"), "utf8"),
    ) as FixtureIndex;
    const sources = await Promise.all(
      index.cases.map(({ file }) => readFile(resolve(fixtureRoot, file), "utf8")),
    );

    expect(index.format).toBe("orihon.fixtures/v1");
    expect(sources).toHaveLength(index.cases.length);
  });
});
