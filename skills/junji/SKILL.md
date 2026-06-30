---
name: junji
description: >-
  Junji execution framework for long, multi-session engineering projects (ports, migrations, large
  refactors, greenfield builds): drive a big effort across disposable context windows using an on-disk
  working folder (.junji/) as durable memory. Seven verbs. `begin` scaffolds the working folder
  (CONTEXT/HOW-WE-WORK/WORKLOG/phases) and surveys the repo for observable facts — no decisions. `plan` turns a source doc —
  RFC/ADR/PRD/idea — into PLAN.md after a reasoning + grilling pass, and promotes the verification bar and
  locked decisions into CONTEXT.md. `grill` runs an extra standalone grilling pass on demand to sharpen the
  plan. `research` does ideation-time web research on an external tool and writes a cited comparison doc to
  `.junji/researches/` — an on-demand pass like `grill`, no pipeline advance. `refine` decomposes PLAN.md into the ordered phase list (and later re-sizes / splits / merges /
  reorders it) — markdown only, no code. `next` runs ONE full phase end to end (research → write phase plan →
  implement → verify → compact the worklog → commit) — the per-phase loop a human or an autonomous driver
  calls repeatedly. `consolidate` collapses the working folder into one repo-native spec named for what was
  delivered (phase scaffolding removed; git history is the archive). Use when the user wants to plan or run a
  phased/junji project, says "do the next task", or invokes /junji (optionally with a verb). The skill is
  project-agnostic: everything project-specific lives in the working folder it manages (.junji/), never in
  this skill.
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
`.junji/`. A window can be thrown away and rebuilt at any time, because rehydrating it is just
reading that folder. This is what makes the work survive compaction — and what lets an autonomous driver
spawn a fresh process per phase (see "Autonomous driver" below).

## The working folder this skill manages

```
.junji/
  PLAN.md          STRATEGY — problem, approach, reasoning, decisions+rationale, success criteria (north-star)
  CONTEXT.md       STABLE — orientation, locked decisions (fact-form), verification bar, file map, overrides
  gate.sh          EXECUTABLE — the verification bar in runnable form (plan writes it; the driver/next run it)
  HOW-WE-WORK.md   STABLE — the per-phase protocol a fresh window follows (copied verbatim by begin)
  WORKLOG.md       LIVING — Next-action pointer + phase list + status + "Carry-forward decisions"; compacted
  phases/          APPEND — one plan per phase (phase-00-*.md, …), gains an Outcome section on completion
  researches/      APPEND — one cited tool-comparison per `research` run; findings fold into the spec, raw docs dropped by consolidate
```

`.junji/` is **git-committed** durable memory (not scratch) — one junji project per repo, at the fixed path
`.junji/`. The deliverable doesn't live here; `consolidate` writes it to the repo's native spec home and
removes `.junji/`.

The optional `junji` CLI also keeps **driver-owned** files here — `config.yml`/`anubis.yml` (written by
`junji init`; agent, model, effort, flow, permission), `ledger.jsonl` (the run audit log), and, when the
driver's recovery mode fires, an append-only `RECOVERY.md` (its notes) plus `FEEDBACK.md` (the anubis-flow
artifact triage reads). The skill never reads or writes those. `gate.sh` is the exception: it is **skill-authored** — `plan` writes it from
CONTEXT.md › Verification bar (the driver and `next` only *run* it). `consolidate` removes all of these with
everything else.

**PLAN.md vs CONTEXT.md.** PLAN is the *strategy* (the why and the argument, written for a human); CONTEXT is
the *execution contract* (the binding facts a fresh window obeys). A locked decision lives in both — the
rationale in PLAN, the terse fact in CONTEXT. **CONTEXT wins for execution, PLAN wins for rationale**; when a
decision changes, edit both together. A `next` window reads CONTEXT, never needs PLAN.

Templates for all five live in this skill's `references/` folder. Status vocabulary in WORKLOG.md:
`⬜ pending · 🟡 in progress · ✅ done (compacted)`. A phase that must not auto-run (destructive /
irreversible / needs a human decision) is flagged `🔒 gated`.

Two senses of "compact" — keep them separate:
- **Context compaction** (`/compact`): only needed to keep ONE long human session alive. A fresh window
  per phase makes it unnecessary.
- **Worklog compaction**: trimming the living WORKLOG.md so finished phases collapse to one line. This is
  a content edit done by the `next` verb every phase, independent of context length. **Always do this.**

## Dispatch

