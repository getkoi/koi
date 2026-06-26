# Junji Execution Framework

_Running a long, multi-session project across disposable AI context windows — and a proposal to drive it autonomously with a Rust CLI._

This document is a **portable handoff**. It distills the working method we used to port the FastStore
schema compiler to Rust ("sukima") and generalizes it into a reusable framework you can apply to any
long-running, decomposable engineering effort (a port, a migration, a large refactor, a greenfield build).

The sukima specifics are only the **worked example**. The method, the artifacts, the skills, and the
driver are project-agnostic. Read this top-to-bottom in a fresh window and you have everything needed to
rebuild the framework elsewhere.

---

## 1. The problem it solves

A large project does not fit in one AI context window. The naïve approaches both fail:

- **One giant session** → the context fills, gets summarized lossily, and the agent drifts: it forgets
  decisions, re-derives facts, re-litigates settled choices, and scope-creeps across the whole project at
  once.
- **Many ad-hoc sessions** → each starts cold with no shared memory, so quality and direction wobble.

The framework fixes this with one move and a discipline around it.

---

## 2. The central insight

> **The filesystem is the durable memory. The context window is a disposable cache.**

Every decision, every plan, every learned fact, and the current position in the work live in **versioned
markdown files on disk** — never only in the conversation. A context window is then free to be thrown
away and rebuilt at any time, because rehydrating it is just _reading the working folder_.

Two consequences fall out immediately:

1. **Compaction stops being scary.** When the human session is summarized (or a fresh process starts),
   nothing important is lost — it was on disk.
2. **The work is trivially parallel-in-time and automatable.** If a fresh process loses nothing, then a
   _machine_ can spawn a fresh process per unit of work. That is the whole basis for the autonomous driver
   in §9.

A sharp corollary that matters enormously for the autonomous design — there are **two different things
people call "compaction," and only one of them is still needed**:

| Sense | What it is | Who does it | Still needed when automated? |
|---|---|---|---|
| **Context compaction** | `/compact` — shrinking the conversation so one long session survives | The human, mid-session | **No.** A fresh process per phase is already a clean context. The driver replaces this with a `spawn`, not a compaction. |
| **Worklog compaction** | Trimming the _living plan doc_ — finished phases collapse to a one-line summary, durable facts move to "carry-forward" | A skill, at end of each phase | **Yes.** This is a content operation on disk, independent of context length. It keeps the doc small so the next window loads fast and reads cleanly. |

Conflating these two is the most common confusion. Keep them separate.

---

## 3. The working folder

One folder per repo drives everything, at the fixed path `.junji/` (sukima, an earlier project, predated
this convention and used `.junji/sukima/`):

```
.junji/
  CONTEXT.md         # STABLE   — what/why, locked decisions, architecture, the parity/verification bar, file map
  HOW-WE-WORK.md     # STABLE   — the operating protocol a fresh window follows on "do the next task"
  WORKLOG.md         # LIVING   — phase list + status + "Carry-forward decisions"; compacted as phases complete
  phases/            # APPEND   — one plan per phase, written when the phase starts (phase-00-*.md, phase-01-*.md…)
  <GATE artifacts>   # e.g. PARITY.md, BENCH.md — project-specific verification docs
```

> `.junji/` is **git-committed durable memory**, not scratch space — hidden to keep build scaffolding out
> of the way; one junji project per repo. At the end, `consolidate` materializes the deliverable into the
> repo's native `specs/`/`docs/adr/` home and removes the `.junji/` folder.
> See [ADR-0002](adr/0002-single-working-folder.md) (supersedes [0001](adr/0001-working-folder-location.md)).

The split by **change-rate** is deliberate and is what keeps the system stable:

- **`CONTEXT.md` — stable.** Written once at bootstrap, edited only when a _locked decision_ genuinely
  changes (rare). Holds: what the thing is and why; the locked decisions (architecture, dependencies,
  scope boundaries); the **verification bar** (see §6); the file map (what to port _from_, what to mirror,
  what stays untouched). A fresh window reads this first to absorb the entire frame.

