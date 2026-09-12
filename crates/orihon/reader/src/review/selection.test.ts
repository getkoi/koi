import { describe, expect, it } from "vitest";

import { captureCommentTarget } from "./selection";

describe("captureCommentTarget", () => {
  it("records the nearest semantic component and quote evidence", () => {
    document.body.innerHTML = `
      <main data-component-id="artifact">
        <section data-component-id="storage" data-source-start="10" data-source-end="40" data-source-line="2" data-source-column="1">
          Use the artifact bundle.
        </section>
      </main>
    `;
    const root = document.querySelector("main");
    const text = document.querySelector("section")?.firstChild;
    if (!root || !text) throw new Error("fixture");
    const range = document.createRange();
    range.selectNodeContents(text);
    window.getSelection()?.removeAllRanges();
    window.getSelection()?.addRange(range);

    const captured = captureCommentTarget(root, "sha256:test");

    expect(captured?.target).toEqual(
      expect.objectContaining({
        component_id: "storage",
        revision: "sha256:test",
        text_quote: expect.objectContaining({
          exact: expect.stringContaining("Use the artifact bundle."),
        }),
      }),
    );
  });
});
