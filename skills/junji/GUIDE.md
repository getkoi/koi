# junji — an illustrated guide

> **junji turns a big, scary project into a list of small, independently-verifiable phases — and writes
> everything to disk, so each phase can run in a brand-new, forgetful session and still get it right.**

It's built for the long hauls: ports, migrations, big refactors, greenfield builds — anything too large to
finish in one sitting (or one context window). This guide walks the whole thing, verb by verb, with a
running example. For the precise spec, see [SKILL.md](SKILL.md).

---

## 1. The one idea everything rests on

```
  ┌─ window A ─┐    ┌─ window B ─┐    ┌─ window C ─┐
  │  phase 0   │    │  phase 1   │    │  phase 2   │     each window is
  │ then gone  │    │ then gone  │    │ then gone  │     DISPOSABLE
  └─────┬──────┘    └─────┬──────┘    └─────┬──────┘
        │                 │                 │
        │  read + write   │  read + write   │  read + write
        ▼                 ▼                 ▼
  ╔═════════════════════════════════════════════════════╗
  ║   .mugen/run/   —   the DURABLE working memory, on disk        ║   survives
  ║   PLAN · CONTEXT · HOW-WE-WORK · WORKLOG · phases/              ║   every window
  ║   (.mugen/gate.sh + sandbox.yml survive at project-home root)   ║
  ╚═══════════════════════════════════════════════════════╝
```

> **The filesystem is the durable memory. The context window is a disposable cache.**

A session can be thrown away and rebuilt at any moment, because rehydrating it is just *reading that
folder*. That's what lets the work survive `/compact` — and what lets a robot driver spawn a fresh process
for every phase without losing the plot.

---

## 2. The pipeline at a glance

```
  init ─► begin ─► plan ─► refine ─► next ↺ ─► consolidate
                    ▲
                    └─ grill   (extra sharpening, any time)
```

| Step | You run | What happens | Touches code? |
|------|---------|--------------|:---:|
| 0 | `mugen init` *(CLI)* | A config wizard — writes `.mugen/run/config.yml` (+ a stub) | no |
| 1 | `/junji begin` | Scaffold the working files **+ survey the repo** — no decisions | no |
| 2 | `/junji plan` | Reason + grill → write **PLAN.md**, define the test bar | no |
| ↻ | `/junji grill` | Sharpen the plan whenever it feels soft | no |
| 3 | `/junji refine` | Break PLAN.md into an ordered **phase list** | no |
| 4 | `/junji next` | Run **one** phase end-to-end — repeat until done | **yes** |
| 5 | `/junji consolidate` | Collapse `.mugen/run/` into one clean spec | no |

The golden rule: **only `next` writes code.** Everything before it is markdown — cheap to change, safe to
get wrong, easy to redo.

---

## 3. Project home and working folder

`.mugen/` is the **project home** at the repo root — git-committed, survives `consolidate`. Skill markdown
and driver run prefs live under `.mugen/run/`; the verification gate and sandbox config live at `.mugen/`
root (`gate.sh`, `sandbox.yml`, optional `sandbox-setup.sh`).

Five core memory files live in `.mugen/run/` (plus `.mugen/gate.sh` at project-home root — the verification
bar in runnable form, which `plan` scaffolds once when absent). Paths are always repo-root-relative — never
create `phases/` at the repo root:

