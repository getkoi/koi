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
  ║   .junji/   —   the DURABLE memory, on disk           ║   survives
  ║   PLAN · CONTEXT · HOW-WE-WORK · WORKLOG · phases/     ║   every window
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
                    ├─ grill      (extra sharpening, any time)
                    └─ research   (cite a tool choice, any time)
```

| Step | You run | What happens | Touches code? |
|------|---------|--------------|:---:|
| 0 | `junji init` *(CLI)* | A config wizard — writes `config.yml` (+ a stub) | no |
| 1 | `/junji begin` | Scaffold the working files **+ survey the repo** — no decisions | no |
| 2 | `/junji plan` | Reason + grill → write **PLAN.md**, define the test bar | no |
| ↻ | `/junji grill` | Sharpen the plan whenever it feels soft | no |
| ↻ | `/junji research` | Web-research an external tool → a cited comparison | no |
| 3 | `/junji refine` | Break PLAN.md into an ordered **phase list** | no |
| 4 | `/junji next` | Run **one** phase end-to-end — repeat until done | **yes** |
| 5 | `/junji consolidate` | Collapse the folder into one clean spec | no |

The golden rule: **only `next` writes code.** Everything before it is markdown — cheap to change, safe to
get wrong, easy to redo.

---

## 3. The working folder, and how it fills up

`.junji/` lives at the repo root, **committed to git** (it's memory, not scratch). Five core memory files
live in it (plus `gate.sh` — the verification bar in runnable form, which `plan` writes and the driver runs):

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
   phases/    (∅)   phases/    (∅)   phases/    (∅)    phases/             .junji/ is gone;
                                       └ phase list!     ├ phase-00.md ✓   git history keeps
                                                         ├ phase-01.md ✓   the build log
                                                         └ phase-02.md ✓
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

## 5. The seven verbs, one at a time

A running example threads through all of them:

> 🧪 **Example project:** *Port `pyconfig` — a Python TOML config loader — to Rust, byte-for-byte
> compatible.*

### `begin` — lay the foundation + survey the repo (no decisions)

Scaffold, then reconnaissance. Creates `.junji/` if it isn't there, drops in the stable files, then **reads
the repo** to pre-fill the *observable* parts of CONTEXT — the one-line orientation, the file map, the
detected build/test commands, the spec convention it finds. It **gathers facts but decides nothing** — the
approach, the test bar, and the locked decisions are the next verb's job. Idempotent — safe cold or after the
CLI's `junji init`, whose `config.yml` it leaves alone.

```
   reads:   the repo (to survey observable facts)
   writes:  HOW-WE-WORK.md (verbatim) · CONTEXT.md (skeleton + observable facts) · WORKLOG.md · phases/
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
   writes:  PLAN.md (full) · CONTEXT.md (filled) · gate.sh (the bar, made runnable)
   pointer: Next action ──► /junji refine
```

### `grill` — sharpen on demand

The same relentless interview `plan` runs, available any time the plan feels soft or terms are fuzzy. It
asks **one question at a time**, recommends an answer for each, and explores the code instead of asking when
it can. New terms land in CONTEXT › Language (the glossary), and new decisions in PLAN (rationale) and
CONTEXT (binding fact), immediately. *(junji's own grill-with-docs method — `references/grilling.md`.)*

### `research` — cite a tool choice on demand

A peer of `grill`, for when an external tool or library enters the picture: *"does Apollo actually solve our
caching problem, and what are the alternatives?"* It runs the web research and writes a **cited,
decision-oriented comparison** to `.junji/researches/`, so the choice rests on evidence, not vibes. Run it
explicitly — `/junji research apollo caching` — or let `plan`/`grill` **offer** it when a tool comes up (never
auto-fired). The recommendation becomes a locked decision in PLAN/CONTEXT, with the doc as its citation, and —
like `grill` — it **doesn't move the `Next action` pointer**. *(Needs `begin` first; the portable researcher
core is `references/researcher.md`, and under Claude Code it can run in an isolated subagent.)*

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
   │ 3 plan phase   →  write phases/phase-NN.md (with an "Explicitly out")│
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
deletes `.junji/` in a single commit.

```
   🧪  consolidate writes docs/adr/0007-rust-config-loader.md
       and  git rm -r .junji/   ── the build log lives on in git history, not the working tree
```

> Destructive **by design**. `phases/` is a build log; the deliverable is the spec. Git history is the
> archive now.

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
   "Where do I start?"          → junji init,  then  /junji begin
   "What are we even doing?"    → /junji plan   (writes PLAN.md)
   "This plan feels shaky."     → /junji grill
   "Is tool X the right call?"  → /junji research X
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
| `research` | web-research a tool → cited comparison | no | any time |
| `refine` | plan → ordered phases | no | after plan; again to reshape |
| `next` | run one phase end-to-end | **yes** | repeatedly, until done |
| `consolidate` | collapse to one spec | no | once, at the very end |

---

### A few rules worth remembering

- **Stages don't collapse.** `begin` gathers facts (decides nothing) · `plan` thinks · `grill`/`research` sharpen on demand · `refine` shapes · `next`
  executes. The `Next action` pointer always tells you where you are.
- **Markdown is cheap; code is expensive.** Get the plan right *before* `next` ever runs.
- **The gate is sacred.** Never weaken a test to go green.
- **Honesty over flattering numbers.** Report what the gate actually says — an unattended loop amplifies
  whatever culture you encode.
