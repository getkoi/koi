# 0078 — A caller can keep the agent open after its turn; `yokai turn --wait-for`

Status: accepted. Extends [ADR-0076](0076-one-off-agent-turn.md) and
[ADR-0077](0077-tori-waits-for-subagents.md).

## Context

Some agents finish work after their turn and do not report it over ACP. OpenCode's image tool
starts a background job, the agent answers the prompt in about five seconds, and the file appears
on disk later. No `session/update` announces it, with or without the `subagents` capability, and
the tool does not let the agent wait. Tori shut the adapter down when the prompt was answered,
which killed the job. ADR-0077 does not cover this: there is no child session to wait for.

## Decision

- **`TurnRequest.keep_open: Option<KeepOpen>`.** When set, and the turn ended with `end_turn`,
  Tori keeps the connection open after the prompt is answered and no child session is working,
  until the caller calls `KeepOpen::release`. Then it closes as usual. `KeepOpen::started` tells
  the caller when the hold began. Releasing before that means no hold.
- **The turn's cancel token and budget still end the hold**, as a cancelled or timed-out turn. No
  `session/cancel` is sent: nothing is in flight that it would stop.
- **Tori does not know what the caller waits for.** It reads no file and runs no check.
- **`yokai turn --wait-for <file>`** uses it: yokai watches the file (relative to `--repo`) and
  releases when it is non-empty, new or changed since the turn began, and unchanged between two
  looks half a second apart. `--wait-timeout <seconds>` (default 300) bounds the wait from the end
  of the turn. A file that never appears exits with status `2`.
- Yokai's phases do not use `keep_open`.

## Why

- A fixed delay wastes time when the work is fast and fails when it is slow. A file is a
  condition the caller can state and check.
- Keeping the condition in the caller keeps Tori free of file reads and of agent-specific rules.

## Consequences

- Image generation through OpenCode works from `yokai turn` (checked by hand).
- The caller must know the output path. Work with no file to watch is not covered.
- A file an agent writes in pieces with pauses over half a second could be taken early.
