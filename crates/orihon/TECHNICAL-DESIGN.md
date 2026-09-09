# Orihon v1 technical design document

**Status:** implementation handoff  
**Scope:** the first local-only Orihon release  
**Companion decisions:** [framework ADR 0007](../../docs/adr/0007-orihon-module-and-project-home.md), [Orihon ADR 0001](docs/adr/0001-constrained-mdx-catalog-and-safe-reader.md), and [Orihon ADR 0002](docs/adr/0002-loopback-review-and-anchored-feedback.md)

## 1. Product definition

Orihon is a local reading and review surface for agent-authored documents. It sits
between plain Markdown and a hand-built web application:

- an agent writes concise, constrained MDX;
- Orihon renders it with a curated React catalog and Koi reading theme;
- a human reads, comments, and answers structured questions in the browser;
- the human submits one deliberate batch;
- the agent reads that batch through the Orihon CLI, updates the source, and the
  reader live-reloads.

Orihon is a Koi umbrella module, not a Junji method verb and not a Yokai driver. Its
name comes from *orihon*, an accordion-fold book: a document that can be consulted in
layers instead of consumed as an unbroken wall of prose.

## 2. Problem and success criteria

Agent chat is an efficient transport for short exchanges. It is a poor medium for a
plan with alternatives, evidence, diagrams, code context, and questions that require
deliberate answers. Plain Markdown remains durable and cheap to author, but it cannot
provide a consistent review interaction. Hand-authored HTML can, but asks the agent to
recreate a reader and design system for every document.

Orihon succeeds when:

1. An agent can create a valid, useful artifact with a small catalog and an ordinary
   MDX editing loop.
2. A reader can understand the current decision or question before needing the deep
   detail.
3. Feedback arrives as one coherent batch with enough source identity for an agent to
   act on it.
4. A later session can reconstruct the artifact, its review history, and its source
   from the filesystem.
5. The visual reader is calmer and more legible than an agent-generated dashboard.

## 3. Research foundation

| Finding | Orihon consequence |
|---|---|
| Thariq Shihipar's HTML-first planning work treats the artifact as the human-agent collaboration interface, rather than as prettier Markdown. | Use rich artifacts for decisions, review, research, and explanations. Do not produce them for routine chat. |
| The Casdoc field study found readers preferred selectively revealed, non-linear developer documentation, while warning that hidden material needs clear structure. | Put the decision/question and summary first. Use labeled disclosure for evidence and detail, never mystery navigation. |
| USWDS recommends a long-form measure around 45 to 90 characters, with 66 as a useful target, and at least 1.5 line height for long text. | Default body prose to Geist at 17px, 1.7 line height, and a 65 to 75ch measure. |
| WCAG 2.1 AA SC 1.4.12 requires no loss of content or function when readers increase text and paragraph spacing. | No clipped text, fixed-height prose panels, or controls that depend on tight text metrics. |
| The W3C Web Annotation model uses text position plus quote selectors to make annotations resilient. | Store semantic component ID, source span, quote, prefix/suffix, and revision for comments. |
| MDX is a programming language. Its official compiler documentation warns that evaluation executes JavaScript. | Parse MDX but never evaluate author source. Restrict it to the Orihon catalog. |
| The [humanizer skill](../../.claude/skills/humanizer/SKILL.md) identifies recurring AI-document failures: padded significance, vague claims, chatbot framing, uniform rhythm, generic endings, and low information density. | Writing quality is a mandatory skill review, not a subjective CLI gate. |

Primary references:

- [HTML is the new markdown](https://www.lennysnewsletter.com/p/html-is-the-new-markdown-how-anthropic)
- [Casdoc developer-documentation field study](https://dl.acm.org/doi/10.1145/3544549.3585767)
- [USWDS typography guidance](https://designsystem.digital.gov/components/typography/)
- [WCAG text-spacing criterion](https://www.w3.org/WAI/WCAG22/Understanding/text-spacing)
- [W3C Web Annotation Protocol](https://www.w3.org/TR/annotation-protocol/)
- [MDX compiler security warning](https://mdxjs.com/packages/mdx/)

## 4. Reader and writing contract

### 4.1 Information order

Every guided artifact uses the following visible order:

1. **What needs attention:** title, artifact kind, authoring revision, and current
   decision/question.
2. **The short answer:** summary and recommendation, if there is one.
3. **The reader's job:** a choice, free response, approval, or invitation to comment.
4. **The argument:** options, trade-offs, evidence, diagrams, code, and risks.
5. **Reference detail:** disclosures, glossary terms, source links, and supporting
   material.

The first three are never hidden. The fourth may use progressive disclosure only when
the heading explains what lies behind it.

### 4.2 Prose rules for `skills/orihon/references/writing.md`

The skill applies the technical portion of the humanizer guidance:

- State the concrete point first. Use "is", "has", and named actors when they are
  clearer than elaborate verbs.
- Give one claim per sentence where practical; put evidence, source links, code
  locations, and uncertainty beside the relevant claim.
- Give each section one reader question to answer. Merge sections that merely repeat
  the same point.
- Use the natural number of options or risks. Do not manufacture three-item lists.
- Remove chat framing such as "here is an overview", sycophantic acknowledgements, and
  generic wrap-up paragraphs.
- Do not inflate importance, use vague attributions, or fill missing facts with
  plausible language. State uncertainty plainly.
- Reuse the clearest domain term instead of cycling through synonyms.
- Vary sentence and paragraph length naturally, but do not add personality, metaphor,
  or informal asides to technical material unless the user supplied that voice.
- Use components because they clarify a relationship, comparison, action, or source
  reference. A component is not decoration.

The skill's final review asks: "What is new in each sentence?", "Can the reader act
without opening every disclosure?", and "Could a person identify the evidence for each
important claim?"

### 4.3 Visual requirements

The reader uses Base UI primitives plus Tailwind. It inherits Dotto's semantic color
system, not its marketing-page density:

| Role | Requirement |
|---|---|
| Canvas | Dotto yoru by default for dark preference and hiru for light preference; persist an explicit hour choice. |
| Body | Geist, 17px minimum, `line-height: 1.7`, `max-width: 72ch`; no pixel face. |
| Headings | Geist first; Geist Pixel Square is allowed only for short page title/chrome accents. |
| Technical text | Geist Mono for code, paths, commands, IDs, and compact metadata. |
| Contrast | Normal text at least 4.5:1. Never communicate state with color alone. |
| Surfaces | Dotto tonal layers, 1px borders, and restrained sakura accent bloom. No gray soft shadows, glassmorphism, or decorative gradients. |
| Motion | Feedback motion at 120 to 180ms. `prefers-reduced-motion` disables ambient effects and makes feedback immediate. |
| Layout | Main reading column; contextual outline and feedback affordance on wide screens; stacked layout on narrow screens. |

The four Koi hours use the token values in root `DESIGN.md`. The reader owns its own
Tailwind semantic aliases such as `--orihon-canvas`, `--orihon-ink`,
`--orihon-muted`, `--orihon-border`, `--orihon-accent`, and
`--orihon-selection`; it never hard-codes one-off hex values.

## 5. Artifact format

### 5.1 Bundle

Draft bundles start at `.koi/orihon/artifacts/drafts/<id>/`. `orihon ignore` adds the
draft-workspace rule only after the user confirms. A durable artifact is the same
directory moved to the user-selected normal project location.

```text
<artifact>/
├── artifact.json
├── artifact.mdx
├── feedback.jsonl
└── assets/
```

`artifact.json` is the stable identity record:

```json
{
  "format": "orihon.artifact/v1",
  "id": "state-storage",
  "title": "Where should review state live?",
  "archetype": "proposal",
  "catalog_version": 1,
  "created_at": "2026-09-05T20:00:00Z",
  "theme": "koi"
}
```

`id` matches `[a-z][a-z0-9-]{1,62}` and is immutable after creation. The source
revision is not stored as mutable metadata; it is `sha256:` of `artifact.mdx` bytes at
the time an event or server state references it.

### 5.2 Closed MDX profile

Allowed:

- CommonMark and GFM prose, headings, links, lists, fenced code, tables, emphasis, and
  bundle-local images.
- Registered PascalCase Orihon components.
- Literal string, number, and boolean component props.
- Nested catalog components only in slots declared by the catalog.

Rejected:

- `import`, `export`, ESM, JavaScript expressions, spreads, fragments, and dynamic
  values.
- Raw HTML, author-supplied `className` or `style`, unknown lower-case HTML tags, and
  arbitrary React imports.
- Asset paths outside `assets/`, absolute paths, symlinks escaping the bundle, and
  remote embedded images.

### 5.3 First catalog

The initial TypeScript catalog contains semantic document elements, not generic layout
primitives:

| Component | Required props / children | Purpose |
|---|---|---|
| `ArtifactHeader` | `title`, `kind` | Reader orientation. |
| `Summary` | children | Concise visible answer. |
| `Section` | `id`, `title`, children | Navigable, commentable section. |
| `Callout` | `tone`, children | Bounded warning, note, or decision context. |
| `Decision` | `id`, `question`, `status`, children | The decision under review. |
| `Option` | `id`, `title`, children | A comparable alternative. |
| `Tradeoff` | `title`, children | Concrete cost or benefit. |
| `Risk` | `id`, `severity`, children | A risk with visible severity label. |
| `Evidence` | `source`, children | Claim support. |
| `Code` | `language`, `source` | Read-only code excerpt. |
| `FileTree` | `root`, children | Project-structure context. |
| `Diff` | `before`, `after`, `language` | Read-only change explanation. |
| `Timeline` | children | Ordered change or investigation sequence. |
| `Step` | `id`, `title`, children | Timeline child. |
| `Diagram` | `id`, `summary`, children | Declarative node/edge diagram; summary is mandatory. |
| `Details` | `summary`, children | Labeled progressive disclosure. |
| `Question` | `id`, `prompt`, `why`, children | Structured human input. |
| `Choice` | `id`, `value`, children | One choice within a question. |
| `MultiChoice` | `id`, `value`, children | Multiple choice within a question. |
| `FreeResponse` | `id`, `label`, `placeholder` | Short or long response. |
| `Approval` | `id`, `label` | Explicit approval input. |

Every component that can receive a whole-element comment has an `id`. `Code` and
Markdown prose are commentable through their containing `Section` plus text selection.
The catalog must describe component intent, props, slots, accessibility behavior,
generated-doc text, and anti-patterns.

## 6. Parsing, validation, and rendering

```text
artifact.mdx
     │
     ├── Rust: `orihon check`
     │     parse/inspect closed profile → catalog manifest validation
     │     → human or JSON diagnostics
     │
     └── React reader
           JS MDX parser → same profile validation → serializable render AST
           → fixed catalog registry → Base UI/Tailwind surface
```

The browser uses the mature JavaScript MDX parser ecosystem but never calls MDX
`compile`, `run`, `evaluate`, `eval`, or `new Function` on authored source. It lowers
validated MDX nodes into Orihon's render AST and dispatches only to the static registry.

The Rust preflight parser is a lint-only implementation. It does not render JSX or run
JavaScript. It validates the manifest, source positions, profile restrictions,
archetype requirements, ID uniqueness, and asset containment. Its exact parser crate is
an implementation choice; fixture parity with the reader is mandatory.

The catalog source is TypeScript. The reader build deterministically generates:

```text
crates/orihon/generated/catalog.json
skills/orihon/references/catalog.md
```

Rust embeds `catalog.json`. CI regenerates both files and fails on a diff.

## 7. Feedback contract

### 7.1 Target

```json
{
  "component_id": "option-jsonl",
  "source_span": { "start": 421, "end": 612, "line": 24, "column": 1 },
  "text_quote": {
    "exact": "A JSONL event log keeps batches inspectable.",
    "prefix": "The recommendation is simple. ",
    "suffix": " It also supports incremental reads."
  },
  "revision": "sha256:..."
}
```

`component_id` is the primary semantic target. `source_span` is a fast source-edit
hint. `text_quote` is used only for a text selection and supports re-anchoring after
edits. A target with no selected text may omit `text_quote`.

On a source revision change, resolve in this order:

1. matching component ID;
2. unique exact quote inside that component;
3. unique exact quote in the document;
4. otherwise mark the target stale.

Never change the historical event. Derived reader state may record a current
presentation anchor separately.

### 7.2 JSONL

Each line is one complete JSON object. The server is the only writer. A submitted batch
is exactly one append plus file sync.

```json
{
  "format": "orihon.feedback/v1",
  "seq": 7,
  "type": "batch_submitted",
  "at": "2026-09-05T20:03:11Z",
  "artifact_id": "state-storage",
  "batch_id": "018e8df6-7d2f-7bcc-9db8-0d7b1a8a1a12",
  "items": [
    {
      "feedback_id": "018e8df6-7d2f-7bcc-9db8-0d7b1a8a1a13",
      "kind": "comment",
      "body": "The recovery path needs a failure case.",
      "target": { "component_id": "recovery", "revision": "sha256:..." }
    },
    {
      "feedback_id": "018e8df6-7d2f-7bcc-9db8-0d7b1a8a1a14",
      "kind": "response",
      "question_id": "storage-choice",
      "value": "jsonl"
    }
  ]
}
```

`agent_acknowledged` and `comment_resolved` are later append-only events and reference
the applicable batch or feedback ID. Browser drafts never reach JSONL before Send batch.

## 8. Local service and API

`orihon open <id>` starts or reuses one background Tokio/Axum process per artifact. It
binds loopback on an OS-selected port. There is no account, token, or remote listener
in v1. The server must bind `127.0.0.1` and `::1` only and reject cross-origin browser
requests.

The runtime descriptor is outside the artifact bundle and worktree. It is keyed by
canonical project path plus artifact ID and contains:

```json
{
  "artifact_id": "state-storage",
  "pid": 42891,
  "port": 51837,
  "instance_id": "018e8df6-7d2f-7bcc-9db8-0d7b1a8a1a15",
  "source_revision": "sha256:..."
}
```

Create the descriptor atomically. A second `open` reads it, confirms process liveness
and `GET /v1/health` instance ID equality, then reuses the process. On failure it
removes the stale descriptor and retries creation. This is intentionally weaker than an
advisory lock; concurrent-create tests must document the residual race.

| Method | Path | Caller | Purpose |
|---|---|---|---|
| `GET` | `/v1/health` | CLI | PID-descriptor health and instance ID. |
| `GET` | `/v1/artifacts/:id/source` | reader | MDX bytes and source revision. |
| `GET` | `/v1/artifacts/:id/feedback?since=<seq>` | CLI/reader | submitted events or derived state. |
| `POST` | `/v1/artifacts/:id/batches` | reader | validate and append one batch. |
| `GET` | `/v1/artifacts/:id/events` | reader/CLI | SSE; honors `Last-Event-ID`. |

SSE event types are `revision_changed`, `feedback_submitted`, and `server_stopping`.
`orihon watch` prints `feedback_submitted` payloads as JSONL and resumes from the last
sequence. `orihon feedback --wait 15s` uses the same sequence cursor but returns after
the first new batch or timeout.

The server watches `artifact.mdx` and `assets/`. It hashes source after a stable write,
runs preflight, and emits `revision_changed` only when the new source validates. Invalid
disk edits remain visible as reader diagnostics and do not replace the last valid render.

## 9. Commands and user flow

```text
orihon init
orihon ignore
orihon new <id> --archetype <name> [--durable]
orihon check <path> [--format human|json]
orihon open <id>
orihon stop <id>
orihon feedback <id> [--since <seq>] [--wait <duration>] [--format jsonl]
orihon watch <id>
orihon catalog [--format markdown|json]
orihon import <id> <file>
orihon promote <id>
```

First use:

```text
npx skills add getkoi/koi
./install.sh
orihon init
orihon ignore                 # preview and confirm
/orihon proposal              # explicit skill invocation
```

The skill then creates a draft, reads its generated catalog/archetype guidance, writes
MDX, runs `check` until it passes, and opens the reader. It never auto-downloads a
missing binary and never opens an artifact unless the user explicitly invoked Orihon.

## 10. Implementation layout

```text
crates/orihon/
├── Cargo.toml
├── build.rs
├── DESIGN.md
├── TECHNICAL-DESIGN.md
├── HANDOFF.md
├── docs/adr/
├── generated/catalog.json
├── reader/
│   ├── package.json
│   ├── pnpm-lock.yaml
│   ├── vite.config.ts
│   └── src/{catalog,mdx,reader,review,theme}/
├── src/
│   ├── main.rs
│   ├── cli/
│   ├── artifact/
│   ├── server/
│   └── embedded.rs
└── tests/fixtures/

skills/orihon/
├── SKILL.md
├── references/{workflow,authoring,archetypes,writing,catalog}.md
└── templates/artifact.mdx
```

Add `crates/orihon` explicitly to the root Cargo workspace. Add `skills/orihon` to the
plugin manifest and existing skill linker. Add the binary to the Koi installer and
document the Node/pnpm source-build requirement.

## 11. Verification

The implementation is incomplete until all of these pass:

- Rust preflight and browser parsing agree on the valid/invalid MDX fixture corpus.
- Generated manifest and skill catalog reference are current.
- Invalid source returns structured diagnostics and never executes JavaScript.
- Batch submission produces one JSONL event and no partial feedback is visible.
- Comments retain source ID, span, quote, and revision; changed source re-anchors or
  visibly marks them stale.
- `open` reuses a healthy descriptor; stale descriptors recover; stop removes runtime
  state.
- `watch` resumes after disconnection and `feedback --wait` returns only a submitted
  batch or timeout.
- Bundle-local assets render; path traversal and external embeds fail validation.
- Every catalog component has keyboard, contrast, reduced-motion, narrow-viewport, and
  text-spacing coverage.

## 12. Explicitly deferred

Static export, hosted collaboration, project catalog extensions, arbitrary source
editing in the reader, and automatic use by Junji/Yokai are out of v1. The exact Rust
MDX parser crate, server idle timeout, PID takeover flag, and final acknowledgement
state machine are implementation choices that must be recorded before their respective
work begins.
