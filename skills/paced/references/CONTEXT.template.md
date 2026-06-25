# <project> — context

**Stable.** Written at bootstrap, edited only when a *locked decision* genuinely changes (rare; record the
change under "Standing overrides"). A fresh window reads this first to absorb the whole frame.

## What & why

<One paragraph: what this project does, what it changes, and the goal that justifies it. Name the thing it
replaces or builds, and the success condition.>

## Locked decisions

The settled choices that came out of the grilling pass. Each is a decision later phases must not relitigate.

- **<Area, e.g. Architecture>:** <the decision, stated as a fact> — <why this and not the obvious alternative>.
- **<Dependencies / tooling>:** <pinned crates/libraries/versions; anything explicitly NOT used and why>.
- **<Scope boundary>:** <what stays out of scope / stays in the old system forever>.
- **<Integration boundary>:** <how the new thing plugs in; what the boundary contract is>.

## Verification bar (load-bearing — this is how "done" is decided)

"Done" is commands that exit 0, never a judgment call. Run all of these in step 5 of every phase.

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

## Standing overrides

Durable user directives that outrank the default protocol. Honor verbatim in every window.

- **Branch:** `<the single branch all phases commit to>`.
- **Push policy:** <e.g. "commit locally, never push" | "push after each phase">.
- **<Other standing directive>:** <e.g. "keep both old and new runnable for comparison; do not delete the
  old one">.

## Code style & commits

<Point to the repo's style guide and commit convention; the few rules that matter most for generated code.>
