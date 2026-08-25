# Verb: `design` — visual / experiential contract for the run

Synthesize a binding **visual / experiential contract** for any human-facing surface this run will ship
(web, mobile, desktop, TUI, docs UI) into `.koi/run/DESIGN.md`. Context for `plan`, `grill`, `iterate`, and
`next` — not a phase plan, not module API design, and not code generation.

**On demand.** Optional; run zero, one, or many times. Does **not** advance `.koi/run/WORKLOG.md › Next
action`. Prefer sub-agents when available; **inline is allowed and equivalent** — same bar, same files.

Universal: no product-specific MCP, no framework codegen recipes. Atmosphere, tokens, and principles only.

Chat like `references/chat.md`. Write design notes and `DESIGN.md` as **reference** per `references/docs.md`.

## Prerequisites

- Requires `.koi/run/WORKLOG.md` (a real `begin`). If missing, say so and stop — point at `/junji begin`.
  Do **not** scaffold the working folder from this verb.
- Does **not** require `PLAN.md`.

## Inputs

Accept any mix of:

- URLs (sites / apps used as references)
- Local paths (screenshots, existing UI code, design exports on disk)
- Short brief text naming the surface and constraints
- Implicit or explicit use of a **project design doc** (commonly repo-root `DESIGN.md`) when it exists

If the user passes **no** references and there is **no** project design doc → ask for at least one
reference **or** confirm a greenfield direction before spinning research sub-agents.

When `plan` or `iterate` invokes this method because the work is human-facing and `.koi/run/DESIGN.md` is
missing, treat the source doc + any named references as the inputs — no separate confirm if references are
already clear.

## Protocol

1. **Discover project design.** Look for a durable project/root `DESIGN.md` (or the repo's named visual
   system doc). If found, it is the **parent** system: the run file will cite and inherit it. **Never
   overwrite** the project design doc from this verb.

2. **Ensure `.koi/run/designs/`.** Create the folder on first use. Do not create it in `begin`.

3. **Research — capture references.** For each reference (and for the project design doc if present), write
   one note from `templates/design-note.template.md` → `.koi/run/designs/NN-<slug>.md` (`NN` = next
   zero-padded sequence; `<slug>` from the source). Prefer a **sub-agent per reference** (or one for the
   project doc) when the host can spawn them; parallel when researching several at once, else serialize.
   Capture observable patterns only — atmosphere, color, type, layout, component feel, motion stance —
   with citations. Do not invent load-bearing product decisions here.

4. **Analyse — diverge, then recommend.** From the notes (and project design parent), propose **2–3
   divergent directions** for *this run*, then a **recommended** direction with rationale (fit to brief,
   parent system, and references). If the direction is soft, run a **design grill** — follow
   **`verbs/grill.md`** frontier rounds scoped to unsettled *visual / experiential* decisions before
   consolidating. Standalone `/junji grill` still requires `PLAN.md`; this in-verb grill does not.

5. **Consolidate — write the binding contract.**
   - Write or update `.koi/run/DESIGN.md` from `templates/DESIGN.template.md`: Atmosphere · Color (with
     hex) · Typography · Layout principles · Component feel · Motion stance · Do/Don't · Sources.
   - Name one aesthetic direction; put anti-generic / anti-template rules under Do/Don't.
   - Under Sources: cite every reference note and link the project design doc when present. Record only
     **this-run deltas** relative to the parent when a parent exists.
   - Fill or update `.koi/run/CONTEXT.md › Design contract`: path to `.koi/run/DESIGN.md` plus one line
     that human-facing surfaces in this run must obey that file. Create the section if missing.

6. **Stop.** First line: `Next action:` whatever WORKLOG already says (this verb does not move it). Then
   the paths written. Do not start `plan` unless the user asked (or `plan` invoked this mid-flight and
   should resume).

## Rules

- Finding *observable patterns* is research; *visual decisions* settle in analyse/grill; the *binding
  contract* is `DESIGN.md`.
- A missing `designs/` or `DESIGN.md` is normal until first use — `plan`/`grill`/`iterate`/`next` skip
  without error unless `plan` or `iterate` has determined the work is human-facing and design is required
  (then activate this verb).
- Visual decisions crystallize into `.koi/run/DESIGN.md` (+ CONTEXT Design contract). Put them in
  `PLAN.md › Key decisions` / Locked decisions **only** when they are also product/strategy locks.
- Grilling's **"design tree"** means decision topology — not this verb and not `DESIGN.md`.
- `consolidate` removes these artifacts with the rest of `.koi/run/`.
