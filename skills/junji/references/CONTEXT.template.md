# <project> — context

**Stable.** Skeleton laid by `begin`; filled by `plan`, which promotes the load-bearing facts up from
`PLAN.md`. Edited later only when a *locked decision* genuinely changes (rare; record the change under
"Standing overrides"). A fresh execution window reads this first to absorb the whole frame.

## What this is

<One or two sentences for orientation — what this project builds or changes — so a fresh execution window
knows what it's working on without opening anything else. The full story (problem, approach, reasoning,
success criteria) lives in `PLAN.md`; this is just the at-a-glance.>

## Locked decisions

The settled choices from grilling, in **binding fact-form** — each a decision later phases must not
relitigate. Their rationale lives in `PLAN.md › Key decisions`; CONTEXT wins for execution, PLAN for the why.

- **<Area, e.g. Architecture>:** <the decision, stated as a fact> — <why this and not the obvious alternative>.
- **<Dependencies / tooling>:** <pinned crates/libraries/versions; anything explicitly NOT used and why>.
- **<Scope boundary>:** <what stays out of scope / stays in the old system forever>.
- **<Integration boundary>:** <how the new thing plugs in; what the boundary contract is>.

## Verification bar (load-bearing — this is how "done" is decided)

"Done" is commands that exit 0, never a judgment call. Run all of these in step 5 of every phase. `plan`
also materializes this bar as `.junji/gate.sh` (the runnable form the driver and `next` execute) — keep the
two in lockstep.

- **Language gates:** `<formatter --check>`, `<linter -D warnings>`, `<unit tests>`.
- **Correctness oracle (the crown jewel):** `<command that proves the new output equals the source of
  truth>`. Prefer a **differential** check (run old + new on identical inputs and diff) or a **golden**
  check, under explicit equivalence tiers if exact bytes differ for benign reasons:
  - `<T0: byte-identical for …>`
  - `<T1: normalized-equal for … (normalize both sides to cancel benign formatting/ordering noise)>`
  If no oracle exists yet, the FIRST phase builds it.
- **Repo gates:** `<lint>`, `<test>`, `<typecheck>` — all exit 0.
- **Commit hygiene:** `<conventional-commit format / any hooks>`.

## File map

- **Port / change from:** `<exact source files and dirs the work reads and mirrors>`.
- **Mirror (shape only):** `<schemas/types to reproduce without changing>`.
- **Leave untouched:** `<what stays as-is — the boundary the project must not cross>`.
- **Corpus / fixtures:** `<the example inputs the verification bar runs over>`.

## Deliverable spec model

How `consolidate` renders the final document at project end — decided by `plan` by detecting the host
repo's native convention, and recorded here **as data** (not just a pointer), so a fresh, even headless,
window reproduces the same shape every time.

- **Format:** <model name + source, e.g. "SDD — the repo's `specification` skill" | "ADR" | "RFC" |
  "matches exemplar `<path>`" | "narrative default (no house style found)">.
- **Section outline (authoritative — `consolidate` follows THIS verbatim, even if the referenced
  skill/exemplar isn't loaded):**
  1. `<Section>` — <what belongs here>.
  2. `<Section>` — <what belongs here>.
  3. `<…>`
- **Location:** `<the repo's native spec home if it has one, e.g. docs/adr/ or rfcs/; else specs/>`.
- **Filename:** `<naming convention resolved to the deliverable, e.g. NNNN-<slug>.md | <slug>.md>` —
  represents what was delivered; **never `SPECIFICATION.md`**.

## Standing overrides

Durable user directives that outrank the default protocol. Honor verbatim in every window.

- **Branch:** `<the single branch all phases commit to>`.
- **Push policy:** <e.g. "commit locally, never push" | "push after each phase">.
- **<Other standing directive>:** <e.g. "keep both old and new runnable for comparison; do not delete the
  old one">.

## Code style & commits

<Point to the repo's style guide and commit convention; the few rules that matter most for generated code.>