Parse the first argument as the verb: `begin` | `plan` | `grill` | `research` | `refine` | `next` | `consolidate`.
- No verb and `.junji/` is absent, or holds only an `init` stub (no `WORKLOG.md` yet) → run **`begin`**.
- No verb but the user said "do the next task" (or similar) → run **`next`**.
- No verb otherwise → read `WORKLOG.md › Next action` and run (or confirm) the verb it names. That pointer is
  the on-disk source of truth for "what's the next step"; it advances `begin → plan → refine → next … →
  consolidate` as the project moves.
- Verb `research <question>` (or "research X") → run **`research`** — an on-demand pass; needs `begin` first;
  it doesn't move the `Next action` pointer.
- Ambiguous → ask which verb in one line, listing the seven.

The working folder is always `.junji/` at the repo root — one junji project per repo, so there is nothing to
disambiguate. `begin` may run after an external `junji init` (the CLI writes the driver's `config.yml` and a
CONTEXT stub that points back here) or cold; either way it is idempotent, and it never touches `config.yml`.

---

## Verb: `begin` — scaffold the working folder + survey the repo (run once, no decisions)

Lay down the working folder so the planning verbs have somewhere to write, then **survey the repo** to
pre-fill the *observable* facts. **`begin` makes no load-bearing decisions** — it does not read the source
doc, choose the approach, set the verification bar, or lock any decision (all of that is `plan`). It gathers
facts; it does not decide. It is **idempotent**: safe whether `.junji/` is missing, holds the stub a
`junji init` left, or was already begun.

1. **Ensure `.junji/`.** Create it if absent. A `junji init` stub (a `config.yml` plus a `CONTEXT.md` whose
   body just points back here) is expected — `begin` replaces the stub with the real skeleton and leaves
   `config.yml` alone (it's the driver's, not the skill's).
2. **Write the skeleton** from `references/`, into `.junji/`:
   - `HOW-WE-WORK.template.md` → `HOW-WE-WORK.md` **verbatim** (stable protocol; never edit it).
   - `CONTEXT.template.md` → `CONTEXT.md` as a **skeleton** — keep the section structure.
   - `WORKLOG.template.md` → `WORKLOG.md` with an **empty** phase list and `Next action: /junji plan`.
   - Create the empty `phases/` folder.
   (`PLAN.md` is written by `plan`, not here.)
3. **Survey the repo and fill only the *observable* `CONTEXT.md` sections** — facts you can read off the
   codebase without choosing a strategy. Leave every `<…>` that encodes a *decision* for `plan`:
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
pass. **This is where the load-bearing decisions are made.** Writes `PLAN.md` and fills `CONTEXT.md`.

1. **Gather the source.** Read the RFC/ADR/PRD/idea the user points at, and skim the target codebase enough
   to name what's being changed and what it depends on.
2. **Reason.** Work out the approach: the major moving parts, how the new thing plugs in, what stays out.
   Form a position *before* grilling it.
3. **Grill.** Stress-test scope, terminology, and approach against the actual domain — challenge each choice
   ("why this, not that?"), surface hidden assumptions, sharpen vague terms into the codebase's real
   vocabulary. Run junji's own grilling method inline — **`references/grilling.md`** (the `grill` verb runs
   the same method standalone). When an external tool/library comes up and the choice isn't settled, **offer**
   to `research` it (never auto-run) — its conclusion becomes a locked decision. The output is the set of
   **locked decisions** plus a sharpened **`CONTEXT.md › Language`** glossary.
4. **Define the verification bar (do this carefully — it is load-bearing).** Decide the objective,
   automatable gate that proves a phase is correct (see CONTEXT template › Verification bar). It must be
   commands that exit 0, never a judgment call. Strongly prefer a **differential or golden-output oracle**
   (run the new thing against the source of truth and diff). If one doesn't exist yet, note that `refine`
   must make *building it* the first phase. You'll record this bar in two synced places at step 7: as prose
   in `CONTEXT.md › Verification bar`, and as the executable `.junji/gate.sh` the driver and `next` run.
5. **Pin the deliverable spec model.** Decide what `consolidate` will produce. Detect the host repo's native
   convention — scan `specs/`, `docs/`, `rfcs/`, `adr/` for a house format, and check for an authoring skill
   (`specification`, `rfc-writer`, `prd-writer`). Propose the detected model to the user; if there's none,
   fall back to a narrative default. Record it in CONTEXT › Deliverable spec model **as data** — the section
   outline inlined, plus the native location and filename convention — so a headless `consolidate`
   reproduces it deterministically.
