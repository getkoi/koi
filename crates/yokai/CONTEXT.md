# yokai — context

Domain glossary for the **yokai driver** — the supervisor application that runs a junji project
unattended: it reads the on-disk working folder, runs phases one at a time through a coding agent,
verifies each against an objective gate, and surfaces the whole run in a terminal UI. It is a *thin*
orchestrator — all engineering intelligence lives in the agent and the working folder, never in the
driver.

> **Multi-context repo.** [`CONTEXT-MAP.md`](../../CONTEXT-MAP.md) is the entry point — it lists every
> context and how they relate. This file is the **driver** context. The **method's** own vocabulary (verbs,
> working folder, phases as the agent runs them) lives in
> [`skills/junji/CONTEXT.md`](../../skills/junji/CONTEXT.md) (fuller reference:
> [`skills/junji/SKILL.md`](../../skills/junji/SKILL.md) and its templates); the implementation
> harnesses have their own glossaries under [`crates/oni/`](../oni/CONTEXT.md) and
> [`crates/tengu/`](../tengu/CONTEXT.md).

## Language

**Driver**:
The whole application — TUI, supervisor, and connectors together.
_Avoid_: tool, runner

**Supervisor**:
The control loop that picks the next phase, runs it, verifies the contract, and decides continue / halt /
complete. The driver's brain; carries no knowledge of *what* the code should be.
_Avoid_: orchestrator, controller, manager

**Connector**:
A swappable component — the agent-facing port — that runs one turn against an agent and streams progress
back. There is one, the native ACP client (it speaks ACP directly); the port stays open for others. What a
connector *talks to* is an ACP adapter (below), which is not the connector itself. Lives in the
`tori` crate (ADR-0005), shared by the supervisor, oni, and tengu.
_Avoid_: backend, plugin, driver (the driver *has* connectors), adapter (reserved for the ACP shim, below)

