# Verb: `begin` — scaffold the working folder + survey the repo

Lay down the working folder so the planning verbs have somewhere to write, then **survey the repo** for
*observable* facts. **`begin` makes no load-bearing decisions** — it does not read the source doc, choose
the approach, set the verification bar, or lock any decision (that is `plan`). It gathers facts; it does
not decide. **Idempotent**: safe whether `.koi/run/` is missing, holds an `koi init` stub, or was
already begun.

Chat like `references/chat.md`. Write CONTEXT / BACKLOG / METHOD as their types in `references/docs.md`.

1. **Ensure `.koi/run/`.** Create `.koi/` and `.koi/run/` if absent. A `koi init` stub (a
   `.koi/run/config.yml` plus a `.koi/run/CONTEXT.md` whose body just points back at the skill) is
   expected — `begin` replaces the stub with the real skeleton and leaves `.koi/run/config.yml` alone
   (driver-owned). Never touch existing `.koi/sensors/*.sh`.
2. **Write the skeleton** from `templates/` into `.koi/run/` (never at the repo root or `.koi/` root):
   - `METHOD.template.md` → `.koi/run/METHOD.md` **verbatim** (stable protocol; never edit it).
   - `CONTEXT.template.md` → `.koi/run/CONTEXT.md` as a **skeleton** — keep the section structure.
   - `BACKLOG.template.md` → `.koi/run/BACKLOG.md` with an **empty** phase list and
     `Next action: /junji plan`.
   - Create the empty `.koi/run/phases/` folder.
   (`.koi/run/PLAN.md` is written by `plan`, not here.)
3. **Survey the repo and fill only the *observable* `.koi/run/CONTEXT.md` sections** — facts you can read
   off the codebase without choosing a strategy. Leave every `<…>` that encodes a *decision* for `plan`:
   - **What this is** — one-line orientation (name, language, what the repo appears to do).
   - **Language** — raw candidate terms from the code (core entities, types, recurring names), **marked as
     guesses**. Don't canonicalize — that is grilling's job (`plan`/`grill`).
   - **File map** — source dirs/files that exist and obvious boundaries; mark guesses.
   - **Toolchain** — detected build / test / lint commands (raw material for `plan` — do *not* set the bar).
   - **Deliverable spec model** — detect host convention: scan `specs/`, `docs/adr/`, `rfcs/`, note any
     authoring skill (`specification`, `rfc-writer`, `prd-writer`). Record what you **found**; `plan` pins it.
   - **Skills (Skill scout).** Facts only — copy what the repo already says; do not invent Must rows.
     1. **Catalog.** Walk `.claude/skills/`, `.cursor/skills/`, `.agents/skills/`, `skills/` for
        `SKILL.md`. Skip folders named `junji` or `yokai`. Record repo-root-relative path, YAML `name`,
        one line from `description`.
     2. **Must.** Read project docs that exist: `AGENTS.md`, `CLAUDE.md`, `DESIGN.md`, `PRODUCT.md`,
        `.cursor/rules` (and `*.mdc` under that folder). Extract skill names the docs tell agents to
        follow, plus any *when* clause as written. Resolve each name to a catalog path (folder or YAML
        name, case-insensitive). Unresolved names: keep the name, `path: unresolved`, mark **guess**.
     3. **Roles.** Map as the docs state. If they only imply the work, guess and mark **guess**:
        implementation / "when writing code" → `next` + `coder`; review / critique of diffs → `judge`;
        visual / UI / frontend design → `design`; commit / seal hygiene → `seal`; planning the phase
        file → `plan`. Do not assign triage/repair unless a doc names a recovery skill. Do not bind
        to phase numbers (the list does not exist yet).
     4. **Available.** Catalog entries not in Must. Coder/judge/seal will not load these.
     5. Write `CONTEXT.md › Skills` (Must, Available, By role). Empty Must / none-per-role is normal.
   Leave **verification bar**, **locked decisions**, **scope**, and **standing overrides** empty.
   Do **not** leave Skills as the template placeholders once scout has run.
4. **Stop.** First line: `Next action: /junji plan`. Then what you scaffolded and surveyed. **Decide nothing.**
