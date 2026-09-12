# Orihon technical design

**Status:** accepted implementation reference  
**Scope:** Orihon v1

This is the concise architecture reference. [TECHNICAL-DESIGN.md](TECHNICAL-DESIGN.md)
defines the complete v1 contract, research basis, reader rules, and data/API shapes.
[HANDOFF.md](HANDOFF.md) gives the implementation order and completion bar.

## Product vision

Orihon is koi's local-first surface for agent-authored documents that a person can
comfortably read, inspect, and answer. An agent writes constrained MDX using a
curated catalog. Orihon renders it as a polished local React application, where a
reader can annotate content or complete structured prompts. Submitted feedback is
durable on disk and available to the agent through the Orihon CLI.

Orihon is an independent koi module. It is neither a junji verb nor a yokai driver.
Its job is to make dense planning, research, explanations, and reviews easier for a
human to understand and steer.

## Goals

- Make long agent output pleasant to read and easy to navigate.
- Give agents a compact, safe component vocabulary instead of requiring bespoke HTML.
- Preserve the human-agent review loop on disk.
- Work locally without a hosted account, network service, or Node runtime at use time.
- Give agents deterministic validation diagnostics before they open an artifact.

## Non-goals

- Hosted collaboration, accounts, or public artifact URLs.
- Browser-based source editing or reconciliation of human disk edits.
- Arbitrary JSX, JavaScript expressions, imports, raw HTML, or inline styles in source.
- Project-defined catalog components in v1.
- Remote or arbitrary project-relative embedded assets.
- Static export in v1.
- Autonomous artifact creation: an agent uses Orihon only when a user explicitly asks.

## Position in koi

```text
koi
├── junji   method and durable project work
├── yokai   phase driver
├── tori    ACP connector
└── orihon  local artifact authoring and review surface
```

Orihon has an independent Rust crate and binary at `crates/orihon/`, plus an exported
helper skill at `skills/orihon/`. Its project home is `.koi/orihon/`.

## Artifact lifecycle

### Draft

`orihon new <id> --archetype <name>` creates a self-contained draft bundle under:

```text
.koi/orihon/artifacts/drafts/<id>/
├── artifact.mdx
├── artifact.json
├── feedback.jsonl
└── assets/
```

`orihon init` scaffolds `.koi/orihon/`. `orihon ignore` previews and, after explicit
confirmation, adds the artifact-workspace ignore rule to the repository `.gitignore`.
Drafts are disposable. The skill asks before discarding one.

### Durable promotion

When a user requests durability, the skill asks where to move the complete bundle.
The destination is a normal, tracked project location chosen by the user. Promotion
never silently copies a draft into tracked space.

The MDX source remains an ordinary file. A person may edit it directly. Orihon does
not attribute, merge, or reconcile that change with an agent's in-memory context.

## Source and catalog contract

Orihon source is a closed MDX profile:

- CommonMark prose and registered Orihon catalog components are allowed.
- Component props are literal strings, numbers, booleans, or catalog-defined literal
  values.
- Every commentable component has a stable semantic `id`.
- Imports, exports, JavaScript expressions, raw HTML, inline styles, unknown
  components, and arbitrary React imports are rejected.
- Embedded assets resolve only inside the bundle's `assets/` directory.

The TypeScript catalog under `reader/src/catalog/` is authoritative. Its build emits:

- a machine-readable manifest embedded by Rust preflight validation;
- the React component registry used by the reader;
- generated component reference material at `skills/orihon/references/catalog.md`.

Guided v1 archetypes are `proposal`, `question-deep-dive`, `plan-review`,
`pr-walkthrough`, and `research-brief`. `freeform` is allowed only through the same
catalog and must state its reader goal.

## Validation and rendering

```text
artifact.mdx
    │
    ├── orihon check
    │     Rust preflight validates the constrained profile, catalog, IDs,
    │     archetype requirements, and asset paths.
    │
    └── orihon open
          embedded React reader parses MDX to an AST
          validates the same profile
          renders only registered React components
```

`orihon check` is the hard authoring gate. It returns structured diagnostics with
path, line, column, rule, and message so an agent can repair source in a tight loop.
The browser parser does not compile or evaluate author MDX as JavaScript.

Rust and the reader share valid and invalid MDX fixtures. CI must fail if the two
paths disagree on acceptance.

## Reader and visual system

The reader is a React application built by pnpm and Vite in `crates/orihon/reader/`.
Cargo invokes that build and embeds the resulting static assets in the `orihon`
binary. Building from source therefore requires compatible Node.js and pnpm; released
binaries do not.

The UI uses Base UI primitives and Tailwind CSS. It consumes `@getkoi/dotto` for
tokens and CSS primitives. Orihon owns React primitives that stamp those slots and
catalog building blocks composed from them:

- Geist is the body and headline face; body prose uses a comfortable reading measure
  around 65 to 75 characters and generous line height.
