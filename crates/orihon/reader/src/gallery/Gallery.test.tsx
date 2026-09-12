import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { Gallery, storyChildren } from "./Gallery";

const names = (nodes: ReturnType<typeof storyChildren>): string[] =>
  nodes.flatMap((node) => {
    if (node.type === "component") {
      return [node.name, ...names(node.children)];
    }
    if ("children" in node) return names(node.children);
    if (node.type === "text") return [node.value];
    return [];
  });

describe("gallery stories", () => {
  it("drops the wrap header and fixture summary so the story body is what paints", () => {
    const nodes = storyChildren(`<Decision id="gallery-decision" question="Side by side?" status="recommended" layout="columns">
<Option id="gallery-columns" title="Columns" recommended>
Trade-offs sit in parallel.
</Option>
</Decision>`);

    expect(names(nodes)).not.toContain("ArtifactHeader");
    expect(names(nodes).join(" ")).not.toContain("Gallery fixture.");
    expect(names(nodes)).toContain("Decision");
    expect(names(nodes)).toContain("Option");
  });

  it("keeps a story's own Summary after dropping the wrap fixture", () => {
    const nodes = storyChildren(`<Summary>
Keep the closed catalog.
<Stat label="Catalog" value="30" hint="semantic blocks" />
</Summary>`);

    expect(names(nodes)).toEqual(expect.arrayContaining(["Summary", "Stat"]));
    expect(names(nodes).join(" ")).toContain("Keep the closed catalog.");
    expect(names(nodes).join(" ")).not.toContain("Gallery fixture.");
  });

  it("links back to the open artifact when one is in the gallery URL", () => {
    render(<Gallery artifactId="qa-feature-pass" />);
    expect(screen.getByRole("link", { name: "Back to artifact" })).toHaveAttribute(
      "href",
      "/?artifact=qa-feature-pass",
    );
  });
});
