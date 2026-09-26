async (page) => {
  const showcase = `<ArtifactHeader title="Verify the port on disk, not in the window" kind="proposal" readerGoal="Decide whether Seal waits for the path sensor, then send one feedback batch." />

<Summary>
Keep the sensor. A green unit test is not evidence that handlers.rs exists and the Node route is gone.
<Stat label="Paths the sensor owns" value="2" hint="Rust file in, Node file out" />
<Stat label="Drafts in this window" value="1" hint="Not on disk until Send batch" />
<Chip label="Recommended" tone="decision" />
<Chip label="Closed catalog" tone="note" />
</Summary>

<Section id="catalog-section" title="Decision and evidence">
  <Callout tone="note">This callout changes how the next evidence should be read.</Callout>

  <Decision id="catalog-decision" question="Does the catalog support deliberate review?" status="recommended">
    <Option id="catalog-option" title="Use the closed catalog">
      <Tradeoff title="Predictable rendering">Authors trade arbitrary layout for a stable reader.</Tradeoff>
      <Risk id="catalog-risk" severity="medium">
        Parser implementations can drift.
        <Evidence source="tests/fixtures">Shared fixtures catch acceptance drift.</Evidence>
      </Risk>
    </Option>
  </Decision>

  <Question id="catalog-question" prompt="Is this artifact ready for review?" why="The answer directs the next revision.">
    <Choice id="catalog-yes" value="yes">Yes, continue</Choice>
    <Choice id="catalog-no" value="no">No, revise it</Choice>
    <Approval id="catalog-approval" label="Approve this artifact" />
  </Question>
</Section>`;

  const feedback = [
    {
      format: "orihon.feedback/v1",
      seq: 1,
      type: "batch_submitted",
      at: "2026-09-10T20:00:00Z",
      items: [
        {
          kind: "comment",
          feedback_id: "comment-1",
          body: "The sensor has to name the Node path, not a glob.",
          target: {
            component_id: "catalog-decision",
            origin: "selection",
            revision: "sha256:old",
            text_quote: {
              exact: "Use the closed catalog",
              prefix: "",
              suffix: "",
            },
          },
        },
      ],
    },
    {
      format: "orihon.feedback/v1",
      seq: 2,
      type: "agent_replied",
      at: "2026-09-10T20:01:00Z",
      comment_id: "comment-1",
      reply_id: "reply-1",
      body: "Historical targets stay on the JSONL line; the reader only derives a presentation anchor.",
    },
  ];

  await page.route("**/v1/artifacts/showcase/**", async (route) => {
    const url = route.request().url();
    if (url.includes("/source")) {
      await route.fulfill({
        body: showcase,
        contentType: "text/plain",
        headers: {
          "x-orihon-revision":
            "sha256:0000000000000000000000000000000000000000000000000000000000000000",
        },
      });
      return;
    }
    if (url.includes("/feedback")) {
      await route.fulfill({ json: feedback });
      return;
    }
    if (url.includes("/diagnostics")) {
      await route.fulfill({ json: [] });
      return;
    }
    if (url.includes("/events")) {
      await route.fulfill({
        status: 200,
        contentType: "text/event-stream",
        body: ": ready\n\n",
      });
      return;
    }
    if (url.includes("/batches")) {
      await route.fulfill({ status: 200, json: { ok: true } });
      return;
    }
    await route.continue();
  });

  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("http://127.0.0.1:4180/?artifact=showcase");
  await page.getByRole("heading", { name: "Verify the port on disk, not in the window" }).waitFor();
  return { title: await page.title(), heading: await page.locator("h1").innerText() };
}
