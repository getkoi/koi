# Context Map

**koi** is a multi-context repository. The product ships the **junji** method (exported skill) plus
runtime components that can drive it: **koi** (setup CLI), **yokai** (the fail-fast driver), a shared
**tori** crate (the ACP connector port), and a marketing **site**. Each context below keeps its own
ubiquitous language; this map ties them together.

> Start here for terminology, then open the glossary for the context you're working in.

## Contexts

- [Method (junji)](./skills/junji/CONTEXT.md) — the project-agnostic skill: the nine verbs, the `.koi/`
  project home and `.koi/run/` working folder, and phases as the agent runs them. Everything
  project-specific lives under `.koi/`, never in the skill.
- [Driver (yokai)](./crates/yokai/CONTEXT.md) — the Rust supervisor that runs a junji project
  unattended: it reads the working folder, runs phases through a coding agent (Plan → Build → Seal,
  then optional recovery), and verifies each against an objective gate. Turn prompts live in
  [`crates/yokai/prompts/`](./crates/yokai/prompts/).
- [komori](./crates/komori/CONTEXT.md) — local supervisor that watches unresolved GitHub review
  threads on one PR and drives one fresh **tori** turn per unseen thread. Not the driver and not a
  method.
- **tori** (shared kernel; glossary role: **Connector**) — [`crates/tori/`](./crates/tori/), the
  agent-facing ACP port yokai uses. Its vocabulary (Connector, Turn, Session, ACP adapter, Agent,
  Model, Effort, Progress event) is defined in the **Driver** glossary and shared from there. It is
  not duplicated into a separate file.
- **Site** (supporting) — [`site/`](./site/), the Astro marketing page for **koi** plus
  the `/docs` reading room (MDX under `site/src/content/docs/`; glossaries index at
  `/docs/reference/glossaries`). Product and brand language live in [`PRODUCT.md`](./PRODUCT.md).
  The pixel design system is **[dotto](./site/src/dotto/CONTEXT.md)** — hours, tokens, and open-box
  components specified in [`DESIGN.md`](./DESIGN.md) and implemented under
  [`site/src/dotto/`](./site/src/dotto/).

## Turn prompts

Yokai owns markdown turn prompts (not skills, not subagents) under [`crates/yokai/prompts/`](./crates/yokai/prompts/):
plan, seal, build-spec, coder, judge, repair, diagnose, fix.

Integration is in-process over **tori**. There is no `yokai-sdk` crate.

## Relationships

- **Method → Driver**: the junji method defines the `.koi/` contract: durable project home
  (`sensors/`, `sandbox.yml`) plus volatile working folder `.koi/run/` (`PLAN.md`, `CONTEXT.md`,
  `METHOD.md`, `BACKLOG.md`, `phases/`, driver `config.yml`). yokai reads and verifies it.
  yokai is a concrete implementation of the method's *autonomous driver*.
- **Driver → Build loop**: every phase runs Plan → Build → Seal. Neither replaces the driver's
  **contract**. Cheap path = `config.yml` `build:` knobs (`judge`, `max_iters`), not a second runtime.
- **Driver → Recovery**: on a classified contract miss, yokai may run repair or Diagnose (then Fix
  or a granted Build); yokai still re-checks the contract and owns Build re-entry.
- **Driver ↔ tori**: yokai reaches coding agents through the `tori` port, one **turn** at a time.
- **komori ↔ tori**: komori reaches agents through tori, one **turn** at a time; it is not the
  driver and not a method.
- **Site → Method + Driver**: the site markets **koi** (product) and publishes written guides under
  `/docs` (markdown remains the source of truth); glossaries index at `/docs/reference/glossaries`.
  It consumes the product/brand language and **dotto** for chrome. It does not own method or driver
  glossaries.

### Shared vocabulary across contexts

- **Phase** means the same thing in the Method and the Driver: one coherent, independently-verifiable
  unit of work.
- **The gate** is one bar in two vocabularies: the method's *verification bar* (durable
  `.koi/sensors/*.sh`) and the driver's aggregate *Gate* are the same commands-that-exit-0 check.
- **Spec** spans contexts: the method's *deliverable spec* (what `consolidate` produces) and the
  Build loop's *spec* (which, when junji is the caller, *is* the phase plan). Each glossary flags
  this overload.

## Decision records

ADRs follow the domain-modeling layout: **system-wide** decisions at the repo root, **context-specific**
decisions under the context they belong to:

- [`docs/adr/`](./docs/adr/) — **system-wide** ADRs: the shared skill + driver on-disk convention
  (project home vs working folder under `.koi/`).
- [`skills/junji/docs/adr/`](./skills/junji/docs/adr/) — **Method (junji)** ADRs (skill packaging /
  progressive disclosure).
- [`crates/yokai/docs/adr/`](./crates/yokai/docs/adr/) — **Driver** context ADRs: the Build loop and
  recovery, the `koi` setup / fail-fast `yokai` split, repo-owned sandbox images, and related
  driver behavior.
- [`crates/komori/docs/adr/`](./crates/komori/docs/adr/) — **komori** context ADRs: crate boundary
  and later supervisor decisions.
- [`site/src/dotto/docs/adr/`](./site/src/dotto/docs/adr/) — **dotto** (site design system): open-box
  slots, hours, extraction boundary.
