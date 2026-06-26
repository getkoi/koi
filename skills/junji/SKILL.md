---
name: junji
description: >-
  Junji execution framework for long, multi-session engineering projects (ports, migrations, large
  refactors, greenfield builds): drive a big effort across disposable context windows using an on-disk
  working folder as durable memory. Four verbs. `bootstrap` scaffolds the working folder
  (CONTEXT/HOW-WE-WORK/WORKLOG/phases) from a source doc — RFC/ADR/PRD/idea — after a grilling pass.
  `refine` re-sizes, splits/merges, and dependency-orders the phase list (markdown only, no code).
  `next` runs ONE full phase end to end (research → write phase plan → implement → verify → compact the
  worklog → commit) — this is the per-phase loop a human or an autonomous driver calls repeatedly.
  `consolidate` collapses the whole working folder into one spec file written in the repo's own spec model
  and named for what was delivered (phase scaffolding removed; git history is the archive). Use when the
  user wants to plan or run a phased/junji project, says "do the next task", or invokes /junji (optionally
  with a verb). The skill is project-agnostic: everything project-specific lives in the working folder it
  manages (.junji/<project>/), never in this skill.
license: MIT
user-invocable: true
metadata:
  author: matheusps
  version: "0.1.0"
---

# Junji execution

Run a long, decomposable project across many context windows without losing the plot. The method rests
on one idea:

> **The filesystem is the durable memory. The context window is a disposable cache.**

Every decision, plan, learned fact, and the current position live in versioned markdown under
`.junji/<project>/`. A window can be thrown away and rebuilt at any time, because rehydrating it is just
reading that folder. This is what makes the work survive compaction — and what lets an autonomous driver
spawn a fresh process per phase (see "Autonomous driver" below).

## The working folder this skill manages

```
.junji/<project>/
  CONTEXT.md       STABLE — what/why, locked decisions, the verification bar, file map, standing overrides
  HOW-WE-WORK.md   STABLE — the per-phase protocol a fresh window follows (copied verbatim at bootstrap)
  WORKLOG.md       LIVING — phase list + status + "Carry-forward decisions"; compacted as phases complete
  phases/          APPEND — one plan per phase (phase-00-*.md, …), gains an Outcome section on completion
```

`.junji/` is **git-committed** durable memory (not scratch) — one `.junji/<project>/` subfolder per
concurrent project. The deliverable doesn't live here; `consolidate` writes it to the repo's native spec
home and removes the project's folder.

Templates for all four live in this skill's `references/` folder. Status vocabulary in WORKLOG.md:
`⬜ pending · 🟡 in progress · ✅ done (compacted)`. A phase that must not auto-run (destructive /
irreversible / needs a human decision) is flagged `🔒 gated`.

Two senses of "compact" — keep them separate:
- **Context compaction** (`/compact`): only needed to keep ONE long human session alive. A fresh window
  per phase makes it unnecessary.
- **Worklog compaction**: trimming the living WORKLOG.md so finished phases collapse to one line. This is
  a content edit done by the `next` verb every phase, independent of context length. **Always do this.**

## Dispatch

Parse the first argument as the verb: `bootstrap` | `refine` | `next` | `consolidate`.
- No verb but the user said "do the next task" (or similar) → run **`next`**.
- No verb and the working folder doesn't exist yet → run **`bootstrap`**.
- Ambiguous → ask which verb in one line, list the four.

If a `<project>` isn't given, infer it from the single folder under `.junji/*/` that contains a
`HOW-WE-WORK.md`; if there are several, ask which.

---

## Verb: `bootstrap` — scaffold the working folder (run once)

Turns a source doc or a rough idea into the working folder. Skill §10 calls this `plan-bootstrap`.

1. **Gather the source.** Read the RFC/ADR/PRD/idea the user points at, and skim the target codebase
   enough to name what's being changed and what it depends on.
2. **Grill before writing.** Stress-test scope and terminology against the actual domain. If the repo has
   a `grill-with-docs` skill, invoke it; otherwise do an inline grilling pass — challenge each proposed
   decision ("why this, not that?"), surface hidden assumptions, and sharpen vague terms into the codebase's
   real vocabulary. The output of grilling is the set of **locked decisions**.
3. **Define the verification bar (do this carefully — it is load-bearing).** Decide the objective,
   automatable gate that proves a phase is correct (see CONTEXT template › Verification bar). It must be
   commands that exit 0, never a judgment call. Strongly prefer a **differential or golden-output oracle**
   (run the new thing against the source of truth and diff). If one doesn't exist yet, make *building it*
   the first phase.
4. **Pin the deliverable spec model.** Decide what `consolidate` will produce at the end. Detect the host
   repo's native convention — scan `specs/`, `docs/`, `rfcs/`, `adr/` for an existing house format, and
   check for an authoring skill (`specification`, `rfc-writer`, `prd-writer`). Propose the detected model to
   the user; if there's none, fall back to a narrative default. Record it in CONTEXT › Deliverable spec
   model **as data** — the section outline inlined, plus the native location and filename convention — so a
   fresh/headless `consolidate` reproduces it deterministically.
5. **Write the four files** from `references/`, into `.junji/<project>/`:
   - `HOW-WE-WORK.template.md` → `HOW-WE-WORK.md` **verbatim** (it's stable; don't edit the protocol).
   - `CONTEXT.template.md` → `CONTEXT.md`, filling every `<…>` placeholder from steps 1–4.
   - `WORKLOG.template.md` → `WORKLOG.md`, replacing the example phases with a real ordered phase list
     (one phase = one coherent, independently-verifiable unit of work). Flag any irreversible terminal
     phase `🔒 gated`. Leave "Carry-forward decisions" empty.
   - Create the empty `phases/` folder.
