import { describe, expect, it } from "vitest";

import { parseDiagramRelations } from "./diagram";
import { highlightSource } from "./highlight";
import { parseFileTree } from "./tree";

describe("catalog helpers", () => {
  it("tokenizes keywords and strings", () => {
    const tokens = highlightSource('fn main() { let x = "hi"; }', "rust");
    expect(tokens.some((token) => token.kind === "kw" && token.value === "fn")).toBe(true);
    expect(tokens.some((token) => token.kind === "str")).toBe(true);
  });

  it("parses indented file trees", () => {
    const tree = parseFileTree("artifact/", "artifact.json\nartifact.mdx\nassets/\n  diagram.png");
    expect(tree.children.map((node) => node.name)).toEqual([
      "artifact.json",
      "artifact.mdx",
      "assets/",
    ]);
    expect(tree.children[2]?.children[0]?.name).toBe("diagram.png");
  });

  it("parses arrow relations for diagrams", () => {
    expect(parseDiagramRelations("artifact.mdx → preflight → reader")).toEqual([
      { from: "artifact.mdx", to: "preflight" },
      { from: "preflight", to: "reader" },
    ]);
  });
});
