# Verb: `iterate` — grill a post-execution delta onto the backlog

After every phase is `[done]`, add more work without consolidating. **Markdown only — write no product code.**
One call may append N independently-verifiable phases; the grilling *is* the plan (the exploration writes
the phase how-to contracts). Execution is `/junji next` or yokai.

Chat like `references/chat.md`. Write phase plans as **how-to contracts** and BACKLOG as **reference**
per `references/docs.md`. Crystallize locks like `verbs/grill.md`.

**Guard.** Stop unless all of these hold — name the miss and the verb to run instead:

- `.koi/run/PLAN.md` exists (else `/junji plan`).
- `.koi/run/BACKLOG.md` has **at least one** phase heading (else `/junji refine`).
- **Every** phase is `[done]` — no `[todo]`, no in-flight tag (`[planning]` / `[building]` / `[sealing]`)
  (else `/junji next` / yokai). Serial: illegal while any phase is not done.
- The user named a request. Missing → ask what to iterate, one line, stop.

`iterate` never occupies Next action.

1. **Gather.** Read `.koi/run/CONTEXT.md` (including **Skills**), `.koi/run/PLAN.md`, `.koi/run/BACKLOG.md` (Carry-forward +
   compacted phases). If `.koi/run/researches/` exists, **read every research note**. If
   `.koi/run/DESIGN.md` exists (or `CONTEXT.md › Design contract` names it), **read it**. Skim the
   implemented code enough to name what the request would change.
1b. **Activate design when needed.** Same as **`verbs/plan.md` step 1b**: human-facing surface and no
   `DESIGN.md` → follow **`verbs/design.md`** (or instruct `/junji design …`) before locking surface
   decisions. Pure backend / library / non-UI work: skip entirely.
2. **Reason.** Form a position on the request *before* grilling: what changes, what stays out, a candidate
   slice list (count, boundaries, `depends_on`, `[gated]`, `[plain]` / `[swarm]`, `[low]` / `[medium]` /
   `[high]` / `[ultra]`).
3. **Grill.** Follow **`verbs/grill.md`**. The frontier includes the slice list (how many phases, each
   phase's in/out, `depends_on`, `[gated]`, **strategy** `[plain]` vs `[swarm]`, and **tier**
   `[low]` / `[medium]` / `[high]` / `[ultra]`). Do **not** write phase
   files or BACKLOG headings until the frontier is empty and the user confirms shared understanding.
4. **Crystallize.** Already happening during the grill. New terms → `CONTEXT.md › Language`. New locks →
   CONTEXT (fact) + `PLAN.md › Key decisions` (rationale). Do not rewrite PLAN's problem/approach unless
   the goal is reframed (standing override). Touch `.koi/sensors/` only if grilling settles a bar change
   (keep `CONTEXT.md › Verification bar` in lockstep). Visual locks → `.koi/run/DESIGN.md`.
5. **Select strategy.** For every phase you are about to write, pick exactly one of `[plain]` or `[swarm]`.
   Default `[plain]`. Pick `[swarm]` only when **all** of these hold (same rubric as `verbs/refine.md`
   step 4 — apply it here; do not skip this step):
   - The phase is still one verification bar — do not use swarm instead of splitting into phases.
   - The work is the same kind of step across many independently mergeable items (N files, N handlers,
     a mechanical migration).
   - Workers would not contend on the same files or on a shared API-shape decision.
   - A split would produce more than one work item. If it would collapse to one, `[plain]`.
   Compacted `[done]` headings on the existing list are **not** a template — they may lack a strategy
   tag. A phase with no choice is not written.
6. **Select tier.** For every phase, pick exactly one of `[low]`, `[medium]`, `[high]`, or `[ultra]`
   (same rubric as `verbs/refine.md` step 5). Default **medium**. Compacted `[done]` headings are not a
   template — they may lack a tier tag. Write the tag; do not copy a missing one.
7. **Write the backlog.** Continue `P{max+1}` (yokai only parses `P<digits>`). For each settled phase:
   - Append a BACKLOG heading that **includes strategy and tier**:
     `### [plain] [medium] [todo] PN - title` or `### [swarm] [low] [todo] PN - title`
     (`[gated]` first when gated: `### [gated] [plain] [high] [todo] PN - title`).
     Then one-line goal, source files, `depends_on` where it isn't obvious.
   - Write `.koi/run/phases/phase-NN-<slug>.md` from `templates/phase-plan.template.md` — full how-to
     contract (**Explicitly out**, numbered Approach). Pad NN to match siblings (usually two digits;
     yokai match is padding-robust). Never write under repo-root `phases/`. Do not mirror strategy or
     tier on the phase-plan `Status:` line.
   After writing, re-read the **new** headings. If any omit both `[plain]` and `[swarm]`, or omit a
   tier tag, add the missing tag before commit. Write **no product code**.
8. **Commit.** Conventional commit of the working-folder artifacts (PLAN / CONTEXT / BACKLOG / new phase
   files, DESIGN if touched). Honor Standing overrides (e.g. commit locally, never push). No product tree.
9. **Advance the pointer & stop.** Set `.koi/run/BACKLOG.md › Next action` to `/junji next`. First line:
   `Next action: /junji next`. Win line: `Strategy selected.` Then the numbered new phase list, **each
   line showing strategy and tier** (chat cap 5; the full list is in BACKLOG):
   `1. [plain] [medium] P12 - …` / `2. [swarm] [low] P13 - …`
