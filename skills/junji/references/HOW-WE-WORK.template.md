# How we work on <project>

This file lets a fresh context window act correctly on a single instruction: **"do the next task."**
It is **stable** — copied verbatim by `begin` and not edited per phase. Project-specific facts live in
`CONTEXT.md`; the living position (and the current `Next action`) lives in `WORKLOG.md`.

> The filesystem is the durable memory. The context window is a disposable cache.
> Write every decision, plan, and learning to this folder *before* the window ends.

This file governs the **execution** loop. Getting here is `begin` (scaffold) → `plan` (write `PLAN.md`,
define the verification bar) → `refine` (decompose `PLAN.md` into the phase list below); from then on every
"do the next task" runs `next`.

## On "do the next task" (= `/junji next`)

1. **Load state.** Read `CONTEXT.md`, `WORKLOG.md` (status + "Carry-forward decisions"), and this file.
   Find the first `⬜ pending` phase. **If it is `🔒 gated`, stop and ask a human — do not proceed**
   (unless this run says gated phases are pre-authorized — e.g. bare `yokai`, which states so in the
   prompt; `yokai --guarded` restores the halt).
2. **Research.** Read the exact source files the phase names. Study idiomatic patterns for the slice. The
   bar: faithful to current behavior AND idiomatic, clean, lint-passing.
3. **Write the phase plan.** Create `phases/phase-NN-<slug>.md` from the phase-plan template. Fill the
   **Explicitly out** list — it is what prevents scope creep.
4. **Implement.** On the fixed branch (see CONTEXT › Standing overrides), scoped strictly to this phase.
   Do not start the next phase. Record adjacent ideas as follow-ups, don't act on them.
5. **Verify.** Run the full gate in `CONTEXT.md › Verification bar`. Every command exits 0, including the
   correctness/differential oracle. Never weaken a gate to pass — fix the root cause or halt.
6. **Compact the worklog.** Mark the phase `✅` with a 1–2 line summary. Move anything later phases depend
   on into "Carry-forward decisions". Trim the finished phase; keep the next detailed. Add an **Outcome**
   section to the phase plan. Update `Next action` (`/junji next` while `⬜` phases remain, else
   `/junji consolidate`). (When run unattended, make carry-forward + Outcome fatter and self-contained.)
7. **Commit.** Conventional commit, honoring CONTEXT › Standing overrides. Open/update the phase PR if that
   is the project's flow.

> **Driver split (optional).** An autonomous driver may run these steps as three acts across separate fresh
> windows — *Plan* (1–3), *Build* (4–5, possibly a `tengu` self-correction loop against the gate), *Seal*
> (6–7). The steps and the definition of done are identical; only who runs each changes.

## Rules

- **One phase per execution.** Junji, not batched. After that phase's compact + commit, **stop** — never
  continue to the next phase in the same window (the driver or a human starts the next turn).
- **Never consolidate unattended.** When no `⬜` phases remain, set `Next action` to `/junji consolidate`
  and stop. Do **not** run consolidate, `git rm -r .mugen/`, or otherwise delete `.mugen/` unless a human
  (or an explicit `/junji consolidate` invocation) asked for that destructive collapse.
- Keep `CONTEXT.md` and this file stable; churn lives in `WORKLOG.md` (compacted) and `phases/`.
- Follow the repo's code style and commit conventions (see `CONTEXT.md`).
- Never weaken lint/test/typecheck or the correctness oracle to pass. Fix root causes.
- Report what the gate actually says. If a metric is misleading, frame it honestly rather than shipping a
  flattering-but-wrong number.

## Definition of done (per phase)

The phase's Acceptance checklist is all checked AND every command in `CONTEXT.md › Verification bar` exits
0 AND the change is committed per the standing overrides.

## Definition of done (whole effort)

Every phase is `✅`, the full corpus passes the verification bar, and `consolidate` has collapsed the
working folder into the single deliverable spec (per `CONTEXT.md › Deliverable spec model`). Any
`🔒 gated` terminal phase runs only on explicit human go-ahead.

## Phase-plan template

See `phases/` — each plan follows `phase-plan.template.md`: Outcome · Goal & scope (in / **Explicitly
out**) · Port from · Approach · Risks & mitigations · Tests & parity gate · Acceptance checklist.
