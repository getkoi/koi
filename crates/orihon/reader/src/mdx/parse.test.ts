import { readFile } from "node:fs/promises";
import { resolve } from "node:path";

import { describe, expect, it } from "vitest";

import { catalog } from "../catalog/catalog";
import { parseArtifact } from "./parse";
import type { RenderNode } from "./types";

type FixtureIndex = {
  cases: Array<{
    name: string;
    file: string;
    archetype: string;
    valid: boolean;
    rules: string[];
  }>;
};

const fixtureRoot = resolve(import.meta.dirname, "../../../tests/fixtures");

describe("browser MDX parser", () => {
  it("matches every shared Rust fixture expectation", async () => {
    const index = JSON.parse(
      await readFile(resolve(fixtureRoot, "cases.json"), "utf8"),
    ) as FixtureIndex;

    for (const fixture of index.cases) {
      const source = await readFile(resolve(fixtureRoot, fixture.file), "utf8");
      const result = parseArtifact(source, fixture.file, fixture.archetype, catalog);
      const rules = [...new Set(result.diagnostics.map(({ rule }) => rule))].sort();

      expect(result.diagnostics.length === 0, fixture.name).toBe(fixture.valid);
      expect(result.root !== undefined, fixture.name).toBe(fixture.valid);
      expect(rules, fixture.name).toEqual([...fixture.rules].sort());
    }
  });

  it("lowers valid source to serializable static nodes", async () => {
    const source = await readFile(
      resolve(fixtureRoot, "valid/minimal-proposal.mdx"),
      "utf8",
    );

    const result = parseArtifact(source, "artifact.mdx", "proposal", catalog);

    expect(() => JSON.stringify(result.root)).not.toThrow();
  });

  it("never evaluates author expressions", () => {
    const marker = "__orihon_expression_executed__";
    Reflect.deleteProperty(globalThis, marker);

    const result = parseArtifact(
      `{globalThis.${marker} = true}`,
      "artifact.mdx",
      "proposal",
      catalog,
    );

    expect(result.diagnostics[0]?.rule).toBe("orihon/no-expression");
    expect(Reflect.has(globalThis, marker)).toBe(false);
  });

  it("records source spans as UTF-8 byte offsets", () => {
    const unicode = `<ArtifactHeader title="Café" kind="freeform" readerGoal="Review Unicode offsets." />

<Summary>Résumé.</Summary>

<Section id="unicode" title="Unicode">Exact span.</Section>`;
    const result = parseArtifact(unicode, "artifact.mdx", "freeform", catalog);
    const section = findComponent(result.root, "unicode");

    expect(section?.position?.start.offset).toBe(
      new TextEncoder().encode(unicode.slice(0, unicode.indexOf("<Section"))).length,
    );
  });
});

const findComponent = (
  node: RenderNode | undefined,
  id: string,
): Extract<RenderNode, { type: "component" }> | undefined => {
  if (!node) return undefined;
  if (node.type === "component" && node.props.id === id) return node;
  if ("children" in node) {
    for (const child of node.children) {
      const found = findComponent(child, id);
      if (found) return found;
    }
  }
  return undefined;
};
