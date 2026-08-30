# Verb: `plan` — turn the source into PLAN.md and define the bar

The thinking verb. Takes a source doc or rough idea and produces the strategy after a reasoning + grilling
pass. **Load-bearing decisions happen here.** Writes `.koi/run/PLAN.md` and fills `.koi/run/CONTEXT.md`.

Chat like `references/chat.md`. Write `PLAN.md` as **explanation** and `CONTEXT.md` as **reference**
(fact-only locks) per `references/docs.md`.

1. **Gather the source.** Read the RFC/ADR/PRD/idea the user points at; skim the target codebase enough to
   name what's changing and what it depends on. If `.koi/run/researches/` exists, **read every research
   note** — treat cited findings as factual context for the reasoning that follows (missing folder: skip).
   If `.koi/run/DESIGN.md` exists, **read it** — treat it as the binding visual / experiential contract for
   any human-facing surface (missing file: skip unless step 1b applies).
1b. **Activate design when needed.** If the work clearly includes a human-facing surface (web, mobile,
   desktop, TUI, docs UI) **and** `.koi/run/DESIGN.md` is missing, follow **`verbs/design.md`** now (or
   instruct the user to `/junji design …` with references) **before** locking surface-related decisions.
   Pure backend / library / non-UI work: skip entirely.
2. **Reason.** Work out the approach: major moving parts, how the new thing plugs in, what stays out. Form a
   position *before* grilling it.
3. **Grill.** Follow **`verbs/grill.md`** (same method as the standalone `grill` verb — frontier rounds).
   Output: **locked decisions** plus a sharpened **`.koi/run/CONTEXT.md › Language`** glossary.
4. **Define the verification bar (load-bearing).** Objective, automatable gate that proves a phase correct
   (see CONTEXT template › Verification bar). Commands that exit 0 — never a judgment call. Wire the
   project's real stack gates (fmt/lint/typecheck/tests); do not invent a bespoke growing assertion script.
   Record the bar in two synced places at step 7: prose in
   `.koi/run/CONTEXT.md › Verification bar`, and atomic scripts under `.koi/sensors/` — **only if
   that folder has no `*.sh`**; if scripts exist, mirror them into CONTEXT prose (no silent overwrite).
5. **Pin the deliverable spec model.** Decide what `consolidate` will produce. Detect host convention
   (`specs/`, `docs/`, `rfcs/`, `adr/`, authoring skills). Propose to the user; if none, narrative default.
   Record in `.koi/run/CONTEXT.md › Deliverable spec model` **as data** — section outline inlined, native
   location, filename convention — so headless `consolidate` is deterministic.
6. **Write `.koi/run/PLAN.md`** from `templates/PLAN.template.md` as **explanation**: problem/request,
   chosen approach, reasoning & alternatives, key decisions **with rationale**, success criteria. Do not
   put execution recipes here.
7. **Promote into `.koi/run/CONTEXT.md`, and materialize sensors.** Fill the skeleton `begin` left:
   orientation, **Language** (canonicalize begin's candidates — pick terms, `_Avoid_` aliases, resolve
   conflicts), locked decisions (**fact-only** — the decision, not why), verification bar, file map,
   deliverable spec model, standing overrides, code style. **Keep `CONTEXT.md › Skills`** from Skill
   scout unless grilling settled a different Must / role assignment (then edit Skills to match the
   lock). CONTEXT must be self-sufficient for execution.
   Then, **if `.koi/sensors/` has no `*.sh`**, create the folder and write one atomic script per bar
   concern from `templates/sensors/sensor.template.sh` (filename = concern, e.g. `cargo-test.sh`). **If
   scripts exist**, derive CONTEXT › Verification bar from them — do not overwrite. **CONTEXT ›
   Verification bar and `.koi/sensors/*.sh` stay in lockstep.** Prefer the yokai wire-sensors skill /
   site docs examples for stack-specific atomics. Never scaffold a monolithic multi-concern script.
8. **Advance the pointer & stop.** Set `.koi/run/BACKLOG.md › Next action` to `/junji refine`. First line:
   `Next action: /junji refine`. Then the bar, and whether sensors were written or mirrored. **Do not
   decompose into phases — that's `refine`.**
