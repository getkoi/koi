# Verb: `begin` — scaffold the working folder + survey the repo

Lay down the working folder so the planning verbs have somewhere to write, then **survey the repo** for
*observable* facts. **`begin` makes no load-bearing decisions** — it does not read the source doc, choose
the approach, set the verification bar, or lock any decision (that is `plan`). It gathers facts; it does
not decide. **Idempotent**: safe whether `.koi/run/` is missing, holds an `koi init` stub, or was
already begun.

Chat like `references/chat.md`. Write CONTEXT as **reference** per `references/docs.md`. Do not author
METHOD.md or BACKLOG.md — copy them.

1. **Ensure `.koi/run/`.** Create `.koi/` and `.koi/run/` if absent. A `koi init` stub (a
   `.koi/run/config.yml` plus a `.koi/run/CONTEXT.md` whose body just points back at the skill) is
   expected — `begin` replaces the stub with the real skeleton and leaves `.koi/run/config.yml` alone
   (driver-owned). Never touch existing `.koi/sensors/*.sh`.
2. **Copy, do not read, do not rewrite.** From this skill's `templates/` (sibling of `verbs/`), copy
   into `.koi/run/` (never the repo root or `.koi/` root). Use a filesystem copy (`cp`). Do **not**
   Read `METHOD.template.md` or `BACKLOG.template.md` into this context. Do not substitute a project
   name. Do not edit the copies.
   - If `.koi/run/METHOD.md` is absent: `METHOD.template.md` → `.koi/run/METHOD.md`.
   - If `.koi/run/BACKLOG.md` is absent: `BACKLOG.template.md` → `.koi/run/BACKLOG.md`. **Never
     overwrite** a BACKLOG that already exists (it may hold a live phase list). The template is
     begin-ready: `Next action: /junji plan`, empty Tasks.
   - If `.koi/run/CONTEXT.md` is missing, or is the `koi init` stub (title `# junji — not scaffolded
     yet`, or the body says working files have not been written and points at `/junji begin`):
     `CONTEXT.template.md` → `.koi/run/CONTEXT.md`. If CONTEXT is already a real skeleton, do **not**
     recopy it.
   - Create `.koi/run/phases/` if absent.
   (`.koi/run/PLAN.md` is written by `plan`, not here.)
3. **Survey the repo and fill only the *observable* `.koi/run/CONTEXT.md` sections** — facts you can read
   off the codebase without choosing a strategy. Edit CONTEXT in place. Leave every `<…>` that encodes a
   *decision* for `plan`. If this is a re-run of an already-begun CONTEXT, refresh observable sections
   only — do not wipe locked decisions, the verification bar, standing overrides, or Design contract.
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
   On a first fill, leave **verification bar**, **locked decisions**, **scope**, and **standing overrides**
   empty. Do **not** leave Skills as the template placeholders once scout has run.
4. **Stop.** First line: `Next action: /junji plan`. Then what you copied and surveyed. **Decide nothing.**