- **`HOW-WE-WORK.md` — stable.** The protocol in §4, verbatim, plus project rules (commit conventions,
  branch, "definition of done"). This is what lets a _bare_ instruction like "do the next task" produce
  correct behavior in a brand-new window — the window reads it and knows exactly what to do.

- **`WORKLOG.md` — living, and the heart of the system.** A status-marked phase list plus a
  **"Carry-forward decisions"** section. This single file answers "where are we?" and "what did we learn
  that the next phase needs?" It is **compacted** continuously: finished phases shrink to one line; the
  _next_ phase stays detailed. (See §7 for what carry-forward holds.)

- **`phases/` — append-only.** Each phase gets its own plan (§5), written when it starts and given an
  **Outcome** section when it finishes. These are the deep record; the worklog is the index over them.

### Status vocabulary (used in WORKLOG.md)

`⬜ pending · 🟡 in progress · ✅ done (compacted)`. Add a machine-readable flag for phases that must not
auto-run: e.g. a `gated: true` marker or a `🔒` glyph on destructive/irreversible terminal phases (in
sukima, the final "delete the old compiler" phase was user-gated — the driver must refuse to start it
without a human).

---

## 4. The operating protocol ("do the next task")

This is the entire per-phase loop. A fresh window, told only "do the next task," executes it by reading
`HOW-WE-WORK.md`. **One phase per execution — never start the next.**

1. **Load state.** Read `CONTEXT.md`, `WORKLOG.md` (status + carry-forward), and the chosen phase's plan
   if it exists. Find the first `⬜ pending` phase. If it is `gated`, stop and ask the human.
2. **Research.** Read the _exact_ source files named in the phase. Study idiomatic patterns for the slice
   (for sukima: OXC/serde/napi via context7). The bar is "faithful to current behavior **and** idiomatic,
   clean, lint-passing." Cheap research here prevents expensive rework.
3. **Write the phase plan.** Create `phases/phase-NN-<slug>.md` from the template (§5). This forces an
   explicit scope contract _before_ touching code.
4. **Implement.** On the project's fixed branch, scoped strictly to this phase. Resist the adjacent
   improvement — note it as a follow-up instead.
5. **Verify.** Run the full gate (§6): language gates + the project's parity/correctness gate + repo gates
   (lint/test/typecheck), all green. No weakening of gates to pass.
6. **Compact the worklog.** Mark the phase `✅` with a 1–2 line summary; move any decision or discovered
   fact later phases depend on into **"Carry-forward decisions"**; trim the finished phase, keep the next
   one detailed. Add an **Outcome** section to the phase plan.