| File | Role | Changes? |
|------|------|----------|
| **PLAN.md** | the *strategy* — problem, approach, reasoning, decisions **with rationale** | stable |
| **CONTEXT.md** | the *contract* — locked decisions, the **verification bar**, file map, overrides | stable |
| **HOW-WE-WORK.md** | the per-phase protocol a fresh window follows | never edited |
| **WORKLOG.md** | the *living position* — `Next action` pointer + phase list + status | every phase |
| **phases/** | one plan per phase, gaining an `Outcome` when it lands | append-only |

It starts nearly empty and fills as you move through the verbs:

```
   after begin      after plan       after refine      after next ×3       after consolidate
   ───────────      ──────────       ────────────      ─────────────       ─────────────────
   PLAN.md     —    PLAN.md     ✎    PLAN.md           PLAN.md             ╔══════════════╗
   CONTEXT.md  ░    CONTEXT.md  ✎    CONTEXT.md        CONTEXT.md          ║ docs/adr/    ║
   HOW-WE-WORK ✓    HOW-WE-WORK      HOW-WE-WORK       HOW-WE-WORK         ║  0007-...md  ║
   WORKLOG.md  ░    WORKLOG.md  ✎    WORKLOG.md  ✎     WORKLOG.md  ✎       ╚══════════════╝
   phases/    (∅)   phases/    (∅)   phases/    (∅)    phases/             .mugen/run/ gone;
                                       └ phase list!     ├ phase-00.md ✓   gate.sh stays;
                                                         ├ phase-01.md ✓   git history keeps
                                                         └ phase-02.md ✓   the build log
   (all under .mugen/run/)
```

```
   legend:   ░ skeleton (placeholders)    ✎ written / updated    ✓ done    (∅) empty
```

---

## 4. The two documents that matter most: PLAN vs CONTEXT

This split is the heart of junji. Get it and the rest is easy.

|                    | **PLAN.md** — the *why* | **CONTEXT.md** — the *contract* |
|--------------------|-------------------------|----------------------------------|
| Written for…       | a **human** who wants to understand | a fresh window that must **execute** |
| Holds…             | problem · approach · reasoning · decisions **with rationale** · success criteria | orientation · locked decisions (terse facts) · **verification bar** · file map · deliverable model · overrides |
| When a decision changes | the *argument* is updated here | the *binding fact* is updated here |
| Read by `next`?    | no — it never needs the story | **yes, always** — it's self-sufficient |

```
   PLAN.md  ──"we chose a streaming parser because the files are 2GB+"──►  CONTEXT.md
   (the reasoning)                                                         "Parser: streaming, not in-memory."
                                                                            (the rule later phases obey)
```

> **CONTEXT wins for execution, PLAN wins for rationale.** When a decision moves, edit both together.

---

## 5. The six verbs, one at a time

A running example threads through all of them:

> 🧪 **Example project:** *Port `pyconfig` — a Python TOML config loader — to Rust, byte-for-byte
> compatible.*

### `begin` — lay the foundation + survey the repo (no decisions)

Scaffold, then reconnaissance. Creates `.mugen/run/` if it isn't there, drops in the stable files, then **reads
the repo** to pre-fill the *observable* parts of CONTEXT — the one-line orientation, the file map, the
detected build/test commands, the spec convention it finds. It **gathers facts but decides nothing** — the
approach, the test bar, and the locked decisions are the next verb's job. Idempotent — safe cold or after the
CLI's `mugen init`, whose `.mugen/run/config.yml` it leaves alone. Never touches an existing `.mugen/gate.sh`.

```
   reads:   the repo (to survey observable facts)
   writes:  .mugen/run/HOW-WE-WORK.md · .mugen/run/CONTEXT.md · .mugen/run/WORKLOG.md · .mugen/run/phases/
   pointer: Next action ──► /junji plan
```

### `plan` — do the thinking, write the strategy

The brain of the operation. Reads your source doc (RFC/PRD/idea), reasons about the approach, then
**grills** it — challenging every assumption — until the decisions are solid. Then it writes `PLAN.md` and
promotes the load-bearing facts into `CONTEXT.md`, including the single most important thing in junji:

> 🎯 **The verification bar** — the objective, automatable gate that proves a phase is correct. Commands that
> exit `0`, never a judgment call. Prefer a *differential* oracle: run the old and new side by side and diff.

```
   🧪  plan reads the porting brief, then grills:
       "Do we preserve Python's float-coercion quirks?"  → yes, under a 'normalized' tier
       "In-memory or streaming?"                          → in-memory (configs are tiny)
       verification bar  →  run python pyconfig + rust pyconfig over 400 sample .toml files, diff the JSON
   reads:   the source doc + a skim of the codebase
   writes:  .mugen/run/PLAN.md (full) · .mugen/run/CONTEXT.md (filled) · .mugen/gate.sh (if absent — the bar, made runnable)
   pointer: Next action ──► /junji refine
```

### `grill` — sharpen on demand

The same relentless interview `plan` runs, available any time the plan feels soft or terms are fuzzy. It
asks **one question at a time**, recommends an answer for each, and explores the code instead of asking when
it can. New terms land in CONTEXT › Language (the glossary), and new decisions in PLAN (rationale) and
CONTEXT (binding fact), immediately. *(junji's own grill-with-docs method — `references/grilling.md`.)*

### `refine` — break the plan into phases

Turns the strategy into an ordered to-do list. One phase = **one coherent, independently-verifiable unit**,
ordered so each only depends on earlier ones. If the verification oracle doesn't exist yet, building it
becomes phase 0. Irreversible steps get flagged 🔒.

```
   🧪  refine decomposes the port into:
       ⬜ P0 — build the differential oracle (python vs rust over the corpus)
       ⬜ P1 — scalar types (string, int, float, bool)
       ⬜ P2 — tables & arrays
       ⬜ P3 — error messages & edge cases
       🔒 P4 — flip the default to Rust, delete the Python path   (gated!)
   reads:   PLAN.md + CONTEXT.md
   writes:  WORKLOG.md (the phase list)
   pointer: Next action ──► /junji next
```

> Later, if a phase is too big or the goal shifts, run `refine` again to split / merge / reorder. Still no
> code — just markdown.

### `next` — run one phase, start to finish

The workhorse, and the only verb that writes code. It runs the **same seven steps every time**, then stops.
A human types *"do the next task"*; a robot driver calls it in a loop.

```
   ┌─ one run of `next` ────────────────────────────────────────────────┐
   │ 1 load state   →  read CONTEXT + WORKLOG, pick first ⬜ phase        │
   │ 2 research     →  read the exact files the phase names              │
   │ 3 plan phase   →  write .mugen/run/phases/phase-NN.md (with an "Explicitly out")│
   │ 4 implement    →  scoped strictly to this phase                     │
   │ 5 verify       →  run the verification bar — every command exits 0  │
   │ 6 compact      →  mark ✅, update carry-forward + the Next pointer   │
   │ 7 commit       →  one conventional commit                           │
   └────────────────────────────────────────────────────────────────────┘
       phase status:   ⬜ pending    🟡 in progress    ✅ done    🔒 gated (needs a human)
```

> **One phase per run. Never start the next one.** And the verification bar is sacred — *never weaken a gate
> to make it pass.* Fix the root cause or halt.

The `Next action` pointer advances itself: `/junji next` while phases remain, then `/junji consolidate` once
the last one is ✅.

### `consolidate` — collapse to one clean spec

When every phase is ✅, the working folder has done its job. `consolidate` reads the whole build log and
rewrites it as the *documentation a future reader actually wants* — in the repo's own spec format — then
deletes **only** `.mugen/run/` in a single commit. Durable project home (`.mugen/gate.sh`, sandbox config)
stays.

```
   🧪  consolidate writes docs/adr/0007-rust-config-loader.md
       and  git rm -r .mugen/run/   ── the build log lives on in git history; gate.sh stays
```

> Destructive **to the working folder by design**. `.mugen/run/phases/` is a build log; the deliverable is the
> spec. Git history is the archive now.

---

## 6. Running it on autopilot

Because state lives on disk and every phase enforces its own contract, a thin external driver can loop
`next` with **no human in the seat** — it just spawns a fresh session per phase and checks that the contract
held:

```
        ┌───────────────────────────────────────────────┐
        │  spawn fresh:  claude -p "do the next task"     │
        │                      │                          │
        │                      ▼                          │
        │            run ONE phase (next)                 │
        │                      │                          │
        │                      ▼                          │
        │   contract held?  ✅ phase done                 │
        │                   ✅ new commit exists           │
        │                   ✅ verification bar green       │
        │              yes  │            │  no             │
        │      ┌────────────┘            └──────────┐      │
        │      ▼                                    ▼      │
        │  more ⬜ phases? ──yes──┐              HALT for   │
        │      │ no               └─(loop back)   a human   │
        └──────┼──────────────────────────────────────────┘
               ▼
         /junji consolidate
```

The driver carries **no smarts** — the verification oracle does the real quality assurance. It also **halts
at a 🔒 gated phase** and waits for a human. That's why defining a strong oracle in `plan` is the single
highest-leverage decision you make.

---

## 7. Cheat sheet

```
   "Where do I start?"          → mugen init,  then  /junji begin
   "What are we even doing?"    → /junji plan   (writes PLAN.md)
   "This plan feels shaky."     → /junji grill
   "Turn the plan into tasks."  → /junji refine
   "Do the next task."          → /junji next
   "We're done — clean it up."  → /junji consolidate
   "Which step am I on?"        → read  Next action:  at the top of WORKLOG.md
```

| Verb | In one line | Writes code? | Run it… |
|------|-------------|:---:|---------|
| `begin` | scaffold the folder + survey the repo | no | once, at the start |
| `plan` | think + grill → PLAN.md + the test bar | no | once, after begin |
| `grill` | sharpen the plan | no | any time |
| `refine` | plan → ordered phases | no | after plan; again to reshape |
| `next` | run one phase end-to-end | **yes** | repeatedly, until done |
| `consolidate` | collapse `.mugen/run/` to one spec | no | once, at the very end |

---

### A few rules worth remembering

- **Stages don't collapse.** `begin` gathers facts (decides nothing) · `plan`/`grill` think · `refine` shapes · `next`
  executes. The `Next action` pointer always tells you where you are.
- **Markdown is cheap; code is expensive.** Get the plan right *before* `next` ever runs.
- **The gate is sacred.** Never weaken a test to go green.
- **Honesty over flattering numbers.** Report what the gate actually says — an unattended loop amplifies
  whatever culture you encode.
