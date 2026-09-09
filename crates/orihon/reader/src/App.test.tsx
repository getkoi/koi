import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { App } from "./App";

const source = `<ArtifactHeader title="Live artifact" kind="freeform" readerGoal="Understand the current state." />

<Summary>The source came from the loopback service.</Summary>`;

describe("reader bootstrap", () => {
  beforeEach(() => {
    window.history.replaceState({}, "", "/?artifact=live-artifact");
  });

  it("loads exact source and revision from the local service", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn().mockImplementation((input: RequestInfo | URL) =>
        String(input).includes("/feedback")
          ? Promise.resolve(Response.json([]))
          : Promise.resolve(
              new Response(source, {
                status: 200,
                headers: { "x-orihon-revision": "sha256:live" },
              }),
            ),
      ),
    );

    render(<App />);

    expect(
      await screen.findByRole("heading", { name: "Live artifact", level: 1 }),
    ).toBeVisible();
    expect(screen.getByText("sha256:live")).toBeVisible();
  });
});
