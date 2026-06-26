# 0005 — Split the driver into a workspace; extract `acp-connector` as the shared port

Status: accepted

## Decision

Convert the single `junji` crate into a Cargo workspace with three members: **`acp-connector`** (lib — the
agent-facing port + native ACP client), **`anubis`** (lib + bin — the self-correction harness, see
[0006](0006-anubis-self-correction-harness.md)), and **`junji`** (lib + bin — the supervisor). Extract the
`connector` module into `acp-connector` and rename its unit of work from "phase" to **turn**:
`PhaseRequest` → `TurnRequest`, `PhaseRunSummary` → `TurnSummary`, `run_phase` → `run_turn`. No `core`/`common`
crate — types live with their owner; only the connector is shared, because it is a genuine *port*.

## Context

The connector is the one component both the junji supervisor and the new anubis harness need — junji to run a
phase's turns, anubis to run its coder and judge turns ([0006](0006-anubis-self-correction-harness.md)). It
already sits behind the `AgentConnector` trait, kept deliberately as "the documented port" through ADR-0001…
0003 ("the plausible future is re-adding a connector, so the seam stays"). But it lives *inside* the `junji`
binary crate, so anubis cannot depend on it without dragging in the supervisor, TUI, and worklog.

The port also leaks junji's vocabulary: `PhaseRequest` / `run_phase` describe "one phase," when a connector
only ever runs one agent *turn*. "Turn" is already this codebase's word — ADR-0002's validation notes read
*"a real trivial turn produced `AgentText("READY")`"*.

## Why

- **A library port can be shared; a module inside a binary crate cannot.** Extraction is the precondition for
  anubis reusing the connector instead of adding a second agent-integration path.
- **Renaming Phase→Turn removes the last leak of junji's domain into the agnostic port.** After it, "phase" is
  purely a junji concept and the connector deals only in turns.
- **No common crate.** `Phase` / `RunRecord` are junji's; `GateOutcome` becomes anubis's; `ProgressEvent` /
  `PermissionMode` are the connector's. A shared type-bag would rot into a dumping ground.

## Considered options

- **Keep the connector in `junji`, have anubis depend on `junji`** — rejected: a dependency cycle
  (junji → anubis → junji) and anubis would drag in the supervisor + TUI it has no use for.
- **A `core`/`common` crate for shared domain types** — rejected: nothing is genuinely shared except the
  port; the crate would accrete unrelated types.
- **Extract the connector but keep the `Phase*` names** — rejected: leaves junji's vocabulary in the shared
  port, the exact leak the split exists to fix.

## Consequences

- `driver/` becomes a workspace. `crates/junji` holds today's code minus `connector/`; `crates/acp-connector`
  holds the port + native client. The `junji` binary is unchanged for users.
- `CONTEXT.md › Connector` changes "runs one **phase**" → "runs one **turn**"; the edit lands *atomically with
  the code* so the glossary never drifts ahead of `TurnRequest`.
- `gate.rs` and `GateOutcome` move to anubis in [0006](0006-anubis-self-correction-harness.md), not here.
- Connector terms (Connector, ACP adapter, Progress event, Agent, Model) may later move to a
  `crates/acp-connector/CONTEXT.md` with a root `CONTEXT-MAP.md`; deferred — not required by this split.
- **Verification is unchanged:** "done" is still phase ✅ + a new commit + gate green.