6. **Write `PLAN.md`** from `references/PLAN.template.md`: problem/request, chosen approach, reasoning &
   alternatives, key decisions **with rationale**, success criteria. This is the human north-star.
7. **Promote into `CONTEXT.md`, and materialize the gate.** Fill the skeleton `begin` left: the one-line
   orientation, the **Language** glossary (canonicalize begin's raw candidate terms — pick each canonical
   term, add `_Avoid_` aliases, resolve conflicts), locked decisions (terse fact-form), verification bar,
   file map, deliverable spec model, standing overrides, code style. CONTEXT is now self-sufficient for
   execution — a `next` window never needs
   to open `PLAN.md`. Then write the bar in runnable form to `.junji/gate.sh` from
   `references/gate.template.sh` — replace each `<placeholder>` with the real command (`exit 0 ⇒ pass`) and
   `chmod +x` it. **`CONTEXT.md › Verification bar` and `gate.sh` must stay in lockstep** — they are the same
   bar in two forms, and the driver runs the script.
8. **Advance the pointer & stop.** Set `WORKLOG.md › Next action` to `/junji refine`. Report the plan, the
   verification bar, and that `.junji/gate.sh` is written and executable. **Do not decompose into phases —
   that's `refine`.**

---

## Verb: `grill` — an extra grilling pass on demand

Re-open the plan and sharpen it. Same method `plan` uses in its step 3, runnable standalone whenever the plan
feels soft, scope is fuzzy, or terminology is drifting. The full method is **`references/grilling.md`** —
junji's own grill-with-docs (a relentless interview that builds the domain model as it goes).

**Requires `PLAN.md` to exist** — run `plan` first; if it doesn't, say so and stop.

- **Interview one question at a time.** Walk the design tree, resolving dependencies between decisions one by
  one. For each question give your **recommended answer**; wait for the reply before the next.
- **Explore instead of asking.** If a question can be answered by reading the codebase, read it.
- **Build the glossary.** When a term is vague or overloaded, propose the precise canonical one, check it
  against the code, and write it into `CONTEXT.md › Language` (`**Term**:` / definition / `_Avoid_:` aliases)
  right then. Terms are the glossary; choices are locked decisions — keep them apart.
- **Stress-test with scenarios.** Invent concrete edge cases that force precision about the boundaries
  between concepts.
- **Offer research, don't assume.** When an external tool/library is mentioned and the decision is open,
  offer to run `research` on it (the `research` verb) — never auto-fire. Fold the conclusion in as a locked
  decision.
- **Crystallize as you go.** When a decision settles, write its rationale into `PLAN.md › Key decisions` and
  promote the binding fact into `CONTEXT.md › Locked decisions` right then — don't batch. If it reframes a
  goal, also record the directive under CONTEXT › Standing overrides. If it changes the verification bar,
  update `.junji/gate.sh` in the same breath — the script and `CONTEXT.md › Verification bar` move together.

`grill` doesn't move the `Next action` pointer — it sharpens whatever stage you're already in.

---

## Verb: `research` — web-research an external tool on demand (doesn't move the pointer)

Ideation-time tool selection: given an external tool/library/service, produce a **cited, decision-oriented
comparison doc** answering "does this solve our problem, and what are the alternatives?" A peer of `grill` —
runnable whenever you're weighing an external dependency, typically **before or during `plan`**.

**Requires `begin`** (it writes into `.junji/`). If `.junji/` is absent, say so and stop — for tool research
with no junji project, run the researcher capability standalone instead (it ships inside this skill,
`references/researcher.md`).

1. **Frame the question.** Sharpen the prompt (e.g. "research apollo solves caching") into a precise research
   question plus the decision it informs. If it's vague, ask one clarifying line.
2. **Delegate to a research capability — follow `references/researcher.md`.** *Prefer* a host subagent (keeps
   the research out of the planning window); *escalate* to the `deep-research` skill for genuinely deep,
   multi-source questions; *fall back* to inline web search. junji requires only the artifact + this trigger,
   never a specific tool — so the verb works on any host.
3. **Write the doc** to `.junji/researches/<slug>.md` from the template in `references/researcher.md`:
   question, candidates, criteria, evidence **with citations**, recommendation, caveats.
4. **Surface the conclusion as a candidate decision.** Report the recommendation in a line or two. When it
   settles a choice, promote it — rationale → `PLAN.md › Key decisions`, binding fact → `CONTEXT.md › Locked
   decisions`, with the research doc as the citation. **Don't move `Next action`** — `research` sharpens the
   stage you're in, exactly like `grill`.

