import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { describe, expect, it, vi } from "vitest";

import { catalog } from "../catalog/catalog";
import { parseArtifact } from "../mdx/parse";
import { Reader } from "./Reader";

const source = `<ArtifactHeader title="Where should review state live?" kind="proposal" />

<Summary>A JSONL event log keeps review batches inspectable.</Summary>

<Decision id="storage" question="Where should state live?" status="recommended">
Use the artifact bundle.
</Decision>

<Details summary="Evidence behind this recommendation">
The filesystem survives browser and agent sessions.
</Details>

<Question id="storage-choice" prompt="Choose the storage format" why="The answer fixes the v1 contract.">
  <Choice id="jsonl" value="jsonl">JSONL</Choice>
  <Choice id="sqlite" value="sqlite">SQLite</Choice>
</Question>`;

const document = parseArtifact(source, "artifact.mdx", "proposal", catalog).root;

describe("Orihon reader", () => {
  it("keeps the decision, short answer, and reader action visible", () => {
    render(
      <Reader
        document={document}
        artifactId="review-storage"
        revision="sha256:test"
      />,
    );

    expect(
      screen.getByRole("heading", {
        name: "Where should review state live?",
        level: 1,
      }),
    ).toBeVisible();
    expect(
      screen.getByText("A JSONL event log keeps review batches inspectable."),
    ).toBeVisible();
    expect(
      screen.getByRole("group", { name: "Choose the storage format" }),
    ).toBeVisible();
  });

  it("operates labeled details from the keyboard", async () => {
    const user = userEvent.setup();
    render(
      <Reader
        document={document}
        artifactId="review-storage"
        revision="sha256:test"
      />,
    );

    const disclosure = screen.getByRole("button", {
      name: "Evidence behind this recommendation",
    });
    disclosure.focus();
    await user.keyboard("{Enter}");

    expect(disclosure).toHaveAttribute("aria-expanded", "true");
    expect(
      screen.getByText("The filesystem survives browser and agent sessions."),
    ).toBeVisible();
  });

  it("persists an explicit Koi hour choice", async () => {
    const user = userEvent.setup();
    render(
      <Reader
        document={document}
        artifactId="review-storage"
        revision="sha256:test"
      />,
    );

    await user.click(screen.getByLabelText("Koi hour"));
    await user.click(await screen.findByRole("menuitem", { name: "asa · morning" }));

    expect(documentElementTheme()).toBe("asa");
    expect(localStorage.getItem("orihon-hour")).toBe("asa");
  });

  it("has no detectable accessibility violations", async () => {
    const { container } = render(
      <Reader
        document={document}
        artifactId="review-storage"
        revision="sha256:test"
      />,
    );

    const result = await axe.run(container, {
      rules: { "color-contrast": { enabled: false } },
    });

    expect(result.violations).toEqual([]);
  });

  it("keeps comments and responses local until one deliberate batch send", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn().mockResolvedValue(undefined);
    render(
      <Reader
        document={document}
        artifactId="review-storage"
        revision="sha256:test"
        onSubmit={onSubmit}
      />,
    );

    await user.type(
      screen.getByLabelText("Comment"),
      "Show the crash-recovery case.",
    );
    await user.click(screen.getByRole("button", { name: "Add comment" }));
    await user.click(screen.getByRole("radio", { name: "JSONL" }));

    expect(onSubmit).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Send batch" }));

    expect(onSubmit).toHaveBeenCalledTimes(1);
    expect(onSubmit.mock.calls[0]?.[0]).toEqual(
      expect.arrayContaining([
        expect.objectContaining({ kind: "comment" }),
        expect.objectContaining({
          kind: "response",
          question_id: "storage-choice",
        }),
      ]),
    );
  });

  it("captures selected text with its semantic component target", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn().mockResolvedValue(undefined);
    render(
      <Reader
        document={document}
        artifactId="review-storage"
        revision="sha256:test"
        onSubmit={onSubmit}
      />,
    );
    const text = screen.getByText("Use the artifact bundle.").firstChild;
    if (!text) throw new Error("selection text node is missing");
    const range = window.document.createRange();
    range.selectNodeContents(text);
    window.getSelection()?.removeAllRanges();
    window.getSelection()?.addRange(range);

    fireEvent.mouseUp(screen.getByRole("main"));

    expect(screen.getByText("“Use the artifact bundle.”")).toBeVisible();
    expect(screen.getByLabelText("Comment target")).toHaveValue("storage");
    await user.type(screen.getByLabelText("Comment"), "Keep this claim.");
    await user.click(screen.getByRole("button", { name: "Add comment" }));
    await user.click(screen.getByRole("button", { name: "Send batch" }));
    expect(onSubmit.mock.calls[0]?.[0]?.[0]).toEqual(
      expect.objectContaining({
        kind: "comment",
        target: expect.objectContaining({
          component_id: "storage",
          revision: "sha256:test",
          text_quote: expect.objectContaining({
            exact: "Use the artifact bundle.",
          }),
        }),
      }),
    );
  });

  it("visibly marks submitted comments whose historical target is stale", () => {
    render(
      <Reader
        document={document}
        artifactId="review-storage"
        revision="sha256:new"
        submittedComments={[
          {
            feedback_id: "comment-1",
            body: "This referred to removed text.",
            target: {
              component_id: "removed",
              revision: "sha256:old",
              text_quote: {
                exact: "No longer present",
                prefix: "",
                suffix: "",
              },
            },
          },
        ]}
      />,
    );

    expect(screen.getByText("Stale anchor")).toBeVisible();
    expect(screen.getByText("This referred to removed text.")).toBeVisible();
  });

  it("cache-busts bundle assets after a watched asset change", () => {
    render(
      <Reader
        document={{
          type: "root",
          children: [
            {
              type: "image",
              url: "assets/diagram.png",
              alt: "Architecture",
            },
          ],
        }}
        artifactId="review-storage"
        revision="sha256:test"
        assetVersion="2"
      />,
    );

    expect(screen.getByRole("img", { name: "Architecture" })).toHaveAttribute(
      "src",
      "/assets/diagram.png?v=2",
    );
  });
});

const documentElementTheme = (): string | null =>
  window.document.documentElement.getAttribute("data-theme");