7. **Commit.** Conventional commit, honoring standing overrides (sukima's was "commit locally, never
   push"). Open/update a PR if that's the project's flow.

That's it. The discipline is in the boundaries: one phase, objective verification, everything important
written to disk before the window ends.

---

## 5. The phase-plan template

Every `phases/phase-NN-<slug>.md` follows one shape. It is a _contract_, not prose:

```markdown
# Phase NN — <title>
Status: ⬜ pending | 🟡 in progress | ✅ done (<date>)

## Outcome          (filled in on completion — 1 paragraph: what shipped, key findings, gate results)

## Goal & scope     (in scope / EXPLICITLY OUT — the "out" list is what prevents scope creep)

## Port from        (exact source files + line refs to read and mirror)

## Approach         (key types, the AST/string or module boundary for this slice, idioms, deps)

## Risks & mitigations

## Tests & parity gate   (which verification tiers/fixtures prove this phase)

## Acceptance checklist   (boxes that map 1:1 to the verification gate)
```

The **"Explicitly out"** and the **Acceptance checklist** are the two highest-leverage sections. The
former keeps one phase from becoming three. The latter makes "done" objective and is what the driver (or a
human) checks.

---

## 6. The verification gate — objective "done"

"Done" must be a command that exits 0, never a judgment call. This is what lets the work run unattended.
For sukima the gate was layered:

- **Language gates:** `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`.
- **The project-specific correctness gate — the crown jewel:** a **parity harness**
  (`pnpm --filter @vtex/sukima parity`) that ran _both_ the old and new implementations on identical
  inputs and diffed the outputs under **tiered equivalence** (T0 byte-identical for `.css`; T1
  normalized-AST-identical for `.tsx`/`.ts` to cancel formatter noise). It exits non-zero on any drift,
  and we proved it _catches_ injected drift. **Every long project needs its own version of this** — an
  automatable oracle that answers "is the new thing equivalent to the truth?" Design it early; it is what
  makes autonomy safe.
- **Repo gates:** `pnpm lint`, `pnpm test`, `pnpm typecheck` all exit 0.
- **Commit hygiene:** conventional-commit format (enforced by commitlint/husky).

Generalize: pick (a) the formatter/linter for your language, (b) **a differential or golden-output oracle
that proves correctness without a human reading diffs**, and (c) the repo's existing CI gates. The phase's
Acceptance checklist is just these, instantiated.

---

## 7. Carry-forward — the cross-window memory

The "Carry-forward decisions" block in `WORKLOG.md` is how a fact learned in phase 2 reaches the window
running phase 9. Without it, every new window relearns the same painful lessons. It holds exactly the
non-obvious things the code and git history don't already tell you:

- **Environment gotchas** that cost real time to discover. Real sukima examples: the default `node` was a
  Rosetta x64 v12, so the right Node 22 `bin` had to be prepended to `PATH` or arch detection broke;
  commitlint required a lowercase subject; `git checkout -- '[slug]/…'` silently matched nothing because
  `[slug]` is a glob (use the `:(literal)` pathspec prefix); `/usr/bin/time -l` writes peak-RSS to
  **stderr**, so `execFileSync` (stdout-only) loses it — use `spawnSync`.
- **Architectural facts discovered mid-flight.** E.g. "the TS incremental compiler needs _lazy_ page
  handles; the napi addon needs _eager_ materialized JSON across the boundary" — a non-obvious asymmetry
  that two later phases depended on.
- **Chosen versions / crates / API quirks** (the OXC pin; that there is no `oxc_formatter`, so
  `normalize_tsx` is the house formatter).
- **Standing overrides** (see §8).

**Tuning note for the autonomous variant (§9):** when a human is in the loop, carry-forward can be _lean_
— the human fills gaps live. When a machine drives it, the human is _absent_, so the carry-forward (and
each phase's **Outcome**) should be **fatter and more self-contained** — it is the _only_ thing the next
window inherits. The user's instinct here ("the carry-over becomes a more detailed document") is exactly
right: dial carry-forward verbosity up for autonomy.

---

## 8. Handling change, standing overrides, and guardrails

Long projects change shape. The framework absorbs this without losing the plot:

- **Goal reframes.** When the end-goal changed (sukima: "keep _both_ compilers runnable for comparison"
  instead of "delete the old one"), we (a) edited the locked decision in `CONTEXT.md`, (b) renumbered/
  re-scoped affected phases in `WORKLOG.md`, and (c) recorded the new directive as a **standing override**.
  Because the change landed _on disk_, every subsequent window obeyed it automatically.
- **Standing overrides** are durable user directives that outrank the default protocol — e.g. "commit but
  keep everything local, never push." Record them verbatim in `CONTEXT.md`/`WORKLOG.md` and in persistent
  memory so no window violates them.
- **Guardrails on irreversible steps.** The terminal, destructive phase (deleting the old implementation,
  flipping a default) is flagged `gated` and **must not auto-run**. The driver halts and asks; a human says
  go. Encode this as data (the `gated` flag) so it's enforced mechanically, not by hope.
- **Honest reporting.** A non-negotiable cultural rule that protects the whole effort: report what the
  gate actually says. If a metric is misleading (we hit this comparing peak-RSS of a Node process vs. a
  native binary — not comparable), say so and frame it correctly rather than shipping a flattering-but-
  wrong number. An autonomous loop amplifies whatever culture you encode — encode candor.

### Bootstrapping memory (the "ignition")

For a bare "do the next task" to work in a _brand-new_ window, the window must know to read
`HOW-WE-WORK.md`. Two mechanisms:

1. **Persistent agent memory** (what we used): a one-line memory entry — _"<project>: junji port; 'do the
   next task' → follow .junji/HOW-WE-WORK.md"_ — so any session self-orients.
2. **Driver-injected** (portable, for §9): the CLI passes the protocol explicitly, e.g. prompt =
   _"Read .junji/HOW-WE-WORK.md and do the next task,"_ or `--append-system-prompt` pointing at
   it. This works without relying on the memory feature and is the robust choice for automation.

---

## 9. The autonomous driver — a Rust CLI

The human did exactly two manual things each cycle: **(a)** typed "do the next task" and **(b)** ran
`/compact` then continued. Per §2, **(b) disappears entirely under automation** (a fresh process _is_ a
fresh context — no context-compaction needed; worklog-compaction is already done by the phase skill). So
the CLI only has to replace **(a)**: spawn a fresh Claude Code run per phase, verify the invariant held,
and loop until the worklog has no pending phases.

The CLI is a **thin supervisor**. It contains _no intelligence about the work_ — all reasoning stays in
Claude. Its entire job is: read state from artifacts, spawn, verify the contract, decide
continue/stop/halt.

### 9.1 Claude Code headless surface (what you spawn)

There is no official Rust SDK, so the CLI **shells out to the `claude` binary** in print mode. The surface
you rely on (verify against your installed version):

- `claude -p "<prompt>"` (a.k.a. `--print`) — non-interactive; runs to completion and exits.
- `--output-format json` — prints one JSON object with, among other fields, `result` (final text),
  `is_error`, `session_id`, `total_cost_usd`, `num_turns`, `duration_ms`. (`stream-json` if you want live
  events to tee to a log.)
- **No `--resume`/`--continue`.** Omitting them is the point: each phase is a _fresh_ context window. State
  transfer happens through the working folder, not the conversation.
- `--max-turns N` — a runaway backstop per phase.
- Permissioning for unattended runs: pre-grant the gate tools in `settings.json`
  (`--allowedTools`/project settings for `cargo`, `pnpm`, `git commit`, file edits) and use
  `--permission-mode acceptEdits`. Reserve `--dangerously-skip-permissions` for a sandbox/worktree only.
- Non-zero process exit ⇒ the run errored.

### 9.2 The supervisor loop

```rust
// Thin supervisor. All work-intelligence lives in Claude; this only enforces the contract.
fn run(dir: &Path) -> Result<Outcome> {
    let mut stalls = 0;
    loop {
        let worklog = Worklog::parse(dir.join("WORKLOG.md"))?;
        let Some(next) = worklog.first_pending() else {
            break;                                   // no ⬜ phases left → project complete
        };
        if next.gated {                              // irreversible/terminal phase
            return Ok(Outcome::Halt(format!("phase {} is user-gated; needs a human", next.id)));
        }

        let head_before = git_head(dir)?;
        // FRESH context window. State comes from the working folder, not a resumed session.
        let session = spawn_claude(dir,
            "Read .junji/HOW-WE-WORK.md and do the next task")?;
        log_run(&session);                           // session_id, cost, turns → run ledger (observability)

        if session.is_error {
            return Ok(Outcome::Halt(format!("session error: {}", session.result)));
        }

        // Trust, but verify: confirm the per-phase invariant actually held on disk.
        let after = Worklog::parse(dir.join("WORKLOG.md"))?;
        let advanced = after.is_done(next.id);
        if !advanced {
            stalls += 1;
            if stalls >= 2 {                         // liveness guard — don't burn tokens on a stuck phase
                return Ok(Outcome::Halt(format!("phase {} made no progress in 2 runs", next.id)));
            }
            continue;                                // one retry in a fresh window, then halt
        }
        stalls = 0;
        if git_head(dir)? == head_before {
            return Ok(Outcome::Halt("phase marked done but produced no commit".into()));
        }
        if !gates_green(dir)? {                      // re-run lint/test/typecheck as an external backstop
            return Ok(Outcome::Halt("verification gate is red after the phase".into()));
        }
    }

    // Terminal: collapse the working folder into the single deliverable spec (§11).
    spawn_claude(dir, "/junji consolidate")?;
    Ok(Outcome::Complete)
}

fn spawn_claude(dir: &Path, prompt: &str) -> Result<Session> {
    let out = std::process::Command::new("claude")
        .current_dir(dir)
        .args(["-p", prompt,
               "--output-format", "json",
               "--max-turns", "300",
               "--permission-mode", "acceptEdits"])
        .output()?;
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or(serde_json::Value::Null);
    Ok(Session {
        is_error:   v["is_error"].as_bool().unwrap_or(!out.status.success()),
        result:     v["result"].as_str().unwrap_or_default().to_owned(),
        session_id: v["session_id"].as_str().unwrap_or_default().to_owned(),
    })
}
```

### 9.3 Stop / halt conditions (the safety envelope)

- **Complete:** no `⬜` phases remain → run the consolidation step, exit 0.
- **Halt for human (not failure):** the next phase is `gated`.
- **Halt on broken contract:** phase didn't mark itself done; or marked done with no commit; or the
  external gate re-run is red. These mean the on-disk invariant was violated — never paper over it.
- **Liveness guard:** if two consecutive fresh windows fail to advance the _same_ phase, halt. Prevents an
  infinite, expensive respawn on a phase that's genuinely stuck.
- **Budget guard (optional):** sum `total_cost_usd` from the run ledger; halt past a ceiling.

### 9.4 Why this is safe

The supervisor never decides _what the code should be_ — it only checks that **the same objective gate a
human would check** passed, on disk, with a commit. The differential oracle (§6) is doing the real
quality assurance; the CLI just refuses to advance until it's green. Run on a dedicated branch (commits
local, mirroring the standing override); optionally a git worktree per run for isolation. Keep a **run
ledger** (one line per phase: phase id, session_id, turns, cost, gate result) so a human can audit the
whole unattended run afterward.

---

## 10. The skills (the framework's moving parts)

The framework = **the working-folder convention + a small set of skills + the driver**. Each lifecycle
step is a skill with a crisp input/output contract. There's a deliberate choice between a _monolithic_
per-phase skill (what we effectively ran) and _granular_ skills (more control). Recommended: monolithic
for the per-phase loop, granular for the one-off bookends.

| Skill | When | Input | Output |
|---|---|---|---|
| **`plan-bootstrap`** (with grill) | Once, at project start | A source doc (RFC/ADR/PRD/idea) + the target codebase | The working folder: `CONTEXT.md` (incl. the **deliverable spec model**), `HOW-WE-WORK.md`, `WORKLOG.md` with an initial phase list, empty `phases/`. Runs a **grilling pass** (challenge scope against the domain model, sharpen terminology, surface locked decisions) before writing. |
| **`phase-split` / `refine`** | Whenever the plan needs reshaping | `WORKLOG.md` + `CONTEXT.md` | Re-sized/ordered phase list (split/merge, dependency order) — _markdown only_, no code. |
| **`next-task`** (the monolith) | Every phase | The working folder | Executes the full §4 protocol: research → phase plan → implement → verify → **compact worklog** → commit. **This is what the driver calls in a loop.** |
| **`consolidate`** (terminal) | Once, at project end | All `phases/phase-*.md` + `CONTEXT.md` (incl. the **Deliverable spec model**) | The working folder collapsed into **one repo-native spec file**, named for what was delivered; scaffolding removed (§11). |

If you prefer granular skills, decompose `next-task` into `phase-plan`, `implement`, `carry-forward`,
`compact` — but note that in the autonomous model **"start a new instance" is the _driver's_ job (a
`spawn`), not a skill.** A "compact-and-new-instance" skill conflates the two senses of compaction from
§2; keep the worklog-compaction in `compact` and let the process boundary handle the context reset.

