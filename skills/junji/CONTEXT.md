# junji method — context

Domain glossary for the **junji method** — the project-agnostic skill that teaches a coding agent to
drive a long, decomposable project across disposable context windows from an on-disk working folder. The
method is markdown and discipline only; everything project-specific lives under `.mugen/` (project home +
working folder), never in the skill. The method rests on one idea: *the filesystem is the durable memory,
the context window is a disposable cache.*

> This is the **method** context. The runtime **driver**'s vocabulary lives in
> [`crates/yokai/CONTEXT.md`](../../crates/yokai/CONTEXT.md); the implementation harnesses' in
> [`crates/oni/CONTEXT.md`](../../crates/oni/CONTEXT.md) and
> [`crates/tengu/CONTEXT.md`](../../crates/tengu/CONTEXT.md).
> The map is [`CONTEXT-MAP.md`](../../CONTEXT-MAP.md).

## Language

### The folder and the windows

**Project home**:
The `.mugen/` directory at the repo root — durable repo infrastructure that survives `consolidate`
(framework ADR-0004). Holds `gate.sh`, optional `sandbox.yml` / `sandbox-setup.sh`. One junji project
per repo.
_Avoid_: working folder (that is `.mugen/run/`), workspace, project dir

**Working folder**:
The `.mugen/run/` subtree the method maintains for one effort — git-committed volatile scaffolding
(plans, decisions, position, driver run prefs). `consolidate` removes only this subtree
(`git rm -r .mugen/run/`). The deliverable does not live here.
_Avoid_: project home, workspace, scratch dir

**Window**:
One agent session working on the project — deliberately disposable: it can be thrown away and rebuilt by
re-reading the working folder. An autonomous driver spawns a fresh window per phase.
_Avoid_: session (an ACP concept in the driver), run, context

### The six verbs

**Verb**:
One of the method's six dispatchable commands, parsed as the first argument to `/junji`. The pipeline is
`begin → plan → refine → next … → consolidate`, with `grill` available on demand at any point.
_Avoid_: command, subcommand, action

