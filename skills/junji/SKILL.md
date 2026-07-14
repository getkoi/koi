---
name: junji
description: >-
  Junji execution framework for long, multi-session engineering projects (ports, migrations, large
  refactors, greenfield builds): drive a big effort across disposable context windows using an on-disk
  working folder (.mugen/run/) as durable memory, with durable project home at `.mugen/`. Six verbs. `begin` scaffolds the working folder
  (CONTEXT/HOW-WE-WORK/WORKLOG/phases) and surveys the repo for observable facts — no decisions. `plan` turns a source doc —
  RFC/ADR/PRD/idea — into PLAN.md after a reasoning + grilling pass, and promotes the verification bar and
  locked decisions into CONTEXT.md. `grill` runs an extra standalone grilling pass on demand to sharpen the
  plan. `refine` decomposes PLAN.md into the ordered phase list (and later re-sizes / splits / merges /
  reorders it) — markdown only, no code. `next` runs ONE full phase end to end (research → write phase plan →
  implement → verify → compact the worklog → commit) — the per-phase loop a human or an autonomous driver
  calls repeatedly. `consolidate` collapses the working folder into one repo-native spec named for what was
  delivered (phase scaffolding removed; git history is the archive). Use when the user wants to plan or run a
  phased/junji project, says "do the next task", or invokes /junji (optionally with a verb). The skill is
  project-agnostic: everything project-specific lives in the working folder it manages (`.mugen/run/`), never in
  this skill. Durable project home (gate, sandbox) lives at `.mugen/`.
license: MIT
user-invocable: true
metadata:
  author: matheusps
  version: "0.3.0"
---

# Junji execution

> 📖 New to junji, or explaining it to someone? See the illustrated **[GUIDE.md](GUIDE.md)**.

Run a long, decomposable project across many context windows without losing the plot. The method rests
on one idea:

> **The filesystem is the durable memory. The context window is a disposable cache.**

Every decision, plan, learned fact, and the current position live in versioned markdown under
`.mugen/run/`. A window can be thrown away and rebuilt at any time, because rehydrating it is just
reading that folder. This is what makes the work survive compaction — and what lets an autonomous driver
spawn a fresh process per phase (see "Autonomous driver" below).

## Project home and working folder

```
.mugen/                    # project home — survives consolidate
  gate.sh                  # durable; source of truth for the verification bar
  sandbox.yml              # durable: enabled, backend, image (required if enabled), name?, memory?, cpus?
  sandbox-setup.sh?        # optional repo hook (runs once per sandbox)
  run/                     # working folder — consolidate deletes ONLY this
    config.yml             # agent, model, effort, flow, permission, recovery — NO sandbox block
    tengu.yml?             # tengu-flow tuning (when flow: tengu)
    CONTEXT.md             STABLE — orientation, locked decisions, verification bar, file map, overrides
    PLAN.md                STRATEGY — problem, approach, reasoning, decisions+rationale, success criteria
    HOW-WE-WORK.md         STABLE — per-phase protocol a fresh window follows (copied verbatim by begin)
    WORKLOG.md             LIVING — Next-action pointer + phase list + status + "Carry-forward decisions"
    phases/                APPEND — one plan per phase (phase-00-*.md, …), gains Outcome on completion
    ledger.jsonl sessions.jsonl …   # driver audit (auto-created)
```

`.mugen/` is **git-committed** project home (not scratch) — one junji project per repo. Skill markdown and
driver run prefs live under `.mugen/run/`; gate and sandbox config survive at `.mugen/` root. The deliverable
doesn't live here; `consolidate` writes it to the repo's native spec home and removes **only**
`.mugen/run/`.

**Paths are always repo-root-relative.** Skill files live under `.mugen/run/`; the gate lives at
`.mugen/gate.sh`. Never create `phases/`, `PLAN.md`, `CONTEXT.md`, `WORKLOG.md`, or `HOW-WE-WORK.md` at
the repo root or at `.mugen/` root. Correct: `.mugen/run/phases/phase-00-….md`. Wrong: `phases/…` or
`.mugen/PLAN.md`.

