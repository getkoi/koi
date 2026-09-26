import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { beforeEach, describe, expect, it, vi } from "vitest";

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
  beforeEach(() => {
    sessionStorage.clear();
    window.document.documentElement.removeAttribute("data-zen");
    window.document.documentElement.removeAttribute("data-comment");
    window.document.documentElement.dataset.theme = "light";
  });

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
      screen.getAllByText("A JSONL event log keeps review batches inspectable.")[0],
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

    const disclosure = screen.getByText("Evidence behind this recommendation");
    await user.click(disclosure);
    expect(disclosure.closest("details")).toHaveAttribute("open");
    expect(
      screen.getByText("The filesystem survives browser and agent sessions."),
    ).toBeVisible();
  });

  it("paints the locked light paper theme", () => {
    render(
      <Reader
        document={document}
        artifactId="review-storage"
        revision="sha256:test"
      />,
    );

    expect(window.document.documentElement.dataset.theme).toBe("light");
    expect(screen.queryByLabelText("Hour")).not.toBeInTheDocument();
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

    await addSelectionComment(user, "Use the artifact bundle.", "Show the crash-recovery case.");
    await user.click(screen.getByRole("button", { name: /^Comment/ }));
    const jsonl = screen.getByRole("radio", { name: "JSONL" });
    const sqlite = screen.getByRole("radio", { name: "SQLite" });
    await user.click(jsonl);

    expect(jsonl).toBeChecked();
    expect(jsonl).toHaveAttribute("aria-checked", "true");
    expect(sqlite).not.toBeChecked();
    expect(sqlite).toHaveAttribute("aria-checked", "false");
    expect(onSubmit).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Send 1 draft" }));

    expect(onSubmit).toHaveBeenCalledTimes(1);
    expect(onSubmit.mock.calls[0]?.[0]).toEqual(
      expect.arrayContaining([
        expect.objectContaining({ kind: "comment" }),
        expect.objectContaining({
          kind: "response",
          question_id: "storage-choice",
          value: { jsonl: "jsonl" },
        }),
      ]),
    );
  });

  it("does not submit a Question response when nothing is answered", async () => {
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

    await user.click(screen.getByRole("button", { name: "Send batch" }));
    expect(onSubmit).not.toHaveBeenCalled();

    await addSelectionComment(user, "Use the artifact bundle.", "Comment only.");
    await user.click(screen.getByRole("button", { name: "Send 1 draft" }));
    expect(onSubmit).toHaveBeenCalledTimes(1);
    expect(onSubmit.mock.calls[0]?.[0]).toEqual([
      expect.objectContaining({ kind: "comment" }),
    ]);
  });

  it("replaces the submitted live region when a new draft is added", async () => {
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

    await addSelectionComment(user, "Use the artifact bundle.", "First draft.");
    await user.click(screen.getByRole("button", { name: "Send 1 draft" }));
    expect(screen.getByText("Batch submitted.")).toBeVisible();

    await addSelectionComment(user, "Use the artifact bundle.", "Second draft.");
    expect(screen.queryByText("Batch submitted.")).not.toBeInTheDocument();
    expect(
      screen.getByText("1 draft stays in this browser until Send batch."),
    ).toBeVisible();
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

    await addSelectionComment(user, "Use the artifact bundle.", "Keep this claim.");
    await user.click(screen.getByRole("button", { name: "Send 1 draft" }));
    expect(onSubmit.mock.calls[0]?.[0]?.[0]).toEqual(
      expect.objectContaining({
        kind: "comment",
        target: expect.objectContaining({
          component_id: "storage",
          revision: "sha256:test",
          origin: "selection",
          text_quote: expect.objectContaining({
            exact: "Use the artifact bundle.",
          }),
        }),
      }),
    );
  });

  it("opens the composer from a selectionchange once Comment mode is on", async () => {
    const user = userEvent.setup();
    render(
      <Reader
        document={document}
        artifactId="review-storage"
        revision="sha256:test"
      />,
    );

    await user.click(screen.getByRole("button", { name: /^Comment/ }));
    selectQuote("Use the artifact bundle.");
    fireEvent(window.document, new Event("selectionchange"));

    expect(await screen.findByRole("dialog", { name: "New comment" })).toHaveTextContent(
      "Use the artifact bundle.",
    );
  });

  it("opens the composer on the selected quote", async () => {
    const user = userEvent.setup();
    render(
      <Reader
        document={document}
        artifactId="review-storage"
        revision="sha256:test"
      />,
    );

    await user.click(screen.getByRole("button", { name: /^Comment/ }));
    selectQuote("Use the artifact bundle.");
    fireEvent.mouseUp(screen.getByRole("main"));
    expect(screen.getByRole("dialog", { name: "New comment" })).toHaveTextContent(
      "Use the artifact bundle.",
    );
    expect(screen.getByRole("textbox", { name: "Comment" })).toBeInTheDocument();
  });

  it("comments on a hovered block as an element target", async () => {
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

    await user.click(screen.getByRole("button", { name: /^Comment/ }));
    fireEvent.click(screen.getByRole("heading", { name: "Where should state live?" }));
    await user.type(screen.getByRole("textbox", { name: "Comment" }), "Mark the decision.");
    await user.click(screen.getByRole("button", { name: "Add draft" }));
    await user.click(screen.getByRole("button", { name: "Send 1 draft" }));

    expect(onSubmit.mock.calls[0]?.[0]?.[0]).toEqual(
      expect.objectContaining({
        kind: "comment",
        target: expect.objectContaining({
          component_id: "storage",
          origin: "element",
        }),
      }),
    );
  });

  it("hides comments in zen mode from the statusline and Cmd/Ctrl+Z", async () => {
    const user = userEvent.setup();
    render(
      <Reader
        document={document}
        artifactId="review-storage"
        revision="sha256:test"
        submittedComments={[
          {
            feedback_id: "comment-1",
            body: "Show the crash-recovery case.",
            target: {
              component_id: "storage",
              revision: "sha256:test",
              text_quote: {
                exact: "Use the artifact bundle.",
                prefix: "",
                suffix: "",
              },
            },
          },
        ]}
      />,
    );

    expect(screen.getByText("Show the crash-recovery case.")).toBeVisible();
    await user.click(screen.getByRole("button", { name: /^Zen/ }));

    expect(screen.queryByText("Show the crash-recovery case.")).not.toBeInTheDocument();
    expect(window.document.documentElement).toHaveAttribute("data-zen");
    expect(screen.getByText("Reading")).toBeVisible();

    fireEvent.keyDown(window, { key: "z", ctrlKey: true });
    expect(screen.getByText("Show the crash-recovery case.")).toBeVisible();
  });

  it("discards a draft and resolves a submitted comment from the artifact", async () => {
    const user = userEvent.setup();
    const onResolve = vi.fn().mockResolvedValue(undefined);
    render(
      <Reader
        document={document}
        artifactId="review-storage"
        revision="sha256:test"
        onResolve={onResolve}
        submittedComments={[
          {
            feedback_id: "comment-1",
            body: "Show the crash-recovery case.",
            target: {
              component_id: "storage",
              revision: "sha256:test",
            },
          },
        ]}
      />,
    );

    await addSelectionComment(user, "Use the artifact bundle.", "Notes were discarded earlier.");
    expect(screen.getByText("Notes were discarded earlier.")).toBeVisible();
    expect(screen.getByRole("button", { name: "Discard" })).toBeVisible();
    expect(screen.getAllByRole("button", { name: "Discard" })).toHaveLength(1);
    await user.click(screen.getByRole("button", { name: "Discard" }));
    expect(screen.queryByText("Notes were discarded earlier.")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Resolve" }));
    expect(onResolve).toHaveBeenCalledWith("comment-1");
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

    expect(screen.getByText("stale target")).toBeVisible();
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

const selectQuote = (text: string) => {
  const node = screen.getByText(text).firstChild;
  if (!node) throw new Error("selection text node is missing");
  const range = window.document.createRange();
  range.selectNodeContents(node);
  window.getSelection()?.removeAllRanges();
  window.getSelection()?.addRange(range);
};

const addSelectionComment = async (
  user: ReturnType<typeof userEvent.setup>,
  quote: string,
  body: string,
) => {
  const commentToggle = screen.getByRole("button", { name: /^Comment/ });
  if (commentToggle.getAttribute("aria-pressed") !== "true") {
    await user.click(commentToggle);
  }
  selectQuote(quote);
  fireEvent.mouseUp(screen.getByRole("main"));
  await user.type(await screen.findByRole("textbox", { name: "Comment" }), body);
  await user.click(screen.getByRole("button", { name: "Add draft" }));
};