To build these, use this repo's **`write-a-skill`** skill — it scaffolds the `SKILL.md` format and
conventions. The grilling behavior in `plan-bootstrap` is the existing **`grill-with-docs`** skill;
`refine` mirrors the existing **`epic refine`** verb (split/merge/order in markdown only). You're largely
composing patterns that already exist in this repo.

---

## 11. The terminal consolidation step

The end-goal artifact: once the work is done, **collapse the whole working folder into one readable
specification, written in the repo's own spec model.** `phases/` is an _execution_ record — full of
per-phase risks, scaffolding notes, and acceptance boxes that mattered _while building_ but are noise to a
_reader_.

**Pick the spec model at bootstrap, not at the end.** "Follow the repo's spec convention" is
non-deterministic if it's only a pointer — a fresh, headless `consolidate` run may not have the relevant
authoring skill loaded. So bootstrap detects the host repo's native format (existing docs under
`specs/`/`docs/`/`rfcs/`/`adr/`, or an authoring skill like `specification`/`rfc-writer`/`prd-writer`) and
records it in `CONTEXT.md › Deliverable spec model` **as data**: the section outline inlined, plus the
native location and filename convention. Consolidate obeys that inlined outline verbatim.

The `consolidate` skill reads every phase **Outcome** + the carry-forward decisions + `CONTEXT.md`, and
renders **one file in the recorded spec model** that:

- Leads with **what the system is** and the **locked decisions** (lifted from CONTEXT, now settled facts).
- Narrates the build as a **concise phase-by-phase story** — what each phase delivered and the key
  findings — **dropping** risks-that-didn't-fire, scaffolding, and acceptance checklists.
- Folds the **carry-forward decisions** into a clean "design notes / gotchas" section.
- Reads like documentation for someone who arrives _after_ the project, not a build log.

It lands at the model's native home (or `specs/` if the repo has none), **named for what was delivered**
— never `SPECIFICATION.md`. Then it **collapses the working folder**: `git add` the new spec, `git rm -r`
the `.junji/` folder (CONTEXT, HOW-WE-WORK, WORKLOG, phases), one commit. The build log isn't
kept in the working tree — **git history is the archaeology.** The single spec is the only survivor, and
the artifact everyone else reads.

---

## 12. Bootstrapping a NEW project (checklist)

1. **Write `CONTEXT.md`.** What/why; locked decisions (architecture, deps, scope boundaries); the file map
   (port-from / mirror / leave-alone); and the **deliverable spec model** (the repo's native spec format,
   detected and recorded as an inlined section outline + native location + filename convention). Run a
   grilling pass to harden it.
2. **Define the verification gate (§6) early.** Especially the **differential/golden oracle** — this is the
   load-bearing piece for autonomy. If you can't yet diff new-vs-truth automatically, your first phase is
   _building that harness_.