The optional `yokai` CLI keeps **driver-owned** files under `.mugen/run/` — `config.yml`/`tengu.yml`
(written by `mugen init`; agent, model, effort, flow, permission, recovery), `ledger.jsonl` (the run audit
log), and, when the driver's recovery mode fires, an append-only `RECOVERY.md` (its notes) plus
`FEEDBACK.md` (the tengu-flow artifact triage reads). The skill never reads or writes those.
`.mugen/gate.sh` is the exception: it is **skill-authored** — `plan` scaffolds it once when absent (the
driver and `next` only *run* it). If gate already exists, `plan` mirrors its commands into
`.mugen/run/CONTEXT.md › Verification bar` — no silent overwrite. `consolidate` removes only
`.mugen/run/`; gate and sandbox config stay.

**PLAN.md vs CONTEXT.md.** PLAN is the *strategy* (the why and the argument, written for a human); CONTEXT is
the *execution contract* (the binding facts a fresh window obeys). A locked decision lives in both — the
rationale in PLAN, the terse fact in CONTEXT. **CONTEXT wins for execution, PLAN wins for rationale**; when a
decision changes, edit both together. A `next` window reads `.mugen/run/CONTEXT.md`, never needs PLAN.

Templates for all five live in this skill's `references/` folder. Status vocabulary in `.mugen/run/WORKLOG.md`:
`⬜ pending · 🟡 in progress · ✅ done (compacted)`. A phase that must not auto-run (destructive /
irreversible / needs a human decision) is flagged `🔒 gated`.

Two senses of "compact" — keep them separate:
- **Context compaction** (`/compact`): only needed to keep ONE long human session alive. A fresh window
  per phase makes it unnecessary.
- **Worklog compaction**: trimming the living `.mugen/run/WORKLOG.md` so finished phases collapse to one line.
  This is a content edit done by the `next` verb every phase, independent of context length. **Always do
  this.**

## Dispatch

Parse the first argument as the verb: `begin` | `plan` | `grill` | `refine` | `next` | `consolidate`.
- No verb and `.mugen/run/` is absent, or holds only an `init` stub (no `.mugen/run/WORKLOG.md` yet) → run **`begin`**.
- No verb but the user said "do the next task" (or similar) → run **`next`**.
- No verb otherwise → read `.mugen/run/WORKLOG.md › Next action` and run (or confirm) the verb it names. That
  pointer is the on-disk source of truth for "what's the next step"; it advances
  `begin → plan → refine → next … → consolidate` as the project moves.
- Ambiguous → ask which verb in one line, listing the six.

The working folder is always `.mugen/run/` at the repo root — one junji project per repo, so there is nothing to
disambiguate. `begin` may run after an external `mugen init` (the CLI writes the driver's `.mugen/run/config.yml`
and a CONTEXT stub that points back here) or cold; either way it is idempotent, and it never touches
`config.yml` or an existing `.mugen/gate.sh`.

---

## Verb: `begin` — scaffold the working folder + survey the repo (run once, no decisions)

Lay down the working folder so the planning verbs have somewhere to write, then **survey the repo** to
pre-fill the *observable* facts. **`begin` makes no load-bearing decisions** — it does not read the source
doc, choose the approach, set the verification bar, or lock any decision (all of that is `plan`). It gathers
facts; it does not decide. It is **idempotent**: safe whether `.mugen/run/` is missing, holds the stub a
`mugen init` left, or was already begun.

1. **Ensure `.mugen/run/`.** Create `.mugen/` and `.mugen/run/` if absent. A `mugen init` stub (a
   `.mugen/run/config.yml` plus a `.mugen/run/CONTEXT.md` whose body just points back here) is expected —
   `begin` replaces the stub with the real skeleton and leaves `.mugen/run/config.yml` alone (it's the
   driver's, not the skill's). Never touch an existing `.mugen/gate.sh`.
2. **Write the skeleton** from `references/` into `.mugen/run/` (never at the repo root or `.mugen/` root):
   - `HOW-WE-WORK.template.md` → `.mugen/run/HOW-WE-WORK.md` **verbatim** (stable protocol; never edit it).
   - `CONTEXT.template.md` → `.mugen/run/CONTEXT.md` as a **skeleton** — keep the section structure.
   - `WORKLOG.template.md` → `.mugen/run/WORKLOG.md` with an **empty** phase list and
     `Next action: /junji plan`.
   - Create the empty `.mugen/run/phases/` folder (not `./phases/` at the repo root).
   (`.mugen/run/PLAN.md` is written by `plan`, not here.)