- Geist Mono marks commands, code, paths, and other technical material.
- Pixel display type is reserved for sparse reader chrome and headings, never prose.
- Dotto's yoru, yoi, asa, and hiru palettes provide token families. Reader content stays
  quieter than the marketing surface.
- Depth uses tonal layers, frames, and restrained accent bloom rather than gray
  drop shadows.

The reader meets WCAG 2.1 AA, works by keyboard, supports zoom and text-spacing
overrides, and honors `prefers-reduced-motion`.

## Comments and feedback

A comment target combines all available evidence:

```text
semantic component id + source span + selected text quote + source revision
```

Text comments retain exact quoted text with surrounding context. On source reload,
Orihon attempts to re-anchor comments by semantic ID, then quote and source span.
An unresolved target is visibly stale. Orihon never silently rewrites historical
comment targets.

Reader drafts remain in browser state. Clicking **Send batch** appends exactly one
atomic `batch_submitted` event to `feedback.jsonl`. That event contains the complete
set of comments and structured responses. Later acknowledgement and resolution events
refer to stable IDs within the batch.

## Local server and CLI interaction

`orihon open <id>` starts or reuses a loopback-only Axum server for that artifact and
opens its reader. The process binds an OS-assigned port; users and agents address
artifacts by ID, never by port.

The server provides versioned HTTP JSON endpoints for source and feedback, plus
resumable server-sent events for reload and `orihon watch`. The CLI supports bounded
waiting through `orihon feedback <id> --wait 15s`.

The selected v1 security boundary is loopback-only without client credentials. CORS
must reject other origins. This deliberately trusts processes running under the local
user account and is not suitable for a remotely exposed listener.

Server ownership is coordinated with an atomically created PID descriptor containing a
random instance ID. A second open health-checks that instance before reuse or stale
cleanup. This is weaker than an advisory lock and retains a small concurrent-start
race; that risk is accepted for v1 and must be tested.

The server watches source and bundle assets. A successful source change produces a new
content revision and live-reloads the reader.

## Skill contract

`skills/orihon/SKILL.md` is thin and user-invocable. It is a helper skill, not a
method. Its progressive references cover workflow, authoring, archetypes, writing,
and the generated catalog.

When explicitly invoked, the skill:

1. Verifies the `orihon` binary is available. It reports installation instructions if
   missing and does not auto-download it.
2. Initializes the project if necessary.
3. Creates or reopens a bundle, reads the fitting archetype and catalog references,
   and writes constrained MDX.
4. Runs `orihon check` until source is valid, then opens the reader.
5. Reads submitted feedback on demand, or uses bounded waiting only when the user asks.
6. Revises source, validates it again, and acknowledges or resolves feedback only after
   addressing it.

Writing is part of the skill contract, not a subjective CLI failure. The skill requires
plain, concrete, evidence-backed prose; one reader question per section; no chat
preamble or generic conclusion; honest uncertainty; and semantic components only when
they improve comprehension. A prose audit may advise but never block opening.

## CLI intent

```text
orihon init
orihon ignore
orihon new <id> --archetype <name> [--durable]
orihon check <path> [--format human|json]
orihon open <id>
orihon stop <id>
orihon feedback <id> [--since <seq>] [--wait <duration>]
orihon watch <id>
orihon catalog [--format markdown|json]
orihon import <id> <file>
orihon promote <id>
```

Exact argument shapes remain implementation work. The durable action always asks for a
destination before moving a bundle.

## Monorepo layout

```text
crates/orihon/
├── Cargo.toml
├── build.rs
├── DESIGN.md
├── docs/adr/
├── src/
│   ├── cli/
│   ├── artifact/
│   ├── server/
│   └── embedded.rs
├── reader/
│   ├── package.json
│   ├── pnpm-lock.yaml
│   ├── vite.config.ts
│   └── src/
│       ├── catalog/
│       ├── mdx/
│       ├── reader/
│       ├── review/
│       └── theme/
├── generated/catalog.json
└── tests/fixtures/

skills/orihon/
├── SKILL.md
├── references/
└── templates/
```

## Verification bar

- Rust preflight and reader parser agree on the shared MDX fixture corpus.
- Catalog manifest, generated skill reference, and TypeScript source are in sync.
- JSONL appends are atomic, event sequences are monotonic, and derived feedback state
  is correct.
- HTTP endpoint, PID descriptor, stale-process recovery, and SSE resume behavior are
  covered by integration tests.
- The reader supports keyboard comments and inputs, preserves drafts until submission,
  and handles stale anchors visibly.
- Live reload reflects valid MDX changes promptly.
- Visual and accessibility checks cover each catalog component and all Koi hours.

## Deferred decisions

- Exact v1 component list, prop grammar, and archetype-required sections.
- Rust parser implementation for preflight.
- PID descriptor filename, idle timeout, and explicit takeover behavior.
- Feedback acknowledgement and resolution state machine.
- Static export format and comment treatment.