3. **Copy `HOW-WE-WORK.md` verbatim** (§4) and append your project's commit/branch/done rules + standing
   overrides.
4. **Seed `WORKLOG.md`** with a phase list (status `⬜`), an empty "Carry-forward decisions", and a
   `gated` flag on any irreversible terminal phase.
5. **Add the ignition** (§8): a memory entry _or_ wire the driver to inject "read HOW-WE-WORK.md".
6. **Run it.** Interactively: type "do the next task", review, repeat. Autonomously: point the §9 CLI at the
   folder.
7. **Finish** with `consolidate` → the working folder collapses into the single deliverable spec (in the
   repo's spec model, named for what was delivered).

Only steps 1–2 and 4 are project-specific. The protocol, templates, skills, and driver are reusable
verbatim — that's the framework.

---

## 13. What to carry into the next window (the short version)

If you read nothing else:

- **Disk is memory; the context window is disposable.** Write every decision/plan/learning to the working
  folder _before_ the window ends.
- **Four artifacts, split by change-rate:** `CONTEXT.md` (stable frame), `HOW-WE-WORK.md` (stable
  protocol), `WORKLOG.md` (living index + carry-forward), `phases/` (append-only deep record).
- **One phase per execution.** Explicit "out of scope." Objective, automatable gate. Compact the worklog at
  the end.
- **Two senses of "compact":** context-compaction (killed by fresh processes) vs. worklog-compaction (kept,
  done by a skill). The autonomous driver replaces the human's `/compact + continue` with a plain `spawn`.
- **The autonomous driver is a thin supervisor:** loop = read worklog → spawn fresh `claude -p` → verify
  (phase marked done + commit exists + gates green) → repeat until no pending phases → consolidate. Halt on
  gated phases, broken contracts, or stalls.
- **Skills:** `plan-bootstrap` (grill) · `phase-split/refine` · `next-task` (the looped monolith) ·
  `consolidate` (collapse the folder → one repo-native spec). Build them with `write-a-skill`.
- **Make carry-forward fatter for autonomy** — it's the only memory the next window gets.
- **Encode candor and guardrails as data** (`gated` flags, honest-reporting rule) — an unattended loop
  amplifies whatever you encode.
