# <project> — context

**Reference — binding facts a fresh window obeys.** Skeleton laid by `begin` (including **Skills**);
filled further by `plan`. Edited later only when a locked decision genuinely changes (record the
change under Standing overrides). No rationale here — that lives in `PLAN.md`.

## What this is

<One or two sentences for orientation — what this project builds or changes — so a fresh execution window
knows what it's working on without opening anything else. The full story (problem, approach, reasoning,
success criteria) lives in `PLAN.md`; this is just the at-a-glance.>

## Language

The project's **ubiquitous language** — the few terms whose precise meaning the work hinges on, inferred from
this repo and sharpened during grilling. A glossary, **not** a spec: devoid of implementation detail. `begin`
pre-lists the raw candidate names it reads off the code (marked as guesses); `plan`/`grill` canonicalize each
— pick the term, define it, list the aliases to avoid so the vocabulary never drifts. Keep this distinct from
**Locked decisions** below: this section names *terms*, that one records *choices*.

**<Canonical term>**:
<One or two lines in the project's real domain terms — and, where it matters, how it differs from a
neighbouring term.>
_Avoid_: <the tempting-but-wrong synonyms this term replaces>

**<Canonical term>**:
<Definition.>
_Avoid_: <aliases>

## Locked decisions

The settled choices from grilling, **fact-only** — the decision, not why. Rationale lives in
`PLAN.md › Key decisions`. Later phases must not relitigate these.

- **<Area, e.g. Architecture>:** <the decision, stated as a fact>.
- **<Dependencies / tooling>:** <pinned crates/libraries/versions; anything explicitly NOT used>.
- **<Scope boundary>:** <what stays out of scope / stays in the old system forever>.
- **<Integration boundary>:** <how the new thing plugs in; what the boundary contract is>.

## Design contract

Optional. Filled by the `design` verb when this run needs a visual / experiential contract for human-facing
surfaces. Missing section (or "none") is normal for non-UI work.

- **Binding file:** `<.koi/run/DESIGN.md | none>`
- **Rule:** <e.g. "Any human-facing surface in this run must obey `.koi/run/DESIGN.md`" | "n/a — no UI">

## Skills

In-repo `SKILL.md` files this run must follow. Filled by `begin` **Skill scout** (facts). `plan` /
`grill` may canonicalize guesses. Not File map, not Design contract. Paths are repo-root-relative.

**Must** (named in `AGENTS.md` / `CLAUDE.md` / `DESIGN.md` / `PRODUCT.md` / `.cursor/rules`):

- `<path>` (`<name>`) — <when as the docs state, or "always">. Roles: `<design | next | plan | coder | judge | seal>`. <optional: _Guess_: inferred mapping>

**Available** (catalog, not named in those docs — `next` / coder / judge / seal do **not** load these):

- `<path>` (`<name>`) — <one line from SKILL.md description>
- `none`

**By role** (Must paths only; `none` if empty):

- **design:** `<paths or none>`
- **next:** `<paths or none>`
- **plan:** `<paths or none>`
- **coder:** `<paths or none>`
- **judge:** `<paths or none>`
- **seal:** `<paths or none>`

## Verification bar (load-bearing — this is how "done" is decided)

"Done" is commands that exit 0, never a judgment call. Run all of these in step 5 of every phase. `plan`
also materializes this bar as atomic `.koi/sensors/*.sh` scripts (the runnable form the driver and `next`
execute) — keep prose and scripts in lockstep. One concern per script.

- **Language gates:** `<formatter --check>`, `<linter -D warnings>`, `<unit tests>`.
- **Repo gates:** `<lint>`, `<test>`, `<typecheck>` — all exit 0.
- **Commit hygiene:** `<conventional-commit format / any hooks>`.

Wire the project's real stack gates. Do not invent a bespoke growing assertion script the judge can keep
punching holes in.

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
