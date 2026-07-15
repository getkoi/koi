# Context Map

**mugen** is a multi-context repository. The product ships the **junji** method (exported skill) plus
runtime components that can drive it: **mugen** (setup CLI), **yokai** (the fail-fast driver), the
implementation harnesses **oni**, **tengu**, and **amabie**, a shared **tori** crate (the ACP
connector port), a supporting **shinju** worktree CLI, and a marketing **site**. Each context below
keeps its own ubiquitous language; this map ties them together.

> Start here for terminology, then open the glossary for the context you're working in.

## Contexts

- [Method (junji)](./skills/junji/CONTEXT.md) — the project-agnostic skill: the six verbs, the `.mugen/`
  project home and `.mugen/run/` working folder, and phases as the agent runs them. Everything
  project-specific lives under `.mugen/`, never in the skill.
- [Driver (yokai)](./crates/yokai/CONTEXT.md) — the Rust supervisor application that runs a junji
  project unattended: it reads the working folder, runs phases through a coding agent, and verifies each
  against an objective gate. Yokai embeds **no** turn-prompt strings.
- [Oni](./crates/oni/CONTEXT.md) — the one-turn implementation harness (opaque task → one Turn) plus
  junji-oriented Plan/Implement turn prompts for the driver's oni flow.
- [Tengu](./crates/tengu/CONTEXT.md) — the self-correction harness (loop, sensors, judge, verdict) plus
  Plan/Seal/build-spec/coder/judge turn prompts for the driver's tengu flow.
- [Amabie](./crates/amabie/CONTEXT.md) — the recovery harness (repair + triage turns, prompts, note
  helpers). Yokai classifies whether to call it.
- **tori** (shared kernel; glossary role: **Connector**) — [`crates/tori/`](./crates/tori/), the
  agent-facing ACP port shared by yokai, oni, tengu, and amabie. Its vocabulary (Connector, Turn,
  Session, ACP adapter, Agent, Model, Effort, Progress event) is defined in the **Driver** glossary and
  shared from there — it is not duplicated into a separate file.
- [Shinju](./crates/shinju/CONTEXT.md) — supporting worktree CLI (`shinju` / `sj`): fetch `main`,
  create a new branch worktree, print its path for a shell wrapper to `cd`. Not wired to the driver.
- **Site** (supporting, no glossary) — [`site/`](./site/), the Astro marketing page for **mugen** plus
  the `/docs` reading room that renders in-repo guides. Its language is product and brand, defined in
  [`PRODUCT.md`](./PRODUCT.md) and [`DESIGN.md`](./DESIGN.md), not a domain glossary.

## Turn prompts

Each harness owns its markdown turn prompts (not skills, not subagents). Yokai only orchestrates.

| Role | Path |
|------|------|
| Oni Plan / Implement | [`crates/oni/prompts/`](./crates/oni/prompts/) |
| Tengu Plan / Seal / build-spec / coder / judge | [`crates/tengu/prompts/`](./crates/tengu/prompts/) |
| Amabie repair / triage | [`crates/amabie/prompts/`](./crates/amabie/prompts/) |

Oni Plan and tengu Plan are **separate copies** (may diverge). Integration is in-process `harness::run`
over **tori** — there is no `yokai-sdk` crate.

## Relationships

- **Method → Driver**: the junji method defines the `.mugen/` contract — durable project home
  (`gate.sh`, `sandbox.yml`) plus volatile working folder `.mugen/run/` (`PLAN.md`, `CONTEXT.md`,
  `HOW-WE-WORK.md`, `WORKLOG.md`, `phases/`, driver `config.yml`); yokai reads and verifies it.
  yokai is a concrete implementation of the method's *autonomous driver*.
- **Driver → Oni / Tengu**: yokai selects one implementation harness per-phase through `flow:
  oni | tengu`. The **oni flow** is Plan → Implement (two `oni::run` Turns). The **tengu flow** is
  Plan → Build → Seal. Neither replaces the driver's **contract**.
- **Driver → Amabie**: on a classified contract miss, yokai may dispatch repair or triage to Amabie;
  yokai still re-checks the contract and owns tengu re-entry on a triage grant.
- **Driver / Oni / Tengu / Amabie ↔ tori**: all reach coding agents through the same `tori` port,
  one **turn** at a time.
- **Site → Method + Driver**: the site markets **mugen** (product) and publishes written guides under
  `/docs` (markdown remains the source of truth); it consumes the product/brand language only, not
  the domain glossaries.
- **Shinju**: supporting utility only — no relationship to the driver, harnesses, or method.

### Shared vocabulary across contexts

- **Phase** means the same thing in the Method and the Driver: one coherent, independently-verifiable
  unit of work.
- **The gate** is one bar in three vocabularies: the method's *verification bar* (durable
  `.mugen/gate.sh`), the driver's *Gate*, and tengu's canonical *computational sensor* are the same
  commands-that-exit-0 check.
- **Spec** spans contexts: the method's *deliverable spec* (what `consolidate` produces) and tengu's
  *spec* (which, when junji is the caller, *is* the phase plan). Each glossary flags this overload.

## Decision records

ADRs follow the domain-modeling layout — **system-wide** decisions at the repo root, **context-specific**
decisions under the context they belong to:

- [`docs/adr/`](./docs/adr/) — **system-wide** ADRs: the shared skill + driver on-disk convention
  (project home vs working folder under `.mugen/`).
- [`crates/yokai/docs/adr/`](./crates/yokai/docs/adr/) — **Driver** context ADRs, including the
  yokai/tengu/tori rebrand (ADR-0012), the project name **mugen** (ADR-0013), the oni/tengu
  implementation-harness split (ADR-0014), the `mugen` setup / fail-fast `yokai` split (ADR-0015),
  harness-owned turn prompts (ADR-0016), Amabie (ADR-0017), oni-flow Plan→Implement (ADR-0018),
  and repo-owned sandbox images (ADR-0027), and sandbox Dockerfile scaffold (ADR-0028).