**begin**:
The verb that scaffolds the working folder and surveys the repo for *observable* facts (candidate terms,
file map, toolchain). Makes no load-bearing decisions and is idempotent.
_Avoid_: init (the driver's CLI wizard, a different thing), setup

**plan**:
The thinking verb: turns a source doc into `PLAN.md` after a reason + grill pass, defines the verification
bar, scaffolds `gate.sh` once when absent (durable gate is then repo-owned), and promotes locked decisions
and the glossary into a managed project's `CONTEXT.md`. Where the load-bearing decisions are made.
_Avoid_: design, spec

**grill**:
An extra standalone grilling pass, on demand, to sharpen a soft plan or fuzzy terminology. Requires
`PLAN.md`, and does not advance the Next-action pointer.
_Avoid_: review, interrogate, critique

**refine**:
The verb that decomposes `PLAN.md` into the ordered phase list, and on later runs reshapes it (split /
merge / reorder / re-size). Markdown only — it writes no code.
_Avoid_: decompose (only its first mode), breakdown

**next**:
The verb that runs ONE full phase end to end — load → research → write phase plan → implement → verify →
compact → commit — then stops. The per-phase loop a human or an autonomous driver calls repeatedly.
_Avoid_: run (the driver's CLI subcommand), execute-all, step

**consolidate**:
The final verb: collapses the working folder into one repo-native deliverable named for what was
delivered, then removes `.mugen/run/` in a single commit. Project-home infrastructure (`gate.sh`,
sandbox) survives. Destructive for the run; git history is the archive.
_Avoid_: finalize, archive, cleanup

### The documents in the working folder

**Source doc**:
The input to `plan` — the RFC / ADR / PRD / rough idea the user points at, which `plan` turns into
`PLAN.md`.
_Avoid_: brief, requirements, ticket

**PLAN.md**:
The strategy document: problem, chosen approach, reasoning, key decisions *with rationale*, success
criteria. Written for a human; the north-star. `CONTEXT.md` wins for execution, PLAN wins for rationale.
_Avoid_: spec, design doc, roadmap

**CONTEXT.md** (of a managed project):
The stable execution contract inside a managed project's working folder — orientation, locked decisions
(fact-form), verification bar, file map, deliverable spec model, standing overrides. A `next` window reads
this and never needs `PLAN.md`. Not this repo's own root `CONTEXT.md`. Verification-bar prose mirrors the
durable `gate.sh` when one already exists.
_Avoid_: spec, plan, config

**HOW-WE-WORK.md**:
The stable per-phase protocol a fresh window follows for "do the next task" — copied verbatim by `begin`
and never edited afterward.
_Avoid_: readme, guide, process doc

**Worklog** (`WORKLOG.md`):
The one living file: the Next-action pointer, the ordered phase list with status markers, and
carry-forward decisions. Compacted by `next` every phase.
_Avoid_: backlog, todo, log

**Next action** (pointer):
The line at the top of `WORKLOG.md` naming the verb a fresh or headless window runs next — the on-disk
source of truth for "what's next". Advances `begin → plan → refine → next … → consolidate`.
_Avoid_: cursor, current step, status

**gate.sh**:
The verification bar in executable form (`exit 0 ⇒ pass`) at `.mugen/gate.sh` in the project home —
repo-owned infrastructure. `plan` scaffolds it once when absent; later projects adopt it (CONTEXT
verification bar mirrors the gate). Only *run* by `next` and the driver. Survives `consolidate`.
_Avoid_: test script, CI script, check

### Phases and their contract

**Phase**:
One coherent, independently-verifiable unit of work in the phase list — the unit `refine` produces and
`next` runs. (Same meaning the driver uses.)
_Avoid_: task, step, ticket, milestone

**Phase plan** (`.mugen/run/phases/phase-NN-<slug>.md`):
The per-phase contract `next` writes before implementing — goal & scope, an Explicitly-out list, approach,
tests/gate, and an Outcome section added on completion. `phases/` under the working folder is an
append-only build log.
_Avoid_: task file, subplan, spec

**Explicitly out**:
The phase plan's scope-guard list of what a phase deliberately does *not* do — what stops scope creep.
_Avoid_: non-goals, exclusions, out-of-scope (say "Explicitly out")

**Outcome**:
The paragraph `next` appends to a phase plan on completion — what shipped, key findings, gate result —
self-contained so the next window needs nothing else.
_Avoid_: result, summary, conclusion

**Gated phase (🔒)**:
A phase flagged `🔒` that must not auto-run — destructive, irreversible, or needing a human decision.
`next` stops before one unless the run was pre-authorized. Status markers: `⬜ pending · 🟡 in progress ·
✅ done (compacted)`.
_Avoid_: blocked, locked, paused

### Correctness and decisions

**Verification bar**:
The objective, automatable gate that proves a phase correct — commands that exit 0, never a judgment call.
Runnable form is durable `.mugen/gate.sh` (source of truth); prose in `CONTEXT.md › Verification bar`
mirrors it.
_Avoid_: acceptance criteria, definition of done, tests

**Correctness oracle**:
The command at the heart of the verification bar that proves the new output equals the source of truth —
ideally a differential (run old + new, diff) or golden-output check. If none exists, building it becomes
phase 0.
_Avoid_: test, validator, assertion

**Locked decision**:
A settled choice from grilling, recorded terse in `CONTEXT.md › Locked decisions` (its rationale in
`PLAN.md › Key decisions`). Binding on every later window; not to be relitigated.
_Avoid_: assumption, note, ADR (a heavier, repo-level record)

**Standing override**:
A durable user directive that outranks the default protocol (branch, push policy, scope boundaries),
recorded in `CONTEXT.md` and honored verbatim by every window.
_Avoid_: setting, preference, flag

**Carry-forward decisions**:
The `WORKLOG.md` section holding non-obvious facts later phases depend on — environment gotchas, chosen
versions/APIs, architectural asymmetries. The memory a fresh window inherits.
_Avoid_: notes, changelog, history

### Output and process

**Deliverable spec model**:
The recorded-as-data description of what `consolidate` will produce — the section outline, native
location, and filename convention — detected from the host repo's convention by `plan`.
_Avoid_: output format, template, schema

**Deliverable**:
The final repo-native document `consolidate` writes into the repo's spec home (`specs/`, `docs/adr/`,
`rfcs/`), named for what was delivered — never `SPECIFICATION.md`. Distinct from the working folder's
`phases/` build log.
_Avoid_: spec (overloaded — see below), output, artifact

**Grilling**:
Junji's relentless one-question-at-a-time interview (`references/grilling.md`) that sharpens the plan *and
builds the domain model as it goes*, writing terms to `CONTEXT.md › Language` and facts to Locked
decisions immediately. The engine of `plan` step 3 and the `grill` verb.
_Avoid_: review, Q&A, interrogation

**Autonomous driver**:
A thin external supervisor that loops `next` unattended — spawning a fresh window per phase and verifying
the on-disk contract — only after a human has run `begin → plan → refine`. Carries no work-intelligence.
The yokai driver is one implementation (see [`crates/yokai/CONTEXT.md`](../../crates/yokai/CONTEXT.md)).
_Avoid_: runner, orchestrator, bot

## Flagged ambiguities

- **"CONTEXT.md"** — four referents in this repo: *this* method glossary, a *managed project's* execution
  contract inside its `.mugen/`, and the oni and tengu crate glossaries. Always say which.
- **"compact"** — two different operations, kept apart on purpose. *Context compaction* (`/compact`) trims
  ONE long human session to keep it alive; a fresh window per phase makes it unnecessary. *Worklog
  compaction* trims `WORKLOG.md` so finished phases collapse to one line — a content edit `next` does every
  phase, regardless of context length.
- **"spec"** — three overlapping uses: the *deliverable* (`consolidate`'s output), the *deliverable spec
  model* (its recorded shape), and tengu's *spec* (which, for junji, *is* the phase plan). Name which.
- **"research"** — this is step 2 of `next` (read the exact source files the phase names), not a verb. The
  method has six verbs; there is no standalone `research` verb.
- **"step"** — not a method term, though the `next` protocol is numbered 1–7. The unit is the **phase**;
  under the driver's tengu flow the named sub-units are *acts* and *iterations*. Say which; never "step".
- **"driver"** — the method's *autonomous driver* is the abstract supervisor concept; *the driver* in the
  root `CONTEXT.md` is the Rust application that implements it.

## Example dialogue

**Dev:** I ran `plan` and it wrote `gate.sh`. Can I start coding the first phase?
**Expert:** Not yet — `plan` sets the strategy and the bar, but the phase list doesn't exist until you run
`refine`. `refine` decomposes `PLAN.md` into ordered, independently-verifiable phases; then `next` runs the
first one.
**Dev:** And where does a fresh window look to know what to do?
**Expert:** `CONTEXT.md` and `WORKLOG.md` — never `PLAN.md`. PLAN is the human rationale; CONTEXT is the
execution contract a window obeys, and WORKLOG's Next-action pointer says which verb comes next.
**Dev:** What if the agent says the phase is done but the gate is red?
**Expert:** Then it isn't done. The verification bar decides — `gate.sh` must exit 0. Never weaken the gate
to pass; fix the root cause or halt.