**Turn**:
One prompt→stop exchange with an agent — the connector's unit of work (`TurnRequest` → `TurnSummary`). A
junji *phase* runs as one or more turns; the connector knows turns, not phases (ADR-0005). Each turn opens
its own **session** (below).
_Avoid_: phase (junji's unit, above a turn), request, run.

**Session**:
The ACP session a turn runs in — opened by `session/new`, identified by a `session_id`. In this driver a
session is **1:1 with a turn**: every turn opens a fresh session and none are resumed, so a phase under the
tengu flow spawns one session per act and per Build iteration (coder + judge), and an oni phase spawns
exactly one. The **session log** (`sessions.jsonl`) and the TUI's sessions view key off it; the run
ledger stays per-phase (ADR-0009).
_Avoid_: turn (the unit of work the session hosts — 1:1 here, but a distinct concept), run

**ACP adapter**:
The per-agent shim that makes an agent speak ACP — what a connector actually talks to. Sometimes a separate
program the connector launches (Claude Code needs one); sometimes built into the agent itself (Cursor CLI and
OpenCode serve ACP natively). Whether an agent's adapter is external is what decides if that agent drags in
its own runtime.
_Avoid_: bridge, wrapper, connector (the connector consumes the adapter)

**Agent**:
The external coding tool that does the actual work in a phase — Claude Code, Codex, Cursor, Gemini, OpenCode.
_Avoid_: model, harness, LLM, assistant, bot

**Model**:
The specific LLM an Agent runs for a phase — e.g. opus or sonnet inside Claude Code, or one of
Cursor's models. A separate axis from the Agent: one Agent can run different Models. The driver
treats a model as an opaque, agent-supplied identifier — it never enumerates or interprets them.
_Avoid_: agent, harness, LLM

**Effort**:
The reasoning/thinking level an Agent runs for a turn (the ACP `ThoughtLevel` config option). A separate
axis from Model, handled identically — opaque and agent-supplied: the driver passes the configured value
through and halts pre-turn if the agent doesn't offer it. It never enumerates effort levels.
_Avoid_: reasoning, thought level, thinking budget

**Phase**:
One independently-verifiable unit of work from the worklog — the unit the supervisor runs and the human
reasons about.
_Avoid_: task, step, job, ticket

**Gated phase**:
A phase flagged 🔒 that must not auto-run — destructive, irreversible, or needing a human decision. The
supervisor halts before one (a non-interactive stop, like a red gate) unless the run was pre-authorized to
proceed through gated phases with `--allow-gated`. That flag is the human go-ahead, given once at launch
rather than per phase.
_Avoid_: blocked, locked, paused

**Gate**:
The verification bar — the commands that must all exit 0 for a phase to count as done (language checks +
the correctness oracle + repo gates).
_Avoid_: tests, checks, CI, build

**Implementation harness**:
A method-agnostic runtime that delegates implementation work to coding-agent Turns through tori. Yokai
offers two independent harnesses: **oni** (exactly one Turn, no correctness verdict) and **tengu** (a
bounded self-correction loop with sensors and a Verdict).
_Avoid_: method (junji is the method), agent, driver, yokai.

**Flow**:
The per-phase adaptation of an implementation harness that the supervisor runs: `oni` (one agent Turn) or
`tengu` (the 3-act Plan → Build → Seal self-correction loop, ADR-0006 and ADR-0014). Set per project in the
config file; the no-config fallback is `oni`. Distinct from a *turn* (the connector's unit) and a *harness*
(the method-agnostic component a flow adapts to junji).
_Avoid_: runner, mode, strategy

**Act**:
One of the three sub-units a phase runs as under the **tengu** flow: **Plan** (research and write the phase
plan, then stop), **Build** (the tengu loop converges the implementation — this act *is* the tengu loop),
and **Seal** (compact the worklog and make the one commit). An act sits between a **phase** and a **turn**:
Plan and Seal are one turn each; Build is many (one per tengu **iteration**). The `oni` flow has no
acts — the phase is a single turn.
_Avoid_: step, stage, phase, iteration (a tengu unit, one level below an act).

**Contract**:
The on-disk invariant the supervisor checks after a phase: the phase is marked ✅, a new commit exists, and
the gate is green. Verification trusts the contract, never the agent's self-report.
_Avoid_: result, assertion

**Working folder**:
The `.junji/` directory the junji framework maintains — git-committed durable memory the driver
reads and verifies against (one junji project per repo). `consolidate` materializes the
deliverable into the repo's native `specs/`/`docs/adr/` home and removes it.
_Avoid_: workspace, project dir

**Config file**:
The driver's per-project settings inside the working folder: `config.yml` (agent, model, effort, flow,
permission) and — only when flow is tengu — `tengu.yml` (the safe tengu tuning: max_iters, judge,
judge_model, guides). Written by `yokai init`, read by `yokai run`/`yokai doctor`. Driver-owned: the skill never reads
them, and `consolidate` removes them with the rest of `.junji/`. Per-run choices (`--once`, `--headless`,
`--allow-gated`) are deliberately *not* here — they stay launch flags.
_Avoid_: settings, rc-file, preferences

**Worklog**:
The living `WORKLOG.md` inside the working folder: the ordered phase list with status markers and
carry-forward decisions. The supervisor's source of truth for "what's next".
_Avoid_: backlog, todo, log

**Run ledger**:
The append-only audit record the driver writes, one line per phase run (phase id, agent, model, session id,
tokens, cost, gate result) — so a human can audit an unattended run afterward. Its per-turn counterpart is
the **session log** (`sessions.jsonl`, one line per turn/session — ADR-0009); the ledger stays one line per
phase.
_Avoid_: log, history, session log (its finer-grained per-turn sibling, not the ledger)

**Progress event**:
A single normalized update streamed from a connector during a turn — the agent's message text, its reasoning
(a **thought**), a tool call, a file edit, a context-window **usage** update (tokens-in-context vs. the
model's window size), or the model's **declared** context window (its size read from the model's config
metadata at session open, for agents that stream no live usage) — mapped from the agent's raw output so the
TUI stays agent-agnostic. Message text and thoughts stream as raw chunks a consumer coalesces into lines; the
window updates are side-band telemetry that drive the context gauge and never enter the line stream.
_Avoid_: message, notification, token

**Stall**:
A phase that two consecutive fresh runs both fail to advance. A stall halts the supervisor (the liveness
guard) instead of respawning forever.
_Avoid_: hang, deadlock, retry-loop

**Recovery**:
The supervisor's intelligent *last look* before a halt becomes final. On a **remediable** verdict it spawns
one fresh agent **turn** and re-verifies the **contract** on disk; on a **terminal** verdict it halts. Two
modes, split by gate state: **repair** (gate green — the turn commits a left-behind deliverable or ticks ✅;
it acts on the tree) and **triage** (tengu non-converged — the turn reads `FEEDBACK.md` and decides
extend-vs-halt; it adjudicates continuation and never touches code). Conservative by default: it halts with a
written diagnosis unless concrete evidence warrants another attempt. Bounded by a **count cap** (default one
grant) and the run's optional **cost ceiling**; it may extend the budget but **never declares "done"** — only
the gate does, so the supervisor stays thin and the intelligence stays in the agent.
_Avoid_: fix-agent (triage fixes nothing), retry (blind; recovery is targeted), self-heal, repair (one of its
two modes, not the whole concept).

**Theme**:
The TUI's complete colour palette — **Ember** (night, the default) or **Iris** (day) — each
carrying its own background so the cockpit stays legible on any terminal. The initial hour
follows `--theme` / `YOKAI_THEME`, else a best-effort terminal light/dark query, else Ember
(ADR-0011). The `[t]` key cycles the theme registry, cross-fading the whole palette smoothly
to the new one. A presentation concern only: switching a theme never changes what the
supervisor does (ADR-0004, ADR-0008).
_Avoid_: skin, colourscheme (say "theme"); palette (a theme's colours, not the theme itself);
dark/light as theme names (say Ember / Iris)

## Flagged ambiguities

- **"Gate" vs "gated"** — different concepts sharing a root. The **gate** is the verification bar (commands
  exit 0). A **gated phase** is one flagged 🔒 for human approval. A gated phase must *also* pass the gate;
  the two checks are unrelated. Never write "gate" to mean "gated phase".
- **"Driver"** — the application, not a connector. The framework's earlier prose sometimes called the
  agent-running layer a "driver"; here the driver *contains* connectors. A connector is never a driver.
- **"Agent" vs "Model" vs "Implementation harness"** — three orthogonal concepts. The **agent** is the tool
  that does
  the work (Claude Code, Cursor, OpenCode); the **model** is the *LLM that tool runs* (opus, sonnet). One agent can
  run different models; an **implementation harness** decides how many Turns to use and what feedback
  structure surrounds them. Switching one never implies switching either of the others.
- **"Step"** — not a domain term, though it's natural to reach for ("which step is it on?"). The named
  sub-units of a phase are **acts** (Plan/Build/Seal) and, inside the Build act, tengu **iterations**. Say
  which one; never "step".
- **"Turn" vs "Session"** — 1:1 in this driver, but distinct concepts. A **turn** is the unit of *work* (one
  prompt→stop exchange); a **session** is the ACP *container* it runs in (its `session_id`). Because every
  turn opens a fresh session, a phase fans out into many sessions — exactly what the `[w]` sessions view
  shows, grouped under their phase (ADR-0009). Say "turn" for the work, "session" for the ACP identity the
  view and logs record.
- **"Recovery" vs "Stall"** — a **stall** is a *blind* liveness re-run when a phase makes no progress across
  two fresh runs; **recovery** is a *targeted* intervention on a *classified* contract violation. Recovery's
  *repair* mode pre-empts the stall for a green-gate phase that only failed bookkeeping; the stall still owns
  the no-progress case. Never call a recovery a retry.
- **"Recovery" vs "tengu loop"** — recovery's *triage* mode sits *above* a loop: it decides whether to grant
  another bounded run; it is not an **iteration** within one. *Repair* is outside tengu entirely —
  post-gate-green bookkeeping.
- **"Recovery" vs "Judge"** — the **judge** vetoes within a single Build **iteration**'s diff; **triage**
  adjudicates the whole halted loop's outcome, after Build. Both are conservative-only: neither can grant
  "done".

## Example dialogue

**Dev:** The supervisor picked phase 7 but it's gated — what happens?
**Expert:** It halts the run — a gated phase never auto-runs. There's no prompt to answer; you authorize
gated phases once at launch with `--allow-gated`, and then the connector runs phase 7 like any other. Without
that flag the run just stops at the 🔒 so a human can decide.
**Dev:** And once the agent says it's finished?
**Expert:** Doesn't matter what the agent says. The supervisor checks the contract — phase marked ✅, a new
commit, gate green. If the gate's red, the phase isn't done, however confident the agent was.
**Dev:** Where do I see why it stopped?
**Expert:** The run ledger — one line per run with the gate result and cost. The tool calls scrolling by
live were progress events; the ledger is the durable record.
