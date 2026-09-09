# Orihon implementation handoff

Read this before starting implementation. It is the execution companion to
[TECHNICAL-DESIGN.md](TECHNICAL-DESIGN.md), which is the binding technical design.

## First facts

- Orihon is an independent Koi module with its own `orihon` binary and
  `skills/orihon/` helper skill.
- It is explicit-only. Do not have Junji, Yokai, or an agent automatically create or
  open an artifact.
- The user writes constrained MDX. It is not executable MDX.
- The reader is React + Base UI + Tailwind, built by pnpm/Vite and embedded in the
  Rust binary.
- Rust validates source for the agent correction loop. The browser parses/renders the
  same closed profile without evaluating it.
- The review service is Axum on loopback only. It has no v1 authentication.
- Feedback is append-only JSONL. Send batch is one atomic event.

## Required reading

1. [TECHNICAL-DESIGN.md](TECHNICAL-DESIGN.md)
2. [DESIGN.md](DESIGN.md)
3. [ADR 0007](../../docs/adr/0007-orihon-module-and-project-home.md)
4. [ADR 0001](docs/adr/0001-constrained-mdx-catalog-and-safe-reader.md)
5. [ADR 0002](docs/adr/0002-loopback-review-and-anchored-feedback.md)
6. Root [PRODUCT.md](../../PRODUCT.md) and [DESIGN.md](../../DESIGN.md) before reader
   UI work.
7. [AGENTS.md](../../AGENTS.md) before modifying workspace, skills, installer, or
   site documentation.

## Deliverable map

| Deliverable | Location |
|---|---|
| Rust binary and library | `crates/orihon/` |
| Embedded reader | `crates/orihon/reader/` |
| Generated catalog manifest | `crates/orihon/generated/catalog.json` |
| Shared parser fixtures | `crates/orihon/tests/fixtures/` |
| Agent helper skill | `skills/orihon/` |
| Framework ADR | `docs/adr/0007-orihon-module-and-project-home.md` |
| Module ADRs | `crates/orihon/docs/adr/` |

## Build order

### 1. Scaffold the contracts

Create the crate and add it explicitly to the root Cargo workspace. Define:

- artifact bundle paths and `artifact.json`;
- catalog manifest shape and generator interface;
- Rust diagnostic type;
- feedback event types and JSONL serialization;
- fixture format shared by Rust and reader tests.

Do this before a server or polished UI. The catalog and fixtures are the contract that
keeps the two validation paths honest.

### 2. Implement preflight

Implement `orihon check <path> --format json` first. It must reject forbidden MDX,
unknown components, invalid literal props, duplicate IDs, invalid asset paths, and
archetype violations. Its diagnostics include path, line, column, rule, and message.

Add valid and invalid fixtures as every rule is implemented. Do not accept MDX source
by evaluating JavaScript in Rust, Node, or the browser.

### 3. Build catalog and reader shell

Create `reader/` as a pnpm/Vite React package:

- TypeScript catalog is the source of truth.
- Build emits `generated/catalog.json` and the skill's catalog reference.
- Use Base UI only for behavior and accessibility; Tailwind owns visual styling.
- Implement Dotto-derived semantic tokens and the reading shell before decorative
  variants.
- Parse MDX to an AST, enforce the same source restrictions, and lower to a static
  catalog registry.

Run the reader's fixture suite against the same files as Rust. Do not use MDX
`evaluate`, `run`, `compile` output, `eval`, or `new Function`.

### 4. Wire Cargo embedding

`build.rs` invokes the pinned pnpm build and embeds the generated static reader assets.
Make the failure clear when Node or pnpm is unavailable. A source build is allowed to
require them because that was explicitly decided. A released binary must not.

### 5. Implement bundle commands

Implement `init`, `ignore`, `new`, `catalog`, `check`, `import`, and `promote`.

- `ignore` previews the exact `.gitignore` diff and requires confirmation.
- `new` creates the draft bundle below `.koi/orihon/artifacts/drafts/`.
- `--durable` and `promote` ask where the complete bundle should move.
- `import` copies only into `assets/`.
- Never silently delete, move, track, or overwrite user content.

### 6. Implement local review loop

Implement `open`, `stop`, `feedback`, and `watch`:

- Axum serves embedded static assets and `/v1/` endpoints on loopback.
- The PID descriptor is atomically created outside the worktree and contains a random
  `instance_id`.
- A second open reuses only a process whose PID and health endpoint match that instance.
- The server is the sole JSONL writer.
- Use HTTP JSON for normal operations and resumable SSE for reload and feedback events.
- Reader drafts stay local until Send batch creates exactly one JSONL event.

### 7. Add comments and live reload

Implement source target collection, batch submission, re-anchoring, and stale display.
Then add file watching:

- preserve the event's original target and revision;
- resolve by component ID, then exact quote within component, then document quote;
- visibly mark failure to resolve;
- retain the last valid render when a watched source save is invalid.

### 8. Add skill and release wiring

Create the thin user-invocable `skills/orihon/SKILL.md` and progressive references.
Generate `references/catalog.md`. Add Orihon to the plugin manifest, README,
install script, and docs navigation. Keep Orihon distinct from Junji's ten verbs.

## Non-negotiable reader bar

- Body: Geist, at least 17px, generous leading, 65 to 75ch maximum measure.
- Code and metadata: Geist Mono.
- Pixel type: sparse heading/chrome use only, never long-form prose.
- Visible first fold: current question/decision, short answer, and reader action.
- Details are clearly labeled. Do not hide necessary context behind unlabeled tabs,
  hover, or visual-only diagrams.
- WCAG AA contrast, keyboard control, text-spacing resilience, responsive layout, and
  reduced-motion behavior are tests, not polish.
- Do not turn artifacts into card-grid dashboards. Every component must clarify a
  decision, relation, evidence item, or reader action.

## Non-negotiable authoring bar

- No imports, arbitrary expressions, raw HTML, inline style, remote embeds, or project
  component imports.
- Use only generated catalog guidance and literal props.
- Stable IDs are mandatory on commentable catalog components.
- Write concrete technical prose. Put sources and uncertainty beside claims.
- Remove chatbot greetings, generic overview openings, padded significance, invented
  authority, repetitive summaries, and generic conclusions.
- Use a prose audit only as advice. `orihon check` is structural and must not become a
  subjective style scorer.

## Known accepted risks

- Loopback-only without credentials trusts same-user local processes. Never bind a
  service beyond loopback in v1.
- PID descriptor coordination has a residual concurrent-start race because advisory
  locking was deliberately not chosen. Test atomic create and stale recovery.
- Human source edits are not reconciled with an agent's stale context. The reader
  reloads disk changes; the agent must reread source to see them.

## Before declaring v1 complete

- [x] Cargo workspace, pnpm build, embedded assets, installer, plugin manifest, and
      local skill linker include Orihon.
- [x] Rust and browser agree on all MDX fixtures.
- [x] `init → ignore → new → check → open` works from a clean project.
- [x] A reader can add text and component comments, complete a structured input, and
      send one batch.
- [x] `feedback`, bounded wait, and SSE watch expose only submitted batches.
- [x] Saved source live-reloads and correctly re-anchors or stales comments.
- [x] Promotion moves a complete, usable bundle to a user-confirmed location.
- [x] Accessibility and visual tests cover every catalog component in all Koi hours.
- [x] The skill authoring loop produces a valid artifact from each guided archetype.