3. **Survey the repo and fill only the *observable* `.mugen/run/CONTEXT.md` sections** — facts you can read
   off the codebase without choosing a strategy. Leave every `<…>` that encodes a *decision* for `plan`:
   - **What this is** — a one-line orientation (name, language, what the repo appears to do).
   - **Language** — pre-list the raw candidate terms you read off the code (core entities, types, recurring
     names), **marked as guesses**. Don't canonicalize — picking the term, writing `_Avoid_` aliases, and
     resolving conflicts is grilling's job (`plan`/`grill`).
   - **File map** — the source dirs/files that exist and the obvious boundaries; mark anything that's a guess.
   - **Toolchain** — the detected build / test / lint commands (raw material `plan` shapes into the bar — do
     *not* set the bar here).
   - **Deliverable spec model** — detect the host convention: scan `specs/`, `docs/adr/`, `rfcs/`, and note
     any authoring skill present (`specification`, `rfc-writer`, `prd-writer`). Record what you **found**;
     `plan` decides and pins it.
   Leave the **verification bar**, **locked decisions**, **scope**, and **standing overrides** empty — those
   are decisions.
4. **Stop.** Report what you scaffolded and surveyed; the next step is `/junji plan`. **Decide nothing** — no
   approach, no bar, no locked decisions.

---

## Verb: `plan` — turn the source into PLAN.md and define the bar (run once after `begin`)

The thinking verb. Takes a source doc or a rough idea and produces the strategy, after a reasoning + grilling
pass. **This is where the load-bearing decisions are made.** Writes `.mugen/run/PLAN.md` and fills
`.mugen/run/CONTEXT.md`.

1. **Gather the source.** Read the RFC/ADR/PRD/idea the user points at, and skim the target codebase enough
   to name what's being changed and what it depends on.
2. **Reason.** Work out the approach: the major moving parts, how the new thing plugs in, what stays out.
   Form a position *before* grilling it.
3. **Grill.** Stress-test scope, terminology, and approach against the actual domain — challenge each choice
   ("why this, not that?"), surface hidden assumptions, sharpen vague terms into the codebase's real
   vocabulary. Run junji's own grilling method inline — **`references/grilling.md`** (the `grill` verb runs
   the same method standalone). The output is the set of **locked decisions** plus a sharpened
   **`.mugen/run/CONTEXT.md › Language`** glossary.
4. **Define the verification bar (do this carefully — it is load-bearing).** Decide the objective,
   automatable gate that proves a phase is correct (see CONTEXT template › Verification bar). It must be
   commands that exit 0, never a judgment call. Strongly prefer a **differential or golden-output oracle**
   (run the new thing against the source of truth and diff). If one doesn't exist yet, note that `refine`
   must make *building it* the first phase. You'll record this bar in two synced places at step 7: as prose
   in `.mugen/run/CONTEXT.md › Verification bar`, and as the executable `.mugen/gate.sh` the driver and `next`
   run — **only if `.mugen/gate.sh` is absent**; if it already exists, mirror its commands into CONTEXT
   prose instead (no silent overwrite).
5. **Pin the deliverable spec model.** Decide what `consolidate` will produce. Detect the host repo's native
   convention — scan `specs/`, `docs/`, `rfcs/`, `adr/` for a house format, and check for an authoring skill
   (`specification`, `rfc-writer`, `prd-writer`). Propose the detected model to the user; if there's none,
   fall back to a narrative default. Record it in `.mugen/run/CONTEXT.md › Deliverable spec model` **as data** —
   the section outline inlined, plus the native location and filename convention — so a headless
   `consolidate` reproduces it deterministically.
6. **Write `.mugen/run/PLAN.md`** from `references/PLAN.template.md`: problem/request, chosen approach,
   reasoning & alternatives, key decisions **with rationale**, success criteria. This is the human
   north-star.
