import { catalog } from "../catalog/catalog";
import { parseArtifact } from "../mdx/parse";
import type { RenderNode } from "../mdx/types";
import { HourMenu, useHour } from "../reader/chrome";
import { renderNodes } from "../reader/render";

type Story = { id: string; title: string; note: string; source: string };

const wrap = (body: string) => `<ArtifactHeader title="Gallery story" kind="freeform" readerGoal="Inspect this catalog block." />

<Summary>Gallery fixture.</Summary>

${body}`;

const stories: Story[] = [
  {
    id: "summary",
    title: "Summary + stats",
    note: "First fold: short answer, then scannable facts.",
    source: `<Summary>
Keep the closed catalog. Enrich the blocks, not the authoring language.
<Stat label="Catalog" value="30" hint="semantic blocks" />
<Stat label="Hours" value="4" hint="yoru to hiru" />
<Chip label="Recommended" tone="decision" />
</Summary>`,
  },
  {
    id: "decision",
    title: "Decision columns",
    note: "Proposal composition: options side by side, one marked recommended.",
    source: `<Decision id="gallery-decision" question="How should options be compared?" status="recommended" layout="columns">
<Option id="gallery-columns" title="Columns" recommended>
<Tradeoff title="Scan in one glance" kind="pro">Trade-offs sit in parallel.</Tradeoff>
<Tradeoff title="Narrow screens stack" kind="con">The same options reflow.</Tradeoff>
<Chip label="Recommended" tone="decision" />
</Option>
<Option id="gallery-stack" title="Stack">
<Tradeoff title="Familiar reading" kind="pro">Keeps a long argument linear.</Tradeoff>
</Option>
</Decision>`,
  },
  {
    id: "risks",
    title: "Callouts and risks",
    note: "Tone and severity are labelled in text, not color alone.",
    source: `<Callout tone="note">Notes change interpretation.</Callout>
<Callout tone="warning">Warnings name a failure mode.</Callout>
<Risk id="gallery-risk" severity="high">Parser drift if the two catalogs disagree.</Risk>`,
  },
  {
    id: "code",
    title: "Code, tabs, and diff",
    note: "Bounded excerpts with copy, language, and labelled before/after.",
    source: `<Tabs>
<Tab id="gallery-rust" label="check.rs">
<Code language="rust" filename="preflight.rs" source="validate_source(bytes, catalog)" />
</Tab>
<Tab id="gallery-ts" label="parse.ts">
<Code language="ts" filename="parse.ts" source="parseArtifact(source, path, kind, catalog)" />
</Tab>
</Tabs>
<Diff language="text" filename="catalog.ts" before="unrestricted MDX" after="closed catalog AST" />`,
  },
  {
    id: "tree-diagram",
    title: "File tree and diagram",
    note: "Structure as a tree; relations as labelled arrows.",
    source: `<FileTree root="artifact/">artifact.json
artifact.mdx
feedback.jsonl
assets/</FileTree>
<Diagram id="gallery-flow" summary="Source is validated twice before the reader paints it.">
artifact.mdx → preflight → reader
</Diagram>`,
  },
  {
    id: "plan",
    title: "Timeline and open questions",
    note: "Plan-review composition: owners, when, and unresolved questions.",
    source: `<Timeline>
<Step id="gallery-step" title="Validate before opening" when="Day 1" owner="Agent">
Reject executable author syntax.
</Step>
</Timeline>
<OpenQuestion id="gallery-open" owner="Human">Should incident reports become a seventh archetype?</OpenQuestion>`,
  },
  {
    id: "pr",
    title: "File cards",
    note: "PR walkthrough composition: attention labelled on each file.",
    source: `<FileCard id="gallery-file" path="src/cache.rs" attention="attention" stats="+24 −4">
<Diff language="rust" before="api.call(token)" after="cache.get_or_fetch(token)" />
</FileCard>
<FileCard id="gallery-safe" path="src/types.rs" attention="safe" stats="+6 −2" />`,
  },
  {
    id: "research",
    title: "Glossary, details, mockup",
    note: "Research composition: terms, disclosure, a local visual.",
    source: `<Glossary title="Terms">
<Term id="gallery-term" name="Catalog">The closed set of semantic components the reader will paint.</Term>
</Glossary>
<Details summary="Why the catalog stays closed">
<Callout tone="decision">The reader never evaluates author source.</Callout>
</Details>
<Mockup id="gallery-mock" caption="Empty-state direction A">Quiet heading, one action, no illustration.</Mockup>`,
  },
  {
    id: "question",
    title: "Question controls",
    note: "Radios, checks, text, and explicit approval — separate, labelled.",
    source: `<Question id="gallery-question" prompt="Is this block ready?" why="The answer directs the next revision.">
<Choice id="gallery-yes" value="yes">Yes, continue</Choice>
<Choice id="gallery-no" value="no">No, revise it</Choice>
<MultiChoice id="gallery-docs" value="docs">The gallery is enough to fine-tune</MultiChoice>
<FreeResponse id="gallery-note" label="Required revision" placeholder="Name one concrete change" />
<Approval id="gallery-ok" label="Approve this catalog" />
</Question>`,
  },
];

const flattenRoots = (nodes: RenderNode[]): RenderNode[] =>
  nodes.flatMap((node) => (node.type === "root" ? flattenRoots(node.children) : [node]));

export const storyChildren = (source: string): RenderNode[] => {
  const parsed = parseArtifact(wrap(source), "gallery.mdx", "freeform", catalog);
  if (!parsed.root || parsed.root.type !== "root") return [];
  let droppedSummary = false;
  return flattenRoots(parsed.root.children).filter((node) => {
    if (node.type === "component" && node.name === "ArtifactHeader") return false;
    if (node.type === "component" && node.name === "Summary" && !droppedSummary) {
      droppedSummary = true;
      return false;
    }
    return true;
  });
};

export function Gallery({ artifactId }: { artifactId?: string | null }) {
  const [hour, setHour] = useHour();
  const artifactHref =
    artifactId && artifactId !== "unknown"
      ? `/?artifact=${encodeURIComponent(artifactId)}`
      : undefined;
  return (
    <div className="reader-shell">
      <header className="reader-chrome">
        <a className="orihon-mark" href="/gallery" aria-label="Orihon catalog gallery">
          <span aria-hidden="true">折</span>
          <span>orihon</span>
        </a>
        <div className="reader-identity">
          <span>catalog gallery</span>
        </div>
        <div className="chrome-tools">
          {artifactHref ? <a href={artifactHref}>Back to artifact</a> : null}
          <HourMenu hour={hour} onChange={setHour} />
        </div>
      </header>
      <main id="artifact-content" className="gallery-shell">
        <header className="gallery-intro">
          <p className="artifact-kind">catalog</p>
          <h1>Building blocks</h1>
          <p className="reader-goal">
            Every semantic block the closed catalog can paint, in the current Dotto hour.
            This is the fine-tune surface — not a second design system.
          </p>
        </header>
        <div className="gallery-grid">
          {stories.map((story) => (
            <section key={story.id} className="gallery-story" aria-labelledby={story.id}>
              <h2 id={story.id}>{story.title}</h2>
              <p>{story.note}</p>
              <div className="reading-column">{renderNodes(storyChildren(story.source))}</div>
            </section>
          ))}
        </div>
      </main>
    </div>
  );
}
