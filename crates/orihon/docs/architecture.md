# Orihon architecture

Orihon is a local reading and review surface for agent-authored documents. An
agent writes constrained MDX; a person reads it in an embedded React reader and
sends one feedback batch; the agent reads that batch from disk. It is an
independent koi module — not a junji verb and not a yokai feature.

Glossary: [`CONTEXT.md`](../CONTEXT.md). Decisions: [`docs/adr/`](adr/).
Agent orientation: [`AGENTS.md`](../AGENTS.md).

## Disk contract

A draft lives at `.koi/orihon/artifacts/drafts/<id>/`. That project home
survives junji `consolidate`. Promotion moves the same four entries to a path
the user picks.

```text
artifact.json
artifact.mdx
feedback.jsonl
assets/
```

`artifact.json` holds the immutable id, archetype, `catalog_version`, and
`theme: "dotto"`. The source revision is not a field in that file. It is
`sha256:` of the exact `artifact.mdx` bytes at the moment source or feedback
refers to them.

Runtime state (pid, port, instance id) lives in the per-user cache, keyed by
canonical project path plus artifact id. `ORIHON_RUNTIME_DIR` overrides that
path for tests.

## Two parsers, one catalog

Authors write CommonMark plus registered PascalCase components with literal
props. Imports, expressions, raw HTML, `className`, `style`, and remote embeds
are rejected.

The TypeScript catalog under `reader/src/catalog/` is the contract. Its build
emits `generated/catalog.json` for Rust and `skills/orihon/references/catalog.md`
for the skill. Rust embeds the manifest. CI fails if those files drift.

```text
artifact.mdx → Rust preflight (`orihon check`)
artifact.mdx → reader AST (`orihon open`)
```

Rust preflight uses `markdown-rs` in MDX mode and inspects the mdast. The
reader uses the JavaScript MDX parser, lowers nodes into a render AST, and
dispatches only to a static registry. Neither path compiles or evaluates author
source. Acceptance is the shared fixture corpus under `tests/fixtures/`.

## Review loop

`orihon open <id>` starts or reuses one Tokio/Axum process for that artifact.
The process binds `127.0.0.1` and `::1` only. A second `open` reuses the
descriptor after `GET /v1/health` matches pid and instance id. There is no idle
timeout and no takeover flag. `orihon stop <id>` is the explicit shutdown.

A reader can comment on a selected quote or on a rendered block. Comment mode
is off until Ctrl/⌘I. The stored **historical target** is component id, source
span, optional text quote, optional `origin` (`selection` | `element`), and the
source revision at submit time. The reader later derives a **presentation
anchor**, or marks the comment stale. It never rewrites the JSONL line.

Comments and answers stay in the browser until **Send batch**. That click
appends one `batch_submitted` line to `feedback.jsonl`. `orihon reply` appends
an `agent_replied` event on the same log. The server is the only writer.

| Method | Path | Purpose |
|---|---|---|
| `GET` | `/v1/health` | Descriptor liveness and instance id |
| `GET` | `/v1/artifacts/:id/source` | MDX bytes and source revision |
| `GET` | `/v1/artifacts/:id/feedback?since=` | Submitted events |
| `POST` | `/v1/artifacts/:id/batches` | Append one batch |
| `GET` | `/v1/artifacts/:id/events` | SSE: revision, feedback, stop |

The server watches `artifact.mdx` and `assets/`. It emits `revision_changed`
only after a valid write. An invalid save keeps the last good render and shows
diagnostics.

## Visual ownership

| Layer | Owner | Lives in |
|---|---|---|
| Overlay paper tokens and reader CSS | Orihon | `reader/src/theme.css`, [`DESIGN.md`](../DESIGN.md) |
| Reader React primitives | Orihon | `reader/src/ui/` |
| Catalog building blocks | Orihon | `render.tsx` + `theme.css` |

Body type is system sans at ~15.5px, line-height 1.65, measure 68ch. Titles are
Georgia / `ui-serif`. Mono is chrome, paths, code, and quotes. Hours are out of
chrome. `koi` is a rejected theme name.

## Crate layout

The crate is flat modules plus an embedded Vite build. Released binaries
include `reader/dist` through `embedded.rs`. Source builds need Node >= 20.19
and pnpm.

```text
crates/orihon/
  src/
    main.rs          CLI
    artifact.rs      bundle paths, init, promote, ignore
    catalog.rs       embedded manifest
    preflight.rs     Rust MDX lint
    server.rs        loopback Axum + descriptors
    feedback.rs      JSONL events
    embedded.rs      reader assets
  reader/src/
    catalog/         TypeScript source of truth
    mdx/             parse, no evaluate
    reader/          chrome, render, comments
    review/          selection, reanchor, highlights
    gallery/         `/?gallery=1`
  generated/catalog.json
  docs/adr/
skills/orihon/
```

## CLI

```text
orihon init
orihon ignore
orihon new <id> --archetype <name> [--durable]
orihon check <path> [--format human|json]
orihon open <id>
orihon stop <id>
orihon feedback <id> [--since <seq>] [--wait <duration>]
orihon reply <id> --to <feedback_id> --body "..."
orihon watch <id>
orihon catalog [--format markdown|json] [--open]
orihon import <id> <file>
orihon promote <id>
```

`ignore` prints the `.gitignore` diff and waits for confirmation. `promote`
asks for a destination before moving a bundle.

## Decisions

| ADR | Decision |
|---|---|
| [framework 0007](../../../docs/adr/0007-orihon-module-and-project-home.md) | Independent module; drafts under `.koi/orihon/` |
| [0001](adr/0001-constrained-mdx-catalog-and-safe-reader.md) | Closed MDX; TypeScript catalog; no eval |
| [0002](adr/0002-loopback-review-and-anchored-feedback.md) | Loopback writer; Send batch; anchored feedback |
| [0003](adr/0003-markdown-rs-ast-for-rust-preflight.md) | `markdown-rs` for Rust preflight |
| [0004](adr/0004-runtime-descriptors-in-user-cache.md) | Descriptors in user cache |
| [0005](adr/0005-no-server-idle-timeout-in-v1.md) | No idle timeout |
| [0006](adr/0006-no-explicit-server-takeover.md) | No takeover flag |
| [0007](adr/0007-dotto-first-class-design-language.md) | Built-in language identifier is `dotto` |
| [0008](adr/0008-selection-comments-and-derived-anchors.md) | Select any text; derive presentation anchors |
| [0009](adr/0009-agent-replies-on-the-same-jsonl.md) | `orihon reply` appends `agent_replied` |
| [0010](adr/0010-overlay-paper-reader.md) | Reader paints overlay B / light paper |
| [0011](adr/0011-comment-mode-element-targets.md) | Comment mode; element and selection origins |
