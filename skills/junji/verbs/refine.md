# Verb: `refine` — decompose the plan into phases, then reshape

Two modes, one verb. Re-plan without touching code.

Chat like `references/chat.md`. Write the phase list in WORKLOG as **reference** per `references/docs.md`.

**First run — decompose.** No phase list yet. Turn `.koi/run/PLAN.md` into the ordered phase list in
`.koi/run/WORKLOG.md`:

1. Read `.koi/run/PLAN.md` and `.koi/run/CONTEXT.md`.
2. Break the work into phases — one phase = one coherent, **independently-verifiable** unit. Order so each
   phase depends only on earlier ones; note `depends_on` where it isn't obvious.
3. Flag any irreversible/terminal phase `[gated]`.
4. Set `.koi/run/WORKLOG.md › Next action` to `/junji next`.

**Later runs — reshape.** A phase list exists, at least one phase is not `[done]`, and the list is the wrong
shape (too big, too small, mis-ordered, or a goal reframe changed things):

- Split phases that bundle unrelated work; merge phases too small to verify alone; reorder so each phase
  only depends on earlier ones.
- If a **locked decision** changed, edit it in `.koi/run/CONTEXT.md`, record the new directive under
  Standing overrides, mirror the rationale into `.koi/run/PLAN.md`, and renumber/re-scope affected phases.

**When every existing phase is `[done]`.** Do not add work. Say to `/junji iterate` with a request. Reshape
stays for a live list (any phase not yet `[done]`). First-run decompose is unchanged.

Either mode: keep edits to `.koi/run/WORKLOG.md` (and CONTEXT/PLAN only for changed locked decisions).
**Write no code, touch no `.koi/run/phases/` plans.** First line: `Next action: /junji next`. Then the
numbered phase list (cap the chat recap at 5; the full list is in WORKLOG).
