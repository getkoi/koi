# Context Map

junji is a multi-context repository. It ships in two halves — **the method** (the exported skill) and
**the driver** (the Rust workspace) — with **anubis** as a deliberately junji-agnostic sub-component, a
shared **ACP connector** port between the runtime components, and a marketing **site**. Each context
below keeps its own ubiquitous language; this map ties them together.

> Start here for terminology, then open the glossary for the context you're working in.

## Contexts

- [Method](./skills/junji/CONTEXT.md) — the project-agnostic skill: the six verbs, the `.junji/` working
  folder, and phases as the agent runs them. Everything project-specific lives in the working folder,
  never in the skill.
- [Driver](./crates/junji/CONTEXT.md) — the Rust supervisor application that runs a junji project unattended: it reads
  the working folder, runs phases through a coding agent, and verifies each against an objective gate.
- [Anubis](./crates/anubis/CONTEXT.md) — the junji-agnostic self-correction harness (loop, sensors, the
  judge, verdict) the driver can run as one per-phase flow.
- **ACP Connector** (shared kernel) — [`crates/acp-connector/`](./crates/acp-connector/), the
  agent-facing ACP port shared by the Driver and Anubis. Its vocabulary (Connector, Turn, Session, ACP
  adapter, Agent, Model, Effort, Progress event) is defined in the **Driver** glossary and shared from
  there — it is not duplicated into a separate file.
- **Site** (supporting, no glossary) — [`site/`](./site/), the Astro marketing page plus the `/docs`
  reading room that renders in-repo guides. Its language is product and brand, defined in
  [`PRODUCT.md`](./PRODUCT.md) and [`DESIGN.md`](./DESIGN.md), not a domain glossary.

## Relationships

- **Method → Driver**: the method defines the `.junji/` working-folder contract (`PLAN.md`, `CONTEXT.md`,
  `HOW-WE-WORK.md`, `WORKLOG.md`, `gate.sh`, `phases/`); the driver reads and verifies it. The driver is a
  concrete implementation of the method's *autonomous driver*.
- **Driver → Anubis**: the driver runs anubis as one per-phase **flow** (the anubis flow's Build act).
  Anubis is junji-agnostic; its **verdict** feeds — never replaces — the driver's **contract**.
- **Driver ↔ ACP Connector** and **Anubis ↔ ACP Connector**: both reach coding agents through the same
  `acp-connector` port (the shared kernel), one **turn** at a time.
- **Site → Method + Driver**: the site markets both halves and publishes their written guides under
  `/docs` (markdown remains the source of truth); it consumes the product/brand language only, not
  the domain glossaries.

### Shared vocabulary across contexts

- **Phase** means the same thing in the Method and the Driver: one coherent, independently-verifiable
  unit of work.
- **The gate** is one bar in three vocabularies: the method's *verification bar* (`gate.sh`), the
  driver's *Gate*, and anubis's canonical *computational sensor* are the same commands-that-exit-0 check.
- **Spec** spans contexts: the method's *deliverable spec* (what `consolidate` produces) and anubis's
  *spec* (which, when junji is the caller, *is* the phase plan). Each glossary flags this overload.

## Decision records

ADRs follow the domain-modeling layout — **system-wide** decisions at the repo root, **context-specific**
decisions under the context they belong to:

- [`docs/adr/`](./docs/adr/) — **system-wide** ADRs: the shared skill + driver on-disk convention (where
  the `.junji/` working folder lives).
- [`crates/junji/docs/adr/`](./crates/junji/docs/adr/) — **Driver** context ADRs (0001–0010), including the
  decision to add the Anubis self-correction flow (ADR-0006).