7. **Promote into `.mugen/run/CONTEXT.md`, and materialize the gate.** Fill the skeleton `begin` left: the
   one-line orientation, the **Language** glossary (canonicalize begin's raw candidate terms — pick each
   canonical term, add `_Avoid_` aliases, resolve conflicts), locked decisions (terse fact-form),
   verification bar, file map, deliverable spec model, standing overrides, code style. CONTEXT is now
   self-sufficient for execution — a `next` window never needs to open `.mugen/run/PLAN.md`. Then, **if
   `.mugen/gate.sh` is absent**, write the bar in runnable form from `references/gate.template.sh` — replace
   each `<placeholder>` with the real command (`exit 0 ⇒ pass`) and `chmod +x` it. **If gate already
   exists**, derive `.mugen/run/CONTEXT.md › Verification bar` from the script — do not overwrite gate.sh.
   **CONTEXT › Verification bar and `.mugen/gate.sh` must stay in lockstep** — they are the same bar in two
   forms, and the driver runs the script.
8. **Advance the pointer & stop.** Set `.mugen/run/WORKLOG.md › Next action` to `/junji refine`. Report the
   plan, the verification bar, and whether `.mugen/gate.sh` was written or mirrored. **Do not decompose into
   phases — that's `refine`.**

---

## Verb: `grill` — an extra grilling pass on demand

Re-open the plan and sharpen it. Same method `plan` uses in its step 3, runnable standalone whenever the plan
feels soft, scope is fuzzy, or terminology is drifting. The full method is **`references/grilling.md`** —
junji's own grill-with-docs (a relentless interview that builds the domain model as it goes).

**Requires `.mugen/run/PLAN.md` to exist** — run `plan` first; if it doesn't, say so and stop.

- **Interview one question at a time.** Walk the design tree, resolving dependencies between decisions one by
  one. For each question give your **recommended answer**; wait for the reply before the next.
- **Explore instead of asking.** If a question can be answered by reading the codebase, read it.
- **Build the glossary.** When a term is vague or overloaded, propose the precise canonical one, check it
  against the code, and write it into `.mugen/run/CONTEXT.md › Language` (`**Term**:` / definition /
  `_Avoid_:` aliases) right then. Terms are the glossary; choices are locked decisions — keep them apart.
- **Stress-test with scenarios.** Invent concrete edge cases that force precision about the boundaries
  between concepts.
- **Crystallize as you go.** When a decision settles, write its rationale into
  `.mugen/run/PLAN.md › Key decisions` and promote the binding fact into
  `.mugen/run/CONTEXT.md › Locked decisions` right then — don't batch. If it reframes a goal, also record the
  directive under `.mugen/run/CONTEXT.md › Standing overrides`. If it changes the verification bar, update
  `.mugen/gate.sh` in the same breath — the script and `.mugen/run/CONTEXT.md › Verification bar` move together.

`grill` doesn't move the `Next action` pointer — it sharpens whatever stage you're already in.

---

## Verb: `refine` — decompose the plan into phases, then reshape (markdown only)

Two modes, one verb. Re-plan without touching code.

**First run — decompose.** No phase list yet. Turn `.mugen/run/PLAN.md` into the real, ordered phase list in
`.mugen/run/WORKLOG.md`:
1. Read `.mugen/run/PLAN.md` and `.mugen/run/CONTEXT.md`.
2. Break the work into phases — one phase = one coherent, **independently-verifiable** unit. Order so each
   phase depends only on earlier ones; note `depends_on` where it isn't obvious.
3. If `.mugen/run/CONTEXT.md › Verification bar` names an oracle that doesn't exist yet, make **building it
   phase 0**. (`.mugen/gate.sh` may already invoke that oracle — it just fails closed, holding the gate red,
   until phase 0 builds it.)
4. Flag any irreversible/terminal phase `🔒 gated`.
5. Set `.mugen/run/WORKLOG.md › Next action` to `/junji next`.

**Later runs — reshape.** A phase list exists but is the wrong shape (phases too big, too small, mis-ordered,
or a goal reframe changed things):
- Split phases that bundle unrelated work; merge phases too small to verify alone; reorder so each phase only
  depends on earlier ones.
- If a **locked decision** changed, edit it in `.mugen/run/CONTEXT.md`, record the new directive under "Standing
  overrides", mirror the rationale into `.mugen/run/PLAN.md`, and renumber/re-scope affected phases. Because it
  lands on disk, every later window obeys it automatically.

