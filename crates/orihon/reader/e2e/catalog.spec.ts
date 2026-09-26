import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

const showcase = `<ArtifactHeader title="Orihon catalog" kind="freeform" readerGoal="Review every semantic component." />

<Summary>
The complete catalog should read as one calm technical document.
<Stat label="Blocks" value="30" hint="closed catalog" />
<Chip label="v1" tone="decision" />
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
      <Code language="rust" source="validate_source(bytes)" />
      <Diff before="unrestricted MDX" after="closed catalog AST" language="text" />
    </Option>
  </Decision>

  <FileTree root="artifact/">artifact.json
artifact.mdx
feedback.jsonl
assets/</FileTree>

  <Timeline>
    <Step id="catalog-step" title="Validate before opening">
      Reject executable author syntax.
      <Evidence source="ADR-0001">The reader never evaluates source.</Evidence>
    </Step>
  </Timeline>

  <Diagram id="catalog-diagram" summary="Source flows through independent Rust and browser validators.">
    artifact.mdx → preflight → static reader
  </Diagram>

  <Details summary="Implementation detail and supporting evidence">
    <Callout tone="decision">The TypeScript catalog remains authoritative.</Callout>
  </Details>

  <Question id="catalog-question" prompt="Is this artifact ready for review?" why="The answer directs the next revision.">
    <Choice id="catalog-yes" value="yes">Yes, continue</Choice>
    <Choice id="catalog-no" value="no">No, revise it</Choice>
    <MultiChoice id="catalog-docs" value="docs">Documentation is clear</MultiChoice>
    <FreeResponse id="catalog-response" label="Required revision" placeholder="Name one concrete change" />
    <Approval id="catalog-approval" label="Approve this artifact" />
  </Question>
</Section>`;

test("light paper renders the complete catalog accessibly", async ({ page }) => {
  await mockArtifact(page);
  await page.goto("/?artifact=showcase");
  await expect(page.getByRole("heading", { name: "Orihon catalog", level: 1 })).toBeVisible();

  const accessibility = await new AxeBuilder({ page }).analyze();
  expect(accessibility.violations).toEqual([]);
  await expect(page).toHaveScreenshot("catalog-light.png", {
    fullPage: true,
    animations: "disabled",
  });
});

test("narrow and increased-spacing reading keeps controls available", async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 800 });
  await mockArtifact(page);
  await page.goto("/?artifact=showcase");
  await page.addStyleTag({
    content: `* {
      line-height: 1.5 !important;
      letter-spacing: 0.12em !important;
      word-spacing: 0.16em !important;
    }
    p { margin-bottom: 2em !important; }`,
  });

  await expect(page.getByRole("button", { name: "Send batch" })).toBeVisible();
  const overflow = await page.evaluate(() =>
    [...document.querySelectorAll<HTMLElement>("body *")]
      .filter((element) => element.getBoundingClientRect().right > document.documentElement.clientWidth + 1)
      .map((element) => {
        const rect = element.getBoundingClientRect();
        return `${element.tagName.toLowerCase()}.${element.className}:${rect.left}:${rect.right}`;
      }),
  );
  expect(overflow).toEqual([]);
});

test("reduced motion makes interaction feedback immediate", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await mockArtifact(page);
  await page.goto("/?artifact=showcase");

  const duration = await page
    .getByRole("button", { name: "Send batch" })
    .evaluate((element) => getComputedStyle(element).transitionDuration);

  expect(Number.parseFloat(duration)).toBeLessThanOrEqual(0.00001);
});

test("comment mode is off until toggled, then marks a block and a quote", async ({ page }) => {
  await mockArtifact(page);
  const posts: string[] = [];
  await page.route("**/v1/artifacts/showcase/batches", async (route) => {
    posts.push(route.request().postData() ?? "");
    await route.fulfill({
      status: 200,
      json: { ok: true },
    });
  });
  await page.goto("/?artifact=showcase");

  await expect(page.getByRole("dialog", { name: "New comment" })).toHaveCount(0);
  await page.getByRole("heading", { name: "Does the catalog support deliberate review?" }).click();
  await expect(page.getByRole("dialog", { name: "New comment" })).toHaveCount(0);

  await page.getByRole("button", { name: /^Comment/ }).click();
  await expect(page.getByText("Comment · hover a block, or select text")).toBeVisible();
  await page.getByRole("heading", { name: "Does the catalog support deliberate review?" }).click();
  await expect(page.getByRole("dialog", { name: "New comment" })).toBeVisible();
  await page.getByRole("textbox", { name: "Comment" }).fill("Mark the decision.");
  await page.getByRole("button", { name: "Add draft" }).click();

  const quote = page.getByText("Authors trade arbitrary layout for a stable reader.");
  await quote.selectText();
  await page.locator("#artifact-content").dispatchEvent("mouseup");
  await expect(page.getByRole("dialog", { name: "New comment" })).toContainText(
    "Authors trade arbitrary layout for a stable reader.",
  );
  await page.getByRole("textbox", { name: "Comment" }).fill("Tighten this note.");
  await page.getByRole("button", { name: "Add draft" }).click();
  await page.getByRole("button", { name: "Send 2 drafts" }).click();

  expect(posts).toHaveLength(1);
  const body = JSON.parse(posts[0] ?? "{}") as {
    items: Array<{ target?: { origin?: string } }>;
  };
  expect(body.items.map((item) => item.target?.origin)).toEqual(["element", "selection"]);
});

