# How we work on <project>

This file lets a fresh context window act correctly on a single instruction: **"do the next task."**
It is **stable** — copied verbatim by `begin` and not edited per phase. Project-specific facts live in
`.mugen/run/CONTEXT.md`; the living position (and the current `Next action`) lives in `.mugen/run/WORKLOG.md`.

> The filesystem is the durable memory. The context window is a disposable cache.
> Write every decision, plan, and learning to `.mugen/run/` *before* the window ends.
> Skill files live under `.mugen/run/`; the gate lives at `.mugen/gate.sh`. Never create `phases/`, `PLAN.md`,
> `CONTEXT.md`, `WORKLOG.md`, or `gate.sh` at the repo root or at `.mugen/` root.

This file governs the **execution** loop. Getting here is `begin` (scaffold) → `plan` (write
`.mugen/run/PLAN.md`, define the verification bar) → `refine` (decompose `.mugen/run/PLAN.md` into the phase list
below); from then on every "do the next task" runs `next`.

## On "do the next task" (= `/junji next`)

1. **Load state.** Read `.mugen/run/CONTEXT.md`, `.mugen/run/WORKLOG.md` (status + "Carry-forward decisions"), and
   this file (`.mugen/run/HOW-WE-WORK.md`). Find the first `⬜ pending` phase. **If it is `🔒 gated`, stop and
   ask a human — do not proceed** (unless this run says gated phases are pre-authorized — e.g. bare
   `yokai`, which states so in the prompt; `yokai --guarded` restores the halt).
2. **Research.** Read the exact source files the phase names. Study idiomatic patterns for the slice. The
   bar: faithful to current behavior AND idiomatic, clean, lint-passing.
3. **Write the phase plan.** Create `.mugen/run/phases/phase-NN-<slug>.md` from the phase-plan template. Fill
   the **Explicitly out** list — it is what prevents scope creep. Never write under repo-root `phases/`.
4. **Implement.** On the fixed branch (see `.mugen/run/CONTEXT.md › Standing overrides`), scoped strictly to
   this phase. Do not start the next phase. Record adjacent ideas as follow-ups, don't act on them.
5. **Verify.** Run the full gate — `bash .mugen/gate.sh` (keep it in lockstep with
   `.mugen/run/CONTEXT.md › Verification bar`). Every command exits 0, including the correctness/differential
   oracle. Never weaken a gate to pass — fix the root cause or halt.
6. **Compact the worklog.** Mark the phase `✅` with a 1–2 line summary. Move anything later phases depend
   on into "Carry-forward decisions". Trim the finished phase; keep the next detailed. Add an **Outcome**
   section to the phase plan. Update `Next action` (`/junji next` while `⬜` phases remain, else
   `/junji consolidate`). (When run unattended, make carry-forward + Outcome fatter and self-contained.)
7. **Commit.** Conventional commit, honoring `.mugen/run/CONTEXT.md › Standing overrides`. Open/update the
   phase PR if that is the project's flow. Before staging: put regenerable noise (deps, build outs,
   test/tool caches — e.g. `node_modules/`, `dist/`, `target/`, coverage) in `.gitignore` and do not
   commit it as part of the phase deliverable.

> **Driver split (optional).** An autonomous driver may run these steps as three acts across separate fresh
> windows — *Plan* (1–3), *Build* (4–5, possibly a `tengu` self-correction loop against the gate), *Seal*
> (6–7). The steps and the definition of done are identical; only who runs each changes.

## Rules

- **One phase per execution.** Junji, not batched. After that phase's compact + commit, **stop** — never
  continue to the next phase in the same window (the driver or a human starts the next turn).
- **Never consolidate unattended.** When no `⬜` phases remain, set `Next action` to `/junji consolidate`
  and stop. Do **not** run consolidate, `git rm -r .mugen/run/`, or otherwise delete `.mugen/run/` unless a human
  (or an explicit `/junji consolidate` invocation) asked for that destructive collapse.
- Keep `.mugen/run/CONTEXT.md` and this file stable; churn lives in `.mugen/run/WORKLOG.md` (compacted) and
  `.mugen/run/phases/`.
- Follow the repo's code style and commit conventions (see `.mugen/run/CONTEXT.md`).
- Never weaken lint/test/typecheck or the correctness oracle to pass. Fix root causes.
- Report what the gate actually says. If a metric is misleading, frame it honestly rather than shipping a
  flattering-but-wrong number.

## Definition of done (per phase)

The phase's Acceptance checklist is all checked AND every command in
`.mugen/run/CONTEXT.md › Verification bar` exits 0 AND the change is committed per the standing overrides.

## Definition of done (whole effort)

Every phase is `✅`, the full corpus passes the verification bar, and `consolidate` has collapsed
`.mugen/run/` into the single deliverable spec (per `.mugen/run/CONTEXT.md › Deliverable spec model`). Any
`🔒 gated` terminal phase runs only on explicit human go-ahead.

## Phase-plan template

See `.mugen/run/phases/` — each plan follows `phase-plan.template.md`: Outcome · Goal & scope (in /
**Explicitly out**) · Port from · Approach · Risks & mitigations · Tests & parity gate · Acceptance
checklist.