---

## Verb: `refine` — decompose the plan into phases, then reshape (markdown only)

Two modes, one verb. Re-plan without touching code.

**First run — decompose.** No phase list yet. Turn `PLAN.md` into the real, ordered phase list in
`WORKLOG.md`:
1. Read `PLAN.md` and `CONTEXT.md`.
2. Break the work into phases — one phase = one coherent, **independently-verifiable** unit. Order so each
   phase depends only on earlier ones; note `depends_on` where it isn't obvious.
3. If `CONTEXT › Verification bar` names an oracle that doesn't exist yet, make **building it phase 0**.
   (`gate.sh` may already invoke that oracle — it just fails closed, holding the gate red, until phase 0
   builds it.)
4. Flag any irreversible/terminal phase `🔒 gated`.
5. Set `WORKLOG.md › Next action` to `/junji next`.

**Later runs — reshape.** A phase list exists but is the wrong shape (phases too big, too small, mis-ordered,
or a goal reframe changed things):
- Split phases that bundle unrelated work; merge phases too small to verify alone; reorder so each phase only
  depends on earlier ones.
- If a **locked decision** changed, edit it in `CONTEXT.md`, record the new directive under "Standing
  overrides", mirror the rationale into `PLAN.md`, and renumber/re-scope affected phases. Because it lands on
  disk, every later window obeys it automatically.

Either mode: keep edits to `WORKLOG.md` (and `CONTEXT.md`/`PLAN.md` only for changed locked decisions).
**Write no code, touch no `phases/` plans.** Report the resulting phase list.

---

## Verb: `next` — run one phase end to end (the looped monolith)

The core per-phase protocol. **One phase per execution — never start the next one.** A human types "do the
next task"; an autonomous driver calls this in a loop.

