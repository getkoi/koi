---
name: junji
description: >-
  junji — long multi-session engineering projects (ports, migrations, large refactors, greenfield)
  driven from an on-disk working folder (.koi/run/) with durable project home at .koi/. Eight verbs:
  begin, research, design, plan, grill, refine, next, consolidate. Use when the user wants a phased/junji
  project, says "do the next task", or invokes /junji (optionally with a verb).
license: MIT
user-invocable: true
metadata:
  author: matheusps
  version: "0.6.0"
---

# Junji execution

Run a long, decomposable project across many context windows without losing the plot. The method rests
on one idea:

> **The filesystem is the durable memory. The context window is a disposable cache.**

Every decision, plan, learned fact, and the current position live in versioned markdown under
`.koi/run/`. A window can be thrown away and rebuilt by re-reading that folder. An autonomous driver
can spawn a fresh process per phase — see `references/autonomous-driver.md`.

## Project home and working folder

```
.koi/                    # project home — survives consolidate
  sensors/                 # durable; atomic *.sh scripts = verification bar
  sandbox.yml              # durable: enabled, backend, image (required if enabled), name?, memory?, cpus?
  sandbox-setup.sh?        # optional repo hook (runs once per sandbox)
  run/                     # working folder — consolidate deletes ONLY this
    config.yml             # agent, model, effort, permission, recovery — NO sandbox block
    tengu.yml?             # tengu tuning (max_iters, judge, …)
    CONTEXT.md             STABLE — orientation, locked decisions, verification bar, file map, overrides
    PLAN.md                STRATEGY — problem, approach, reasoning, decisions+rationale, success criteria
    DESIGN.md?             OPTIONAL — binding visual / experiential contract (design verb)
    HOW-WE-WORK.md         STABLE — per-phase protocol a fresh window follows (copied verbatim by begin)
    WORKLOG.md             LIVING — Next-action pointer + phase list + status + "Carry-forward decisions"
    phases/                APPEND — one plan per phase (phase-00-*.md, …), gains Outcome on completion
    researches/            OPTIONAL — cited primary-source notes from the research verb (NN-<slug>.md)
    designs/               OPTIONAL — design notes from the design verb (NN-<slug>.md)
    ledger.jsonl sessions.jsonl …   # driver audit (auto-created)
```

`.koi/` is **git-committed** project home — one junji project per repo. Skill markdown and driver run
prefs live under `.koi/run/`; sensors and sandbox config survive at `.koi/` root. `consolidate` writes the
deliverable to the repo's native spec home and removes **only** `.koi/run/`.

**Paths are always repo-root-relative.** Never create `phases/`, `PLAN.md`, `CONTEXT.md`, `WORKLOG.md`, or
`HOW-WE-WORK.md` at the repo root or at `.koi/` root. Correct: `.koi/run/phases/phase-00-….md`.

The optional `yokai` CLI keeps **driver-owned** files under `.koi/run/` — `config.yml`/`tengu.yml`,
`ledger.jsonl`, and when recovery fires `RECOVERY.md` / `FEEDBACK.md`. The skill never reads or writes
those. `.koi/sensors/*.sh` are **skill-authored** — `plan` scaffolds them once when the folder has
no `*.sh`; if scripts exist, `plan` mirrors them into `.koi/run/CONTEXT.md › Verification bar`
(no silent overwrite).

**PLAN.md vs CONTEXT.md.** PLAN is the *strategy* (why, for a human); CONTEXT is the *execution contract*
(binding facts a fresh window obeys). A locked decision lives in both — rationale in PLAN, terse fact in
CONTEXT. **CONTEXT wins for execution, PLAN wins for rationale.** A `next` window reads
`.koi/run/CONTEXT.md`, never needs PLAN. When present, `.koi/run/DESIGN.md` is the binding visual /
experiential contract for human-facing surfaces (CONTEXT › Design contract points at it).

Scaffolds live in this skill's `templates/` folder. Status vocabulary in `.koi/run/WORKLOG.md`:
`⬜ pending · 🟡 in progress · ✅ done (compacted)`. A phase that must not auto-run is flagged `🔒 gated`.

Two senses of "compact":
- **Context compaction** (`/compact`): keep ONE long human session alive. A fresh window per phase makes it unnecessary.
- **Worklog compaction**: trim `.koi/run/WORKLOG.md` so finished phases collapse to one line — done by `next` every phase. **Always do this.**

## Verbs

| Verb | Description | Reference |
|---|---|---|
| `begin` | Scaffold working folder + survey repo (facts only, no decisions) | [verbs/begin.md](verbs/begin.md) |
| `research` | Optional primary-source notes under `researches/` (does not advance Next action) | [verbs/research.md](verbs/research.md) |
| `design` | Optional visual / experiential contract → `DESIGN.md` (does not advance Next action) | [verbs/design.md](verbs/design.md) |
| `plan` | Reason + grill → PLAN.md, verification bar, CONTEXT | [verbs/plan.md](verbs/plan.md) |
| `grill` | Extra grilling pass on demand (does not advance Next action) | [verbs/grill.md](verbs/grill.md) |
| `refine` | Decompose / reshape the phase list (markdown only) | [verbs/refine.md](verbs/refine.md) |
| `next` | Run one phase end to end | [verbs/next.md](verbs/next.md) |
| `consolidate` | Collapse `.koi/run/` into one repo-native deliverable | [verbs/consolidate.md](verbs/consolidate.md) |

Driver loop / harnesses / recovery (not a verb): [references/autonomous-driver.md](references/autonomous-driver.md).

## Dispatch

Parse the first argument as the verb (table above).
- No verb and `.koi/run/` is absent, or holds only an `init` stub (no `.koi/run/WORKLOG.md` yet) → **`begin`**.
- No verb but the user said "do the next task" (or similar) → **`next`**.
- No verb otherwise → read `.koi/run/WORKLOG.md › Next action` and run (or confirm) the verb it names.
  That pointer advances `begin → plan → refine → next … → consolidate` (`research`, `design`, and `grill`
  never move it).
- Ambiguous → ask which verb in one line, listing the eight.

Then **read that verb's reference and follow it.**

The working folder is always `.koi/run/` at the repo root. `begin` may run after `koi init` or cold; it
is idempotent and never touches `config.yml` or existing `.koi/sensors/*.sh`.

## Rules

- Stages don't collapse: `begin` scaffolds + surveys (facts only), optional `research` gathers cited notes,
  optional `design` synthesizes the visual contract, `plan`/`grill` think, `refine` shapes the phase list,
  `next` executes one phase. The Next-action pointer tracks where you are.
- One phase per `next`. Never start the following phase.
- `.koi/run/PLAN.md`, `CONTEXT.md`, and `HOW-WE-WORK.md` are stable (PLAN/CONTEXT move only when a decision
  changes); churn lives in `WORKLOG.md` (compacted) and `phases/`. Never create those files at the repo root
  or `.koi/` root.
- The verification gate is sacred — never weakened to pass.
- Encode candor as data (`🔒 gated` flags; honest gate reporting). An unattended loop amplifies whatever you encode.
- Honor standing overrides in `.koi/run/CONTEXT.md` verbatim (branch, push policy, scope boundaries).
- When `.koi/run/DESIGN.md` exists, human-facing work must obey it (same weight as Locked decisions).
