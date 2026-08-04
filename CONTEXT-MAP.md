# Context Map

**koi** is a multi-context repository. The product ships the **junji** method (exported skill) plus
runtime components that can drive it: **koi** (setup CLI), **yokai** (the fail-fast driver), the
implementation harness **tengu**, the recovery harness **amabie**, a shared **tori** crate (the ACP
connector port), and a marketing **site**. Each context below
keeps its own ubiquitous language; this map ties them together.

> Start here for terminology, then open the glossary for the context you're working in.

## Contexts

- [Method (junji)](./skills/junji/CONTEXT.md) — the project-agnostic skill: the eight verbs, the `.koi/`
  project home and `.koi/run/` working folder, and phases as the agent runs them. Everything
  project-specific lives under `.koi/`, never in the skill.
- [Driver (yokai)](./crates/yokai/CONTEXT.md) — the Rust supervisor application that runs a junji
  project unattended: it reads the working folder, runs phases through a coding agent, and verifies each
  against an objective gate. Yokai embeds **no** turn-prompt strings.
- [Tengu](./crates/tengu/CONTEXT.md) — the self-correction harness (loop, sensors, judge, verdict) plus
  Plan/Seal/build-spec/coder/judge turn prompts for every phase.
- [Amabie](./crates/amabie/CONTEXT.md) — the recovery harness (repair + triage turns, prompts, note
  helpers). Yokai classifies whether to call it.
- **tori** (shared kernel; glossary role: **Connector**) — [`crates/tori/`](./crates/tori/), the
  agent-facing ACP port shared by yokai, tengu, and amabie. Its vocabulary (Connector, Turn,
  Session, ACP adapter, Agent, Model, Effort, Progress event) is defined in the **Driver** glossary and
  shared from there — it is not duplicated into a separate file.
- **Site** (supporting, no glossary) — [`site/`](./site/), the Astro marketing page for **koi** plus
  the `/docs` reading room (MDX under `site/src/content/docs/`; glossaries index at
  `/docs/reference/glossaries`). Its language is product and brand, defined in [`PRODUCT.md`](./PRODUCT.md)
  and [`DESIGN.md`](./DESIGN.md), not a domain glossary.

## Turn prompts

Each harness owns its markdown turn prompts (not skills, not subagents). Yokai only orchestrates.

| Role | Path |
|------|------|
| Tengu Plan / Seal / build-spec / coder / judge | [`crates/tengu/prompts/`](./crates/tengu/prompts/) |
| Amabie repair / triage | [`crates/amabie/prompts/`](./crates/amabie/prompts/) |

Integration is in-process `harness::run` over **tori** — there is no `yokai-sdk` crate.

## Relationships

- **Method → Driver**: the junji method defines the `.koi/` contract — durable project home
  (`sensors/`, `sandbox.yml`) plus volatile working folder `.koi/run/` (`PLAN.md`, `CONTEXT.md`,
  `HOW-WE-WORK.md`, `WORKLOG.md`, `phases/`, driver `config.yml`); yokai reads and verifies it.
  yokai is a concrete implementation of the method's *autonomous driver*.
- **Driver → Tengu**: every phase runs tengu as Plan → Build → Seal (ADR-0031). Neither replaces
  the driver's **contract**. Cheap path = `tengu.yml` knobs (`judge`, `max_iters`), not a second harness.
- **Driver → Amabie**: on a classified contract miss, yokai may dispatch repair or triage to Amabie;
  yokai still re-checks the contract and owns tengu re-entry on a triage grant.
- **Driver / Tengu / Amabie ↔ tori**: all reach coding agents through the same `tori` port,
  one **turn** at a time.
- **Site → Method + Driver**: the site markets **koi** (product) and publishes written guides under
  `/docs` (markdown remains the source of truth); glossaries index at `/docs/reference/glossaries`.
  It consumes the product/brand language only, not the domain glossaries.

### Shared vocabulary across contexts

- **Phase** means the same thing in the Method and the Driver: one coherent, independently-verifiable
  unit of work.
- **The gate** is one bar in three vocabularies: the method's *verification bar* (durable
  `.koi/sensors/*.sh`), the driver's aggregate *Gate*, and tengu's *computational sensors* are the same
  commands-that-exit-0 check.
- **Spec** spans contexts: the method's *deliverable spec* (what `consolidate` produces) and tengu's
  *spec* (which, when junji is the caller, *is* the phase plan). Each glossary flags this overload.

## Decision records

ADRs follow the domain-modeling layout — **system-wide** decisions at the repo root, **context-specific**
decisions under the context they belong to:

- [`docs/adr/`](./docs/adr/) — **system-wide** ADRs: the shared skill + driver on-disk convention
  (project home vs working folder under `.koi/`).
- [`skills/junji/docs/adr/`](./skills/junji/docs/adr/) — **Method (junji)** ADRs (skill packaging /
  progressive disclosure).
- [`crates/yokai/docs/adr/`](./crates/yokai/docs/adr/) — **Driver** context ADRs: tengu + amabie
  harnesses, the `koi` setup / fail-fast `yokai` split, repo-owned sandbox images, and related
  driver behavior.