test("question radios become the selected choice", async ({ page }) => {
  await mockArtifact(page);
  await page.goto("/?artifact=showcase");
  const yes = page.getByRole("radio", { name: "Yes, continue" });
  const no = page.getByRole("radio", { name: "No, revise it" });
  await yes.click();
  await expect(yes).toBeChecked();
  await expect(yes).toHaveAttribute("aria-checked", "true");
  await expect(no).not.toBeChecked();
  await expect(no).toHaveAttribute("aria-checked", "false");
});

test("send batch stays idle when no drafts or answers exist", async ({ page }) => {
  await mockArtifact(page);
  const posts: string[] = [];
  await page.route("**/v1/artifacts/showcase/batches", async (route) => {
    posts.push(route.request().postData() ?? "");
    await route.fulfill({ status: 400, json: { error: "empty" } });
  });
  await page.goto("/?artifact=showcase");
  await page.getByRole("button", { name: "Send batch" }).click();
  await expect(page.getByText("Batch submitted.")).toHaveCount(0);
  expect(posts).toEqual([]);
});

test("favicon is served at the browser default path", async ({ request }) => {
  const ico = await request.get("/favicon.ico");
  const svg = await request.get("/favicon.svg");
  expect(ico.ok()).toBeTruthy();
  expect(svg.ok()).toBeTruthy();
});

test("gallery shows every catalog story", async ({ page }) => {
  await page.goto("/gallery");
  await expect(page.getByRole("heading", { name: "Building blocks", level: 1 })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Decision columns" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Question controls" })).toBeVisible();
  await expect(
    page.getByRole("heading", { name: "How should options be compared?" }),
  ).toBeVisible();
  await expect(page.getByText("Gallery fixture.")).toHaveCount(0);
  const accessibility = await new AxeBuilder({ page }).analyze();
  expect(accessibility.violations).toEqual([]);
});

test("gallery returns to the open artifact", async ({ page }) => {
  await mockArtifact(page);
  await page.goto("/gallery?artifact=showcase");
  await expect(page.getByRole("heading", { name: "Building blocks", level: 1 })).toBeVisible();
  await page.getByRole("link", { name: "Back to artifact" }).click();
  await expect(page.getByRole("heading", { name: "Orihon catalog", level: 1 })).toBeVisible();
});

test("submitted comments are labelled You and can show an agent reply", async ({ page }) => {
  await mockArtifact(page, [
    {
      format: "orihon.feedback/v1",
      seq: 1,
      type: "batch_submitted",
      at: "2026-09-10T20:00:00Z",
      items: [
        {
          kind: "comment",
          feedback_id: "comment-1",
          body: "Show the crash-recovery case.",
          target: {
            component_id: "catalog-decision",
            revision: "sha256:old",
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
      body: "Recovery is a stale PID descriptor.",
    },
  ]);
  await page.goto("/?artifact=showcase");
  await expect(page.getByText("You", { exact: true })).toBeVisible();
  await expect(page.getByText("Agent", { exact: true })).toBeVisible();
  await expect(page.getByText("Recovery is a stale PID descriptor.")).toBeVisible();
});

async function mockArtifact(
  page: import("@playwright/test").Page,
  feedback: unknown[] = [],
) {
  await page.route("**/v1/artifacts/showcase/source", (route) =>
    route.fulfill({
      body: showcase,
      contentType: "text/plain",
      headers: {
        "x-orihon-revision":
          "sha256:0000000000000000000000000000000000000000000000000000000000000000",
      },
    }),
  );
  await page.route("**/v1/artifacts/showcase/feedback?since=0", (route) =>
    route.fulfill({ json: feedback }),
  );
  await page.route("**/v1/artifacts/showcase/diagnostics", (route) =>
    route.fulfill({ json: [] }),
  );
  await page.route("**/v1/artifacts/showcase/events", (route) =>
    route.fulfill({
      status: 200,
      contentType: "text/event-stream",
      body: ": ready\n\n",
    }),
  );
}
