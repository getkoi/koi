import { describe, expect, it } from "vitest";

import { catalog } from "../catalog/catalog";
import { parseArtifact } from "../mdx/parse";
import type { CommentTarget } from "./types";
import { reanchor } from "./reanchor";

const source = `<ArtifactHeader title="Anchors" kind="freeform" readerGoal="Review anchor behavior." />

<Summary>Anchor comments without rewriting history.</Summary>

<Section id="current" title="Current location">
The recovery path needs a failure case.
</Section>`;
const document = parseArtifact(source, "artifact.mdx", "freeform", catalog).root;
if (!document) throw new Error("fixture must parse");

describe("comment re-anchoring", () => {
  it("resolves an exact quote inside the original semantic component", () => {
    const target = commentTarget("current", "recovery path");

    const anchor = reanchor(target, document);

    expect(anchor.status).toBe("resolved");
    if (anchor.status !== "resolved") throw new Error("anchor must resolve");
    expect(anchor.via).toBe("component_quote");
    expect(target.revision).toBe("sha256:original");
  });

  it("resolves a moved unique quote in the document", () => {
    const anchor = reanchor(
      commentTarget("removed-component", "recovery path"),
      document,
    );

    expect(anchor.status).toBe("resolved");
    if (anchor.status !== "resolved") throw new Error("anchor must resolve");
    expect(anchor.via).toBe("document_quote");
    expect(anchor.component_id).toBe("current");
  });

  it("marks an unresolved historical target as stale", () => {
    const anchor = reanchor(
      commentTarget("removed-component", "text that no longer exists"),
      document,
    );

    expect(anchor).toEqual({ status: "stale" });
  });

  it("uses prefix and suffix when the exact quote appears twice", () => {
    const source = `<ArtifactHeader title="Anchors" kind="freeform" readerGoal="Review duplicate quotes." />

<Summary>Keep presentation anchors derived.</Summary>

<Section id="server" title="Server">
Start the loopback server before opening the reader.
Use the loopback server for local review.
</Section>`;
    const duplicate = parseArtifact(source, "artifact.mdx", "freeform", catalog).root;
    if (!duplicate) throw new Error("fixture must parse");

    const anchor = reanchor(
      {
        component_id: "server",
        revision: "sha256:original",
        text_quote: {
          exact: "loopback server",
          prefix: "Use the ",
          suffix: " for local",
        },
      },
      duplicate,
    );

    expect(anchor.status).toBe("resolved");
    if (anchor.status !== "resolved") throw new Error("anchor must resolve");
    expect(anchor.via).toBe("component_quote");
    expect(anchor.component_id).toBe("server");
  });

  it("resolves an element comment by component id even when a display quote moved", () => {
    const anchor = reanchor(
      {
        component_id: "current",
        revision: "sha256:original",
        origin: "element",
        text_quote: { exact: "text that no longer exists", prefix: "", suffix: "" },
      },
      document,
    );

    expect(anchor.status).toBe("resolved");
    if (anchor.status !== "resolved") throw new Error("anchor must resolve");
    expect(anchor.via).toBe("component_id");
  });
});

const commentTarget = (component_id: string, exact: string): CommentTarget => ({
  component_id,
  revision: "sha256:original",
  text_quote: { exact, prefix: "", suffix: "" },
});