Either mode: keep edits to `.mugen/run/WORKLOG.md` (and `.mugen/run/CONTEXT.md` / `.mugen/run/PLAN.md` only for changed
locked decisions). **Write no code, touch no `.mugen/run/phases/` plans.** Report the resulting phase list.

---

## Verb: `next` — run one phase end to end (the looped monolith)

The core per-phase protocol. **One phase per execution — never start the next one.** A human types "do the
next task"; an autonomous driver calls this in a loop.

1. **Load state.** Read `.mugen/run/CONTEXT.md`, `.mugen/run/WORKLOG.md` (status + Carry-forward), and
   `.mugen/run/HOW-WE-WORK.md`. Pick the first `⬜ pending` phase. **If it is `🔒 gated`, stop and ask the human
   — do not proceed** (unless this run pre-authorized gated phases — e.g. bare `yokai`, which states so in
   the prompt; `yokai --guarded` restores the halt).
2. **Research.** Read the exact source files the phase names. Study idiomatic patterns for the slice (use
   the repo's doc tooling / context7 for unfamiliar libraries). Bar: faithful to current behavior **and**
   idiomatic, clean, lint-passing.
3. **Write the phase plan.** Create `.mugen/run/phases/phase-NN-<slug>.md` from
   `references/phase-plan.template.md`. Fill "Goal & scope" with an explicit **Explicitly out** list — that
   list is what stops scope creep. Never write under repo-root `phases/`.
4. **Implement.** On the project's fixed branch (from `.mugen/run/CONTEXT.md › Standing overrides`), scoped
   strictly to this phase. Resist adjacent improvements — record them as follow-ups in the phase plan.
5. **Verify.** Run the full gate — `bash .mugen/gate.sh` (the runnable form of
   `.mugen/run/CONTEXT.md › Verification bar`; keep the two in sync). Every command exits 0, including the
   differential/correctness oracle. **Never weaken a gate to pass** — fix the root cause or halt.
6. **Compact the worklog.** Mark the phase `✅` with a 1–2 line summary. Move any decision or discovered
   fact later phases depend on into **"Carry-forward decisions"** (environment gotchas, chosen
   versions/APIs, architectural asymmetries). Trim the finished phase; keep the next one detailed. Add an
   **Outcome** section to the phase plan. Update `Next action` (`/junji next` while `⬜` phases remain, else
   `/junji consolidate`). _If a driver is running this unattended, make carry-forward and Outcome fatter and
   self-contained — they are the only memory the next window inherits._
7. **Commit.** Conventional commit, honoring `.mugen/run/CONTEXT.md › Standing overrides` (e.g. "commit
   locally, never push"). Open/update the phase PR if that's the project's flow. Before staging: put
   regenerable noise (deps, build outs, test/tool caches — e.g. `node_modules/`, `dist/`, `target/`,
   coverage) in `.gitignore` and do not commit it as part of the phase deliverable.

Report: the phase completed, the gate result, and the one-line summary now in `.mugen/run/WORKLOG.md`.

---

## Verb: `consolidate` — collapse the working folder into one repo-native spec (run once, at the end)

Replace the execution record with the *documentation* a later reader actually wants. `.mugen/run/phases/` is a
*build log*; the deliverable is the spec. This verb is **destructive to the working folder** — only
`.mugen/run/` is removed; durable project home (`gate.sh`, `sandbox.yml`, …) survives. Git history holds the
build log, and that is the archaeology now, not the working tree.

1. **Guard.** Refuse to run unless **every phase is `✅`** — never collapse a live project. (A `🔒 gated`
   terminal phase must already have run on human go-ahead, or been explicitly waived.)
2. **Read** every `.mugen/run/phases/phase-*.md` (especially **Outcome** sections),
   `.mugen/run/WORKLOG.md › Carry-forward decisions`, `.mugen/run/PLAN.md` (the original problem + rationale), and
   `.mugen/run/CONTEXT.md` — including **CONTEXT › Deliverable spec model**.
3. **Render in the repo's spec model.** Produce the document in the **section outline recorded in
   `.mugen/run/CONTEXT.md › Deliverable spec model`, verbatim** (that inlined outline is authoritative — follow
   it even if the referenced skill or exemplar isn't loaded). Map the material into those sections: **what
   the system is** + the **locked decisions** (now settled facts); a **concise phase-by-phase story** of what
   each phase delivered and its key findings (**dropping** risks-that-didn't-fire, scaffolding, and
   acceptance checklists); the **carry-forward decisions** folded into a design-notes/gotchas section. Reads
   like documentation, not a diff log. _(No model recorded — an older project? Fall back to a plain narrative
   in that same shape.)_
4. **Write to the model's home** — the location + filename from `.mugen/run/CONTEXT.md › Deliverable spec model`
   (the repo's native spec home if it has one, else `specs/`), **named for what was delivered, never
   `SPECIFICATION.md`** (fallback: `specs/<slug>.md`).
5. **Collapse the working folder.** `git add` the new spec, then `git rm -r .mugen/run/` (PLAN, CONTEXT,
   HOW-WE-WORK, WORKLOG, phases, and driver-owned `config.yml`/`tengu.yml`/`ledger.jsonl`/`sessions.jsonl` —
   all of it, including the `Next action` pointer) in a **single commit**. Durable project home
   (`.mugen/gate.sh`, `.mugen/sandbox.yml`, optional `.mugen/sandbox-setup.sh`) **stays**. The deliverable
   spec is the only new survivor from the run scaffolding.
6. **Report** the new file's path and confirm `.mugen/run/` was collapsed into it.

---

## Autonomous driver (looping `next` without a human)

`next` is built so a thin external supervisor can loop it unattended — but only *after* a human has run
`begin → plan → refine` (the driver never plans). The supervisor spawns a **fresh** Claude Code run per
phase (`claude -p "Read .mugen/run/HOW-WE-WORK.md and do the next task"`), then verifies the contract the phase
already enforces on disk — phase marked `✅`, a new commit exists, the gate re-runs green — halting on a
`🔒 gated` phase when launched with `--guarded` (bare `yokai` pre-authorizes gated phases), a broken
contract, or a stall. The supervisor
carries no work-intelligence; the verification oracle does the real QA, which is why defining a strong oracle
in `plan` matters most. Full loop, halt conditions, and safety envelope:
**`references/autonomous-driver.md`**.

**Implementation harnesses (oni / tengu).** The driver selects one method-agnostic harness per phase:
`oni` executes the full protocol in exactly one agent turn; `tengu` runs a 3-act self-correction flow.
For tengu, the driver asks the agent for the *planning* steps only (1–3 — write the phase plan, then stop), a
self-correction loop converges the *implementation* (steps 4–5) against the gate plus an advisory review
judge, then it asks the agent for the *completion* steps (6–7 — compact the worklog + commit). The on-disk
contract is unchanged for both harnesses. See `references/autonomous-driver.md`.

**Optional recovery (a last look before halt).** The driver can intercept a *remediable* halt with one
bounded, re-verified agent turn instead of stopping for a human: **repair** (on by default) restores a clean
tree when the gate is already green (commit a deliverable, or gitignore + untrack regenerable noise);
**triage** (opt-in) grants one more steered tengu run when the build didn't converge. Recovery extends
budget, never grants "done" — the gate and git stay the sole arbiter. It is configured in a `recovery:`
block and bounded by `max_grants` plus a `--max-cost`/`--max-tokens` ceiling. See
`references/autonomous-driver.md`.

## Rules

- Stages don't collapse: `begin` scaffolds + surveys (gathers facts, decides nothing), `plan`/`grill` think,
  `refine` shapes the phase list, `next` executes one phase. The `Next action` pointer in
  `.mugen/run/WORKLOG.md` tracks where you are.
- One phase per `next`. Junji, not batched. Never start the following phase.
- `.mugen/run/PLAN.md`, `.mugen/run/CONTEXT.md`, and `.mugen/run/HOW-WE-WORK.md` are stable (PLAN/CONTEXT move only when
  a decision changes, via `plan`/`grill`/`refine`); churn lives in `.mugen/run/WORKLOG.md` (compacted) and
  `.mugen/run/phases/`. Never create those files at the repo root or `.mugen/` root.
- The verification gate is sacred — never weakened to pass.
- Encode candor and guardrails as data (`🔒 gated` flags; honest reporting of what the gate actually says).
  An unattended loop amplifies whatever culture you encode.
- Honor standing overrides recorded in `.mugen/run/CONTEXT.md` verbatim (branch, push policy, scope boundaries).
