# 0068 — Tori follows ACP v1 duties: checked handshake, typed failures, graceful cancel, narrow close

Status: accepted. Refines [ADR-0003](0003-native-acp-connector-only.md) and
[ADR-0067](0067-latest-acp-sdk-on-stable-protocol-v1.md); keeps the reattach rules of
[ADR-0041](0041-tui-resume-after-abort.md), [ADR-0050](0050-token-savings.md) and
[ADR-0051](0051-two-session-savings-and-context-display.md).

## Decision

**Handshake.** `initialize` sends `clientInfo` (Tori's crate name and version) and still
advertises no client capability. Tori checks the `protocolVersion` the agent answers; anything but
v1 ends the connection with a typed *unsupported protocol version* failure. The agent's
`authMethods` are read and exposed agent-neutrally (`tori::AuthMethodInfo`) for doctor and
preflight. Tori never calls `authenticate` and never runs a terminal login.

**Typed failures.** A failed turn carries `TurnSummary.error_kind` and listings fail with a
`tori::ToriError`: agent not found, start failed, exited during startup (with the adapter's
sanitized stderr tail), unsupported protocol version, authentication required (`-32000`, from
`session/new`, `session/load`, `session/resume` or the prompt), timeout, cancelled, other. Startup
is a race between the handshake and the adapter exiting, so an adapter that dies first fails at
once instead of waiting for the turn budget. All text still goes through `tori::sanitize`
(control sequences stripped; secret masking was removed before release, see
[0066](0066-autonomous-permission-and-non-retention.md)).

**Stop reasons.** `TurnSummary.stop_reason` carries the agent's stop reason as Tori's own enum.
Only `cancelled` sets `is_error`. `max_tokens`, `max_turn_requests` and `refusal` keep
`is_error = false` for now, so current yokai control flow does not change; what yokai does with
them is a later decision.

**Graceful cancel with a bounded grace.** A caller cancels a turn through a `tori::CancelToken`
on `TurnRequest`, and the turn timeout uses the same path: Tori sends `session/cancel`, answers
every permission request that arrives afterwards with `cancelled` (as ACP requires), and gives
the agent **5 seconds** (`CANCEL_GRACE`) to end the prompt with the `cancelled` stop reason. Then
the SDK's normal shutdown runs (stdin EOF, `SIGTERM`, `SIGKILL` of the process group) within
`SHUTDOWN_SLACK` (4 seconds); after that Tori drops the connection, which kills the group at
once. A stopped turn is a failed turn (`is_error`), so its live-session handle is kept and the
session can be reattached. Dropping the `run_turn` future is unchanged: it kills the adapter's
process group immediately.

**Close only what nobody will reattach.** ACP does not say a closed session can be resumed or
loaded again, and yokai reattaches sessions across turns. So Tori sends `session/close` (when the
agent advertises it) only when:

- a listing (`list_models`, `list_session_options`) opened the session just to read options; or
- a turn ended with `end_turn`, the caller did not ask to retain the session
  (`continuation_prompt`, used by token savings), and so the live-session handle is cleared.

Failed, cancelled and partial (`max_tokens`, `max_turn_requests`, `refusal`) turns keep their
session. A `-32002` answer to `session/close` counts as closed; any other close failure is a
notice, never a failed turn.

## Why

- ACP asks the client to check the version, answer pending permissions with `cancelled` and
  treat `-32002` on close as success. Tori did none of it; an abort was always an immediate
  `SIGKILL`, so the agent never saved its state and the session was harder to resume.
- A generic "transport closed" hid the real reason an adapter failed to start (usually a missing
  login), and the caller could not tell a login problem from a crash or a timeout.
- A grace without a bound would let one stuck adapter hold a run; five seconds is long enough for
  an agent to stop its model call and short enough for an interactive abort.

## Considered options

- **Close every session at the end of a turn** — rejected: it would break reattach after an
  interrupted turn (ADR-0041) and the shared sessions of token savings (ADR-0050/0051).
- **Turn refusal and output limits into `is_error` now** — rejected for this change: yokai would
  retry or walk tiers on them without a policy; the stop reason is exposed for that policy.
- **Wait for the agent indefinitely after `session/cancel`** — rejected: an adapter that ignores
  cancel would hang the run.

## Consequences

- `TurnRequest` gained `cancel`; `TurnSummary` gained `stop_reason`, `error_kind` and
  `auth_methods`. Yokai's abort paths still drop the turn future until they adopt the token.
- An adapter that stays alive without answering `initialize` is still only stopped by the turn
  (or listing) timeout.
- When the main connection error wins the race with the SDK's exit report, the "exited during
  startup" message shows the stderr tail without the exit status.
