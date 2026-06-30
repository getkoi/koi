# 0003 — junji gains a `research` capability and an install layer for host-native subagent wrappers

Status: accepted (design — not yet implemented)

> Framework-level ADR. Adds the first *web*-research capability to junji and the first artifact junji
> installs **outside** `.junji/`. Touches the install/lifetime split set by
> [driver ADR-0007](../../driver/docs/adr/0007-init-config-wizard-and-begin-reconnaissance.md).

## Decision

Give junji a way to do ideation-time **tool-selection research** — "does Apollo solve caching, and what are
the alternatives" — producing a cited, decision-oriented comparison doc. Concretely:

- **One researcher core, two entry points.** The behavior lives in portable markdown
  (`skills/junji/references/researcher.md`: the research brief + a fixed comparison-doc output template),
  exposed through (1) a new on-demand **`research` verb** — a peer of `grill` that **does not move the
  `Next action` pointer** and **requires `begin`** — and (2) an **offer** inside `plan`/`grill` when an
  external tool is mentioned. Triggering is **explicit (T1) + offer-on-detection (T2)**; **never auto-fire
  (T3)**.
- **junji requires the *artifact + trigger*, never a mechanism.** How the research runs is a *host
  capability*: prefer a host subagent (for context isolation), escalate to the `deep-research` skill for
  genuinely deep questions, fall back to inline web research. This keeps junji **agent-portable** (it runs
  under Claude Code, Cursor, Codex, …) — it never hard-codes a Claude-Code tool.
- **Output is short-lived project memory.** A `research` run writes to **`.junji/researches/`**. Its
  *conclusion* becomes a **locked decision** in CONTEXT/PLAN, with the doc as the decision's rationale.
  `consolidate` folds the findings into the deliverable's design-notes and **drops the raw docs** with the
  rest of `.junji/` (the same build-log treatment `phases/` gets).
- **Project-*less* research is the skill's job, not the verb's.** Comparing tools before committing to a
  junji project is the portable researcher *capability* running standalone — the verb stays project-scoped.
- **A dedicated CLI command delivers the optional subagent.** A subagent is **host-specific** (Claude Code:
  `.claude/agents/<name>.md`; no cross-harness format exists). It is **project-level host tooling**, installed
  by a new **`junji setup`** subcommand at **`<repo>/.claude/agents/researcher.md`** — committed with the repo
  (so teammates get it) yet *outside* `.junji/`, so `consolidate` never touches it. Delivery is **two-tier**:
  the portable researcher ships inside junji via `npx skills add` and runs **inline for everyone** (the
  floor); the **subagent upgrade** (context isolation) is opt-in via `junji setup`. Harness-keyed — Claude
  Code today, structured so other harnesses slot in if they gain a spawnable-subagent format.

## Context

junji had no web research: "research" meant *reading source files in the target repo*
([SKILL.md:233](../../skills/junji/SKILL.md)). The ask — ideation-time tool selection — looked like "add a
researcher subagent," but that naive framing hits three walls: subagents are **host-specific** (only Claude
Code has a file-defined, spawnable in-session subagent); the `skills` CLI **installs skills only**, so a
bundled subagent would never be discovered; and `.junji/` is **per-project memory that `consolidate`
deletes**, the wrong lifetime for tooling meant to outlive the project.

## Why

- **Portability beats a bespoke agent.** Requiring a subagent would pin junji to Claude Code. Requiring only
  the artifact + trigger keeps it portable; a subagent is a per-host *optimization*, not the contract.
- **Reuse over rebuild.** A `deep-research` skill and host Agent tools already exist — the researcher
  orchestrates them rather than reinventing a research engine.
- **Project tooling, not project memory.** The subagent is installed by its own `junji setup` command into
  `<repo>/.claude/agents/` — committed and shared, but *outside* `.junji/`, so `consolidate` leaves it. It is
  deliberately **not** in `junji init`, whose `.junji/` outputs `consolidate` removes
  ([driver ADR-0007](../../driver/docs/adr/0007-init-config-wizard-and-begin-reconnaissance.md)) — the wrong
  lifetime — and **not** in `install.sh`, which installs the binary, not per-project files.
- **Research is advisory; the gate stays the sole arbiter.** A research informs a *human-owned* decision and
  never certifies correctness. That keeps the disposable-context trust model intact — the same principle that
  makes the anubis judge advisory-only.

## Considered options

- **A driver-level "research turn/act"** — rejected: the driver is deliberately thin ("all engineering
  intelligence lives in the agent" — [driver/CONTEXT.md](../../driver/CONTEXT.md)); research is the agent's
  job, wrong layer.
- **A standalone `researcher` skill (its own `skills/` folder)** — deferred: the researcher lives *inside*
  junji (`references/researcher.md`) for self-containment. Extract it later if reuse outside junji emerges.
- **Auto-fire (T3) on every external-tool mention** — rejected: noisy, slow, expensive, and it fights the
  human-in-the-loop grain of `plan`/`grill`.
- **Put the install in `junji init`** — rejected: per-project *and* swept by `consolidate`
  ([driver ADR-0007:95](../../driver/docs/adr/0007-init-config-wizard-and-begin-reconnaissance.md)) — the
  wrong lifetime for tooling that must survive the project.
- **Bundle the subagent in the plugin for `npx skills add`** — rejected: the `skills` CLI installs skills
  only ([scripts/link-skills.sh](../../scripts/link-skills.sh)); Claude Code would never discover it.
- **Install it from `install.sh`, user-global at `~/.claude/agents/`** — rejected (revised from the first
  draft): `install.sh` installs the *binary*, not per-project files, and a user-global wrapper is decoupled
  from the repo it serves. A dedicated **`junji setup`** subcommand is project-scoped (parallels
  `init`/`run`/`doctor`), writes into the repo's `.claude/agents/` (shareable via commit), and keeps the
  binary installer doing one thing.
- **Let research docs survive `consolidate`** — rejected as the default: by consolidate time each conclusion
  is already a locked decision; the raw doc is build-log. (Surviving research = the project-less skill writing
  to a long-lived spot.)

## Consequences

- **Skill (`SKILL.md`):** add the `research` verb to dispatch + a verb section (peer of `grill`, no pointer
  move, requires `begin`); add the T2 offer hook to `plan`/`grill`; document `.junji/researches/`; have
  `consolidate` enumerate `.junji/researches/` among folded-then-dropped material.
- **New file:** `skills/junji/references/researcher.md` — the portable researcher brief + comparison-doc
  output template (the single source of truth the install emitter compiles from).
- **Driver:** a new `junji setup` subcommand (`crates/junji/src/setup.rs` + `main.rs`) writes
  `<repo>/.claude/agents/researcher.md` (Claude Code today; harness-keyed). Idempotent — it refreshes a
  junji-generated file but never clobbers a hand-written one; running the command *is* the opt-in (no prompt).
  `install.sh` is unchanged (binary install only).
- **Delivery:** skill-only users get the **inline floor** immediately; the **subagent upgrade** reaches driver
  users now and everyone once S2 (`junji setup`) ships.
- **Glossary:** `CONTEXT.md` gained **Subagent** (host-specific; contrast with the portable **Skill**).
- **Unchanged:** `plugin.json` / `README` index — no new top-level skill (researcher stays inside junji)
  unless the standalone-skill option is taken later.
