# Context Map

**koi** is a multi-context repository. The product ships the **junji** method (the skill in
[`skills/junji/`](./skills/junji/)) plus runtime components: the **koi** CLI (installs the skills and yokai at one version, updates,
diagnoses, and is the board tool), **yokai** (project setup, diagnostics and the fail-fast driver), a
shared **tori** crate (the ACP connector port), and a
marketing **site**. Each context below keeps its own ubiquitous language; this map ties them together.

> Start here for terminology, then open the glossary for the context you're working in.

## Contexts

- [Method (junji)](./skills/junji/CONTEXT.md): the project-agnostic skill: the twelve verbs, the `.koi/`
  project home and `.koi/run/` working folder, and phases as the agent runs them. Everything
  project-specific lives under `.koi/`, never in the skill.
- [Driver (yokai)](./crates/yokai/CONTEXT.md): the Rust supervisor that runs a junji project
  unattended: it reads the working folder, runs phases through a coding agent (Plan → Build → Seal,
  then optional recovery), and verifies each against an objective gate. Turn prompts live in
  [`crates/yokai/prompts/`](./crates/yokai/prompts/).
- **tori** (shared kernel; glossary role: **Connector**): [`crates/tori/`](./crates/tori/), the
  agent-facing ACP port yokai uses. Its vocabulary (Connector, Turn, Session, ACP adapter, Agent,
  Model, Effort, Progress event) is defined in the **Driver** glossary and shared from there. It is
  not duplicated into a separate file.
- **koi CLI** (supporting): [`crates/koi/`](./crates/koi/) with the shared
  [`crates/koi-board/`](./crates/koi-board/) (the JSON board both binaries edit) and
  [`crates/koi-shared/`](./crates/koi-shared/) (agent skill folders, release notice). It uses the Method's
  board vocabulary (card, `nextAction`, status) and the Driver's agent names; it has no glossary of its own.
  See [framework ADR-0015](docs/adr/0015-koi-cli.md).
- **Site** (supporting): [`site/`](./site/), the bilingual TanStack Start site for **koi** plus
  the `/docs` handbook (English MDX under `site/src/content/docs/`, Portuguese under
  `site/src/content/pt/docs/`; glossaries at `/docs/koi/glossary` and `/docs/yokai/glossary`). Product and brand language live in [`PRODUCT.md`](./PRODUCT.md).
  The design system (monochrome handbook theme, diagram rules) is the site's own
  [`site/DESIGN.md`](./site/DESIGN.md), summarized in
  [`DESIGN.md`](./DESIGN.md).

## Turn prompts

Yokai owns markdown turn prompts (not skills, not subagents) under [`crates/yokai/prompts/`](./crates/yokai/prompts/):
plan, seal, build-spec, coder, judge, repair, diagnose, fix.

Integration is in-process over **tori**. There is no `yokai-sdk` crate.

## Relationships

- **Method → Driver**: the junji method defines the `.koi/` contract: durable project home
  (`sensors/`, `yokai.yml`) plus volatile working folder `.koi/run/` (`PLAN.md`, `CONTEXT.md`,
  `METHOD.md`, `BACKLOG.md`, `phases/`, optional driver assessments in `yokai.yml`). yokai reads and verifies it.
  yokai is a concrete implementation of the method's *autonomous driver*.
- **Driver → Build loop**: every phase runs Plan → Build → Seal. Neither replaces the driver's
  **contract**. Cheap path = Yokai `build:` knobs (`judge`, `max_iters`), not a second runtime.
- **Driver → Recovery**: on a classified contract miss, yokai may run repair or Diagnose (then Fix
  or a granted Build); yokai still re-checks the contract and owns Build re-entry.
- **Driver ↔ tori**: yokai reaches coding agents through the `tori` port, one **turn** at a time.
- **Site → Method + Driver**: the site markets **koi** (product) and publishes written guides under
  `/docs` (markdown remains the source of truth); glossaries at `/docs/koi/glossary` and `/docs/yokai/glossary`.
  It consumes the product/brand language and its own design system for chrome. It does not own method or driver
  glossaries.

### Shared vocabulary across contexts

- **Phase** means the same thing in the Method and the Driver: one coherent, independently-verifiable
  unit of work.
- **The gate** is one bar in two vocabularies: the method's *verification bar* is runnable commands in CONTEXT;
  the driver's aggregate *Gate* is their reviewed executable form. Sensors are optional for Junji.
- **Spec** spans contexts: the method's *deliverable spec* (what `consolidate` produces) and the
  Build loop's *spec* (which, when junji is the caller, *is* the phase plan). Each glossary flags
  this overload.

## Decision records

ADRs follow the domain-modeling layout: **system-wide** decisions at the repo root, **context-specific**
decisions under the context they belong to:

- [`docs/adr/`](./docs/adr/): **system-wide** ADRs: the shared skill + driver on-disk convention
  (project home vs working folder under `.koi/`).
- [`docs/adr/junji/`](./docs/adr/junji/): **Method (junji)** ADRs (skill packaging /
  progressive disclosure), kept outside the installed skill.
- [`crates/yokai/docs/adr/`](./crates/yokai/docs/adr/): **Driver** context ADRs: the Build loop and
  recovery, Yokai-owned onboarding and reviewed gate, repo-owned sandbox images, and related
  driver behavior.
- [`site/`](./site/): **Site** design decisions live with the site.

The ownership boundary is [framework ADR-0007](docs/adr/0007-independent-junji-and-yokai-setup.md).
[ADR-0011](docs/adr/0011-junji-repository.md) records the earlier separate Junji repository; [ADR-0014](docs/adr/0014-one-repository.md) superseded it: koi is one repository with one version.
Koi is the umbrella and, since [ADR-0015](docs/adr/0015-koi-cli.md), also the `koi` installer and board
CLI. Junji prepares the method documents independently and moves board cards with `koi board`. Yokai
consumes them without an installed skill and owns its durable settings, optional effort overrides,
reviewed sensors and diagnostics. Consolidation removes effort state but preserves project settings.