1. **Load state.** Read `CONTEXT.md`, `WORKLOG.md` (status + Carry-forward), and `HOW-WE-WORK.md`. Pick the
   first `⬜ pending` phase. **If it is `🔒 gated`, stop and ask the human — do not proceed** (unless this
   run pre-authorized gated phases — e.g. the driver's `--allow-gated`, which states so in the prompt).
2. **Research.** Read the exact source files the phase names. Study idiomatic patterns for the slice (use
   the repo's doc tooling / context7 for unfamiliar libraries). Bar: faithful to current behavior **and**
   idiomatic, clean, lint-passing.
3. **Write the phase plan.** Create `phases/phase-NN-<slug>.md` from `references/phase-plan.template.md`.
   Fill "Goal & scope" with an explicit **Explicitly out** list — that list is what stops scope creep.
4. **Implement.** On the project's fixed branch (from CONTEXT › Standing overrides), scoped strictly to this
   phase. Resist adjacent improvements — record them as follow-ups in the phase plan.
5. **Verify.** Run the full gate — `bash .junji/gate.sh` (the runnable form of `CONTEXT.md › Verification
   bar`; keep the two in sync). Every command exits 0, including the differential/correctness oracle.
   **Never weaken a gate to pass** — fix the root cause or halt.
6. **Compact the worklog.** Mark the phase `✅` with a 1–2 line summary. Move any decision or discovered
   fact later phases depend on into **"Carry-forward decisions"** (environment gotchas, chosen
   versions/APIs, architectural asymmetries). Trim the finished phase; keep the next one detailed. Add an
   **Outcome** section to the phase plan. Update `Next action` (`/junji next` while `⬜` phases remain, else
   `/junji consolidate`). _If a driver is running this unattended, make carry-forward and Outcome fatter and
   self-contained — they are the only memory the next window inherits._
7. **Commit.** Conventional commit, honoring CONTEXT › Standing overrides (e.g. "commit locally, never
   push"). Open/update the phase PR if that's the project's flow.

Report: the phase completed, the gate result, and the one-line summary now in WORKLOG.md.

---

## Verb: `consolidate` — collapse the working folder into one repo-native spec (run once, at the end)

Replace the execution record with the *documentation* a later reader actually wants. `phases/` is a *build
log*; the deliverable is the spec. This verb is **destructive by design** — the working folder is removed
and a single file takes its place. Nothing is lost: git history holds the build log, and that is the
archaeology now, not the working tree.

1. **Guard.** Refuse to run unless **every phase is `✅`** — never collapse a live project. (A `🔒 gated`
   terminal phase must already have run on human go-ahead, or been explicitly waived.)
2. **Read** every `phases/phase-*.md` (especially **Outcome** sections), any `researches/*.md`,
   `WORKLOG.md › Carry-forward decisions`, `PLAN.md` (the original problem + rationale), and `CONTEXT.md` —
   including **CONTEXT › Deliverable spec model**.
3. **Render in the repo's spec model.** Produce the document in the **section outline recorded in CONTEXT ›
   Deliverable spec model, verbatim** (that inlined outline is authoritative — follow it even if the
   referenced skill or exemplar isn't loaded). Map the material into those sections: **what the system is**
   + the **locked decisions** (now settled facts); a **concise phase-by-phase story** of what each phase
   delivered and its key findings (**dropping** risks-that-didn't-fire, scaffolding, and acceptance
   checklists); the **carry-forward decisions** and any **`researches/` findings** folded into a
   design-notes/gotchas section. Reads like documentation, not a diff log. _(No model recorded — an older project? Fall back to a plain narrative in
   that same shape.)_
4. **Write to the model's home** — the location + filename from CONTEXT › Deliverable spec model (the
   repo's native spec home if it has one, else `specs/`), **named for what was delivered, never
   `SPECIFICATION.md`** (fallback: `specs/<slug>.md`).
5. **Collapse the folder.** `git add` the new spec, then `git rm -r .junji/` (PLAN, CONTEXT, `gate.sh`,
   HOW-WE-WORK, WORKLOG, phases, researches, and any driver-owned `config.yml`/`anubis.yml`/`ledger.jsonl` — all of it,
   including the `Next action` pointer) in a **single commit**. The deliverable is the only survivor in the
   working tree.
6. **Report** the new file's path and confirm the working folder was collapsed into it.

---

## Autonomous driver (looping `next` without a human)

`next` is built so a thin external supervisor can loop it unattended — but only *after* a human has run
`begin → plan → refine` (the driver never plans). The supervisor spawns a **fresh** Claude Code run per
phase (`claude -p "Read .junji/HOW-WE-WORK.md and do the next task"`), then verifies the contract the phase
already enforces on disk — phase marked `✅`, a new commit exists, the gate re-runs green — halting on a
`🔒 gated` phase (unless launched with `--allow-gated`), a broken contract, or a stall. The supervisor
carries no work-intelligence; the verification oracle does the real QA, which is why defining a strong oracle
in `plan` matters most. Full loop, halt conditions, and safety envelope:
**`references/autonomous-driver.md`**.

**Optional self-correction (anubis).** The driver can run each phase as a 3-act flow instead of one turn:
it asks the agent for the *planning* steps only (1–3 — write the phase plan, then stop), an `anubis`
self-correction loop converges the *implementation* (steps 4–5) against the gate plus an advisory review
judge, then it asks the agent for the *completion* steps (6–7 — compact the worklog + commit). The on-disk
contract is unchanged. See `references/autonomous-driver.md`.

**Optional recovery (a last look before halt).** The driver can intercept a *remediable* halt with one
bounded, re-verified agent turn instead of stopping for a human: **repair** (on by default) commits a
left-behind deliverable when the gate is already green; **triage** (opt-in) grants one more steered anubis run
when the build didn't converge. Recovery extends budget, never grants "done" — the gate and git stay the sole
arbiter. It is configured in a `recovery:` block and bounded by `max_grants` plus a `--max-cost`/`--max-tokens`
ceiling. See `references/autonomous-driver.md`.

## Rules

- Stages don't collapse: `begin` scaffolds + surveys (gathers facts, decides nothing), `plan` thinks,
  `refine` shapes the phase list, `next` executes one phase; `grill` and `research` are on-demand passes that
  sharpen without advancing the pointer. The `Next action` pointer in WORKLOG tracks where you are.
- One phase per `next`. Junji, not batched. Never start the following phase.
- `PLAN.md`, `CONTEXT.md`, and `HOW-WE-WORK.md` are stable (PLAN/CONTEXT move only when a decision changes,
  via `plan`/`grill`/`refine`); churn lives in `WORKLOG.md` (compacted) and `phases/`.
- The verification gate is sacred — never weakened to pass.
- Encode candor and guardrails as data (`🔒 gated` flags; honest reporting of what the gate actually says).
  An unattended loop amplifies whatever culture you encode.
- Honor standing overrides recorded in CONTEXT verbatim (branch, push policy, scope boundaries).
