import { describe, expect, it } from "vitest";

import { captureCommentTarget, captureElementTarget, inspectHit } from "./selection";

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
        origin: "selection",
        text_quote: expect.objectContaining({
          exact: expect.stringContaining("Use the artifact bundle."),
        }),
      }),
    );
  });
});

describe("element comment capture", () => {
  const fixture = () => {
    document.body.innerHTML = `
      <header class="chrome">orihon</header>
      <main data-component-id="artifact">
        <nav class="toc">On this page</nav>
        <section data-component-id="storage" data-source-start="10" data-source-end="40" data-source-line="2" data-source-column="1">
          <h2>Where should state live?</h2>
          <p>Use the artifact bundle.</p>
        </section>
      </main>
    `;
    return document.querySelector("main") as HTMLElement;
  };

  it("skips chrome and the course map", () => {
    const root = fixture();
    expect(inspectHit(root, document.querySelector(".chrome"))).toBeNull();
    expect(inspectHit(root, document.querySelector(".toc"))).toBeNull();
    expect(inspectHit(root, document.querySelector("h2"))).toBe(document.querySelector("h2"));
  });

  it("stores origin element and a display excerpt on the nearest component", () => {
    const root = fixture();
    const heading = document.querySelector("h2");
    if (!heading) throw new Error("fixture");

    const captured = captureElementTarget(root, heading, "sha256:test");

    expect(captured?.target).toEqual(
      expect.objectContaining({
        component_id: "storage",
        origin: "element",
        revision: "sha256:test",
        text_quote: expect.objectContaining({
          exact: "Where should state live?",
        }),
      }),
    );
  });
});