6. **Add the ignition.** So a bare "do the next task" works in a fresh window, write a one-line note to
   persistent memory: _"<project>: junji; 'do the next task' → run /junji next (.junji/<project>/HOW-WE-WORK.md)."_
   (Or rely on the autonomous driver to inject it — see below.)
7. **Stop. Do not start phase 0.** Report the phase list and wait for "do the next task" (or `/junji next`).

---

## Verb: `refine` — reshape the phase list (markdown only)

Re-plan without touching code. Skill §10 calls this `phase-split`/`refine`. Use when phases are too big,
too small, mis-ordered, or a goal reframe changed the shape.

1. Read `CONTEXT.md` and `WORKLOG.md`.
2. Split phases that bundle unrelated work; merge phases too small to verify alone; reorder so each phase
   only depends on earlier ones. Note `depends_on` where it isn't obvious.
3. If a **locked decision** changed (a goal reframe), edit it in `CONTEXT.md`, record the new directive
   under "Standing overrides", and renumber/re-scope affected phases. Because it lands on disk, every later
   window obeys it automatically.
4. Keep edits to `WORKLOG.md` (and `CONTEXT.md` only for changed locked decisions). **Write no code, touch
   no `phases/` plans.** Report the diff in the phase list.

---

## Verb: `next` — run one phase end to end (the looped monolith)

The core per-phase protocol. Skill §10 calls this `next-task`. **One phase per execution — never start the
next one.** A human types "do the next task"; an autonomous driver calls this in a loop.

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
5. **Verify.** Run the full gate from `CONTEXT.md › Verification bar`. Every command exits 0, including the
   differential/correctness oracle. **Never weaken a gate to pass** — fix the root cause or halt.
6. **Compact the worklog.** Mark the phase `✅` with a 1–2 line summary. Move any decision or discovered
   fact later phases depend on into **"Carry-forward decisions"** (environment gotchas, chosen
   versions/APIs, architectural asymmetries). Trim the finished phase; keep the next one detailed. Add an
   **Outcome** section to the phase plan. _If a driver is running this unattended, make carry-forward and
   Outcome fatter and self-contained — they are the only memory the next window inherits._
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
2. **Read** every `phases/phase-*.md` (especially **Outcome** sections), `WORKLOG.md › Carry-forward
   decisions`, and `CONTEXT.md` — including **CONTEXT › Deliverable spec model**.
3. **Render in the repo's spec model.** Produce the document in the **section outline recorded in CONTEXT ›
   Deliverable spec model, verbatim** (that inlined outline is authoritative — follow it even if the
   referenced skill or exemplar isn't loaded). Map the material into those sections: **what the system is**
   + the **locked decisions** (now settled facts); a **concise phase-by-phase story** of what each phase
   delivered and its key findings (**dropping** risks-that-didn't-fire, scaffolding, and acceptance
   checklists); the **carry-forward decisions** folded into a design-notes/gotchas section. Reads like
   documentation, not a diff log. _(No model recorded — an older project? Fall back to a plain narrative in
   that same shape.)_
4. **Write to the model's home** — the location + filename from CONTEXT › Deliverable spec model (the
   repo's native spec home if it has one, else `specs/`), **named for what was delivered, never
   `SPECIFICATION.md`** (fallback: `specs/<slug>.md`).
5. **Collapse the folder.** `git add` the new spec, then `git rm -r .junji/<project>/` (CONTEXT,
   HOW-WE-WORK, WORKLOG, phases — all of it) in a **single commit**. Remove the now-stale ignition note
   from persistent memory. The deliverable is the only survivor in the working tree.
6. **Report** the new file's path and confirm the working folder was collapsed into it.

---

## Autonomous driver (looping `next` without a human)

`next` is built so a thin external supervisor can loop it unattended: spawn a **fresh** Claude Code run
per phase (`claude -p "Read .junji/<project>/HOW-WE-WORK.md and do the next task"`), then verify the
contract the phase already enforces on disk — phase marked `✅`, a new commit exists, the gate re-runs
green — halting on a `🔒 gated` phase (unless launched with `--allow-gated`), a broken contract, or a
stall. The supervisor carries no
work-intelligence; the verification oracle does the real QA, which is why defining a strong oracle at
`bootstrap` matters most. Full loop, halt conditions, and safety envelope:
**`references/autonomous-driver.md`**.

**Optional self-correction (anubis).** The driver can run each phase as a 3-act flow instead of one turn:
it asks the agent for the *planning* steps only (1–3 — write the phase plan, then stop), an `anubis`
self-correction loop converges the *implementation* (steps 4–5) against the gate plus an advisory review
judge, then it asks the agent for the *completion* steps (6–7 — compact the worklog + commit). The on-disk
contract is unchanged. See `references/autonomous-driver.md`.

## Rules

- One phase per `next`. Junji, not batched. Never start the following phase.
- `CONTEXT.md` and `HOW-WE-WORK.md` stay stable; churn lives in `WORKLOG.md` (compacted) and `phases/`.
- The verification gate is sacred — never weakened to pass.
- Encode candor and guardrails as data (`🔒 gated` flags; honest reporting of what the gate actually says).
  An unattended loop amplifies whatever culture you encode.
- Honor standing overrides recorded in CONTEXT verbatim (branch, push policy, scope boundaries).
