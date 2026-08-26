# 0005 — Split the driver into a workspace; extract `tori` as the shared port

Status: accepted

## Decision

The Rust workspace has five members: **`tori`** (lib — the agent-facing port + native ACP client),
**`tengu`** (lib + bin — the self-correction harness, see
[0006](0006-tengu-self-correction-harness.md)), **`amabie`** (lib + bin — the recovery harness),
**`yokai`** (lib + bin — the supervisor), and **`koi`** (bin — project setup). Extract the
connector module into **`tori`** and rename its unit of work from "phase" to **turn**:
`PhaseRequest` → `TurnRequest`, `PhaseRunSummary` → `TurnSummary`, `run_phase` → `run_turn`. No
`core`/`common` crate — types live with their owner; only the connector is shared, because it is a
genuine *port*.

## Context

The connector is the one component both the yokai supervisor and the tengu harness need — yokai to
run a phase's turns, tengu to run its coder and judge turns
([0006](0006-tengu-self-correction-harness.md)). It sits behind the `AgentConnector` trait
([0003](0003-native-acp-connector-only.md)). The port also leaks yokai's vocabulary:
`PhaseRequest` / `run_phase` describe "one phase," when a connector only ever runs one agent *turn*.
"Turn" is already this codebase's word for one agent invocation.

## Why

- **A library port can be shared; a module inside a binary crate cannot.** Extraction is the
  precondition for tengu reusing the connector instead of adding a second agent-integration path.
- **Renaming Phase→Turn removes the last leak of yokai's domain into the agnostic port.** After it,
  "phase" is purely a yokai concept and the connector deals only in turns.
- **No common crate.** `Phase` / `RunRecord` are yokai's; sensor outcomes are tengu's;
  `ProgressEvent` / `PermissionMode` are the connector's. A shared type-bag would rot into a
  dumping ground.

## Considered options

- **Keep the connector in `yokai`, have tengu depend on `yokai`** — rejected: a dependency cycle
  (yokai → tengu → yokai) and tengu would drag in the supervisor + TUI it has no use for.
- **A `core`/`common` crate for shared domain types** — rejected: nothing is genuinely shared except
  the port; the crate would accrete unrelated types.
- **Extract the connector but keep the `Phase*` names** — rejected: leaves yokai's vocabulary in
  the shared port, the exact leak the split exists to fix.

## Consequences

- `crates/tori` holds the port + native client; `crates/yokai` holds the supervisor minus the
  connector module.
- `CONTEXT.md › Connector` says "runs one **turn**"; the edit lands atomically with `TurnRequest`.
- Sensor execution and outcomes live in tengu ([0006](0006-tengu-self-correction-harness.md)), not
  here.
- Connector terms (Connector, ACP adapter, Progress event, Agent, Model) may later move to a
  `crates/tori/CONTEXT.md` with a root `CONTEXT-MAP.md`; deferred — not required by this split.
- **Verification is unchanged:** "done" is still phase `[done]` + a new commit + gate green.
