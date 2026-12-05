# 0076 — `yokai turn`: one agent turn outside a run

Status: accepted. Adds a write role to [ADR-0066](0066-autonomous-permission-and-non-retention.md);
launching still follows [ADR-0073](0073-agents-from-the-acp-registry.md).

## Context

Tori runs one agent turn over ACP, but its only door was a junji run: a prepared project, a phase,
a gate. A developer working in one coding agent sometimes wants to hand a task to another one
(ask codex from a Claude session, for example). Each agent has its own headless command with its
own flags and output. Tori already hides those differences.

## Decision

- **`yokai turn <agent> [prompt]`** sends one prompt to one agent in a new session and prints what
  the agent does. The prompt comes from the argument, or from stdin when it is omitted or `-`.
  `--repo`, `--model` and `--effort` apply; the agent is the first argument, never `--agent`.
- **It is outside the method.** It needs no prepared project and reads no settings. It runs no
  gate, sensor or judge, makes no commit, writes no ledger line and keeps no session handle. It
  always runs on the host, never in the sandbox.
- **It is a write role.** The turn uses `PermissionMode::ApproveAll`: the agent acts without asking
  and may edit the repository. There is no read-only switch.
- **Output is the headless output.** Stdout carries the same sanitized lines as `--headless`
  (agent text, tool calls, notices). Stderr carries one closing line.
- **Exit status.** `0` when the agent ended the turn; `1` when the turn failed (not installed, not
  logged in, crashed, timed out); `2` when the agent stopped early (token or request limit,
  refusal); `141` when the stdout reader went away, after the turn was cancelled with
  `session/cancel` (ADR-0065, ADR-0071).

## Why

- The command lives in yokai because yokai already owns the agent resolver, the leases on installed
  agents and the headless renderer. `koi` installs and diagnoses; it does not talk to agents.
- One posture keeps ADR-0066 intact: no permission option reaches the user. A caller that wants
  review only says so in the prompt.
- Keeping no session keeps the command stateless. Follow-up turns are a later decision.

## Consequences

- Nothing verifies the work. The caller reads the diff; Git is the safety net.
- A turn is charged by the agent like any other, and yokai records no cost for it.
- The agent inherits the caller's environment, as in a run.
