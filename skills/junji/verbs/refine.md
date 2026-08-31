# Verb: `refine` — decompose the plan into phases, then reshape

Two modes, one verb. Re-plan without touching code.

Chat like `references/chat.md`. Write the phase list in BACKLOG as **reference** per `references/docs.md`.

**First run — decompose.** No phase list yet. Turn `.koi/run/PLAN.md` into the ordered phase list in
`.koi/run/BACKLOG.md`:

1. Read `.koi/run/PLAN.md` and `.koi/run/CONTEXT.md`.
2. Break the work into phases — one phase = one coherent, **independently-verifiable** unit. Order so each
   phase depends only on earlier ones; note `depends_on` where it isn't obvious.
3. Flag any irreversible/terminal phase `[gated]`.
4. **Select strategy.** Write exactly one of `[plain]` or `[swarm]` on every heading, after optional
   `[gated]` and before the status tag. Default `[plain]`. Pick `[swarm]` only when **all** of these hold:
   - The phase is still one verification bar — do not use swarm instead of splitting into phases.
   - The work is the same kind of step across many independently mergeable items (N files, N handlers,
     a mechanical migration). Analogous to [Claude Code workflows](https://code.claude.com/docs/en/workflows)
     when a task is larger than one agent can hold, or the same step must run across many items.
   - Workers would not contend on the same files or on a shared API-shape decision (one mind / sequential
     coupling → `[plain]`).
   - A split would produce more than one work item. If it would collapse to one, `[plain]`.
   Maps: audit many routes, migrate every component, review every changed file. Does not map: research,
   plan-from-several-angles, keep-fixing-until-green (that is yokai's Build loop). Interactive `next`
   stays serial; the tag is for yokai.
5. Set `.koi/run/BACKLOG.md › Next action` to `/junji next`.

Heading shape (write these into BACKLOG; yokai parses every `### [status] P<n>` line as a phase):

```
### [plain] [todo] P0 - <first real slice>
Goal in one line. Source files to change. What to read.

### [plain] [todo] P1 - <next slice>
depends_on: P0.

### [swarm] [todo] P2 - <many independently mergeable items>
depends_on: P1. Same mechanical step across N files — yokai may fan out.

### [gated] [plain] [todo] PN - <terminal / irreversible step>
GATED: explicit human go-ahead.
```

Compacted `[done]` line `next` leaves behind:

```
### [plain] [done] P0 - Port the CLI entrypoint (2026-01-01)
One-line summary. Gate green. → `.koi/run/phases/phase-00-entrypoint.md`.
```

**Later runs — reshape.** A phase list exists, at least one phase is not `[done]`, and the list is the wrong
shape (too big, too small, mis-ordered, or a goal reframe changed things):

- Split phases that bundle unrelated work; merge phases too small to verify alone; reorder so each phase
  only depends on earlier ones.
- Re-run step 4 on every new, split, or merged heading. Keep an existing tag only when the rubric still
  holds for that phase.
- If a **locked decision** changed, edit it in `.koi/run/CONTEXT.md`, record the new directive under
  Standing overrides, mirror the rationale into `.koi/run/PLAN.md`, and renumber/re-scope affected phases.

**When every existing phase is `[done]`.** Do not add work. Say to `/junji iterate` with a request. Reshape
stays for a live list (any phase not yet `[done]`). First-run decompose is unchanged.

Either mode: keep edits to `.koi/run/BACKLOG.md` (and CONTEXT/PLAN only for changed locked decisions).
**Write no code, touch no `.koi/run/phases/` plans.** After writing, re-read every heading you added or
changed; if any omit both `[plain]` and `[swarm]`, add the tag before you stop. First line:
`Next action: /junji next`. Win line: `Strategy selected.` Then the numbered phase list, **each line
showing its strategy tag** (chat cap 5; the full list is in BACKLOG):
`1. [plain] P0 - …` / `2. [swarm] P3 - …`
