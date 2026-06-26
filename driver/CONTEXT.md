# Junji Driver

The supervisor application that runs a junji project unattended: it reads the on-disk working folder, runs
phases one at a time through a coding agent, verifies each against an objective gate, and surfaces the whole
run in a terminal UI. It is a *thin* orchestrator — all engineering intelligence lives in the agent and the
working folder, never in the driver.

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
`acp-connector` crate (ADR-0005), shared by the supervisor and anubis.
_Avoid_: backend, plugin, driver (the driver *has* connectors), adapter (reserved for the ACP shim, below)

**Turn**:
One prompt→stop exchange with an agent — the connector's unit of work (`TurnRequest` → `TurnSummary`). A
junji *phase* runs as one or more turns; the connector knows turns, not phases (ADR-0005).
_Avoid_: phase (junji's unit, above a turn), session, request, run.

**ACP adapter**:
The per-agent shim that makes an agent speak ACP — what a connector actually talks to. Sometimes a separate
program the connector launches (Claude Code needs one); sometimes built into the agent itself (Cursor CLI
serves ACP natively). Whether an agent's adapter is external is what decides if that agent drags in its own
runtime.
_Avoid_: bridge, wrapper, connector (the connector consumes the adapter)

**Agent**:
The external coding tool that does the actual work in a phase — Claude Code, Codex, Cursor, Gemini.
_Avoid_: model, harness, LLM, assistant, bot

**Model**:
The specific LLM an Agent runs for a phase — e.g. opus or sonnet inside Claude Code, or one of
Cursor's models. A separate axis from the Agent: one Agent can run different Models. The driver
treats a model as an opaque, agent-supplied identifier — it never enumerates or interprets them.
_Avoid_: agent, harness, LLM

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

**Contract**:
The on-disk invariant the supervisor checks after a phase: the phase is marked ✅, a new commit exists, and
the gate is green. Verification trusts the contract, never the agent's self-report.
_Avoid_: result, assertion

**Working folder**:
The `.junji/<project>/` directory the junji framework maintains — git-committed durable memory the driver
reads and verifies against (one subfolder per concurrent project). `consolidate` materializes the
deliverable into the repo's native `specs/`/`docs/adr/` home and removes it.
_Avoid_: workspace, project dir

**Worklog**:
The living `WORKLOG.md` inside the working folder: the ordered phase list with status markers and
carry-forward decisions. The supervisor's source of truth for "what's next".
_Avoid_: backlog, todo, log

**Run ledger**:
The append-only audit record the driver writes, one line per phase run (phase id, agent, model, session id,
tokens, cost, gate result) — so a human can audit an unattended run afterward.
_Avoid_: log, history

**Progress event**:
A single normalized update streamed from a connector during a turn — agent text, a tool call, a file edit
— mapped from the agent's raw output so the TUI stays agent-agnostic.
_Avoid_: message, notification, token

**Stall**:
A phase that two consecutive fresh runs both fail to advance. A stall halts the supervisor (the liveness
guard) instead of respawning forever.
_Avoid_: hang, deadlock, retry-loop

## Flagged ambiguities

- **"Gate" vs "gated"** — different concepts sharing a root. The **gate** is the verification bar (commands
  exit 0). A **gated phase** is one flagged 🔒 for human approval. A gated phase must *also* pass the gate;
  the two checks are unrelated. Never write "gate" to mean "gated phase".
- **"Driver"** — the application, not a connector. The framework's earlier prose sometimes called the
  agent-running layer a "driver"; here the driver *contains* connectors. A connector is never a driver.
- **"Agent" vs "Model"** — two orthogonal axes, easily conflated. The **agent** is the *tool* that does
  the work (Claude Code, Cursor); the **model** is the *LLM that tool runs* (opus, sonnet). One agent can
  run different models; "switch the model" never means "switch the agent." "Harness" is just another word
  for the agent — not a third concept.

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
