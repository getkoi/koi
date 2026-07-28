# Verb: `refine` — decompose the plan into phases, then reshape

Two modes, one verb. Re-plan without touching code.

**First run — decompose.** No phase list yet. Turn `.koi/run/PLAN.md` into the ordered phase list in
`.koi/run/WORKLOG.md`:

1. Read `.koi/run/PLAN.md` and `.koi/run/CONTEXT.md`.
2. Break the work into phases — one phase = one coherent, **independently-verifiable** unit. Order so each
   phase depends only on earlier ones; note `depends_on` where it isn't obvious.
3. If `.koi/run/CONTEXT.md › Verification bar` names an oracle that doesn't exist yet, make **building it
   phase 0**. (a sensor under `.koi/sensors/` may already invoke that oracle — it fails closed until phase 0 builds it.)
4. Flag any irreversible/terminal phase `🔒 gated`.
5. Set `.koi/run/WORKLOG.md › Next action` to `/junji next`.

**Later runs — reshape.** A phase list exists but is the wrong shape (too big, too small, mis-ordered, or a
goal reframe changed things):

- Split phases that bundle unrelated work; merge phases too small to verify alone; reorder so each phase
  only depends on earlier ones.
- If a **locked decision** changed, edit it in `.koi/run/CONTEXT.md`, record the new directive under
  Standing overrides, mirror the rationale into `.koi/run/PLAN.md`, and renumber/re-scope affected phases.

Either mode: keep edits to `.koi/run/WORKLOG.md` (and CONTEXT/PLAN only for changed locked decisions).
**Write no code, touch no `.koi/run/phases/` plans.** Report the resulting phase list.
