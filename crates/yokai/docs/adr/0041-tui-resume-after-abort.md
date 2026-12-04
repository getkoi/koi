# 0041 — TUI resume after abort; ACP reattach for an interrupted turn

Status: accepted — amends [0004](0004-autonomous-by-default.md) (TUI escape hatches) and
[0009](0009-per-session-records-and-the-sessions-view.md) (when a session may be reattached).
Amended by [0071](0071-graceful-abort.md): `[x]` first cancels a live turn with `session/cancel`
(bounded), a second `[x]` kills it.
Worklog act pickup is unchanged ([0040](0040-worklog-act-status.md)). Amended by
[0045](0045-swarm-inside-build.md): sequential split / merge / coder / judge / seal reattach via
`.koi/run/live-session.json`. Worker turns reattach via `{scratch}/live-session.json`. Abort
cancels the JoinSet; the next continue **picks up** unfinished work items (skip split when
`items.json` still parses; skip workers with a successful session record).

## Decision

The TUI can **continue the same on-disk run** after an interrupt. `[x]` (and a dropped ACP
connection, turn timeout, or adapter death) **parks** the drive with **STOPPED** chrome. `[r]`
resumes — no confirm, footer swaps the stop chip for a resume chip, chips are clickable. A
**contract halt** (gate red, stall, cost ceiling, gated-pending) stays **HALT**: no `[r]`. Fail-fast
on the on-disk contract is unchanged.

Headless still maps an agent interrupt to halt + exit 2. Relaunch is the recovery. There is no
`yokai --resume` flag. A fresh TUI after reboot starts **Live** immediately if there is work
(unattended auto-continue); the connector reattaches if a live-session file is still valid.

**Run resume** is still worklog `first_runnable` (0040). Each continue uses a fresh `LoopState`
(stall guard resets like a relaunch).

**ACP reattach** applies only to an **interrupted mid-turn**. Sequential turns write
`.koi/run/live-session.json` atomically as soon as `session/new`, `session/resume`, or
`session/load` returns an id. A worker turn writes `{scratch}/live-session.json` instead (one
file cannot name eight sessions). The file is kept on abort, drop, `is_error`, and timeout. It
is deleted only when that turn finishes without error. A file whose `agent` does not match the
next turn (plan vs coder vs judge) is ignored and cleared.

On the next turn, after `initialize`: try `session/resume` if the agent advertises it; else
`session/load` (history replay is drained, not shown in the cockpit); on missing capability, RPC
error, or not-found, emit a Notice and `session/new`. Completed turns stay 1:1 with a fresh
session (0009 narrowed, not deleted). The harness turn prompt (tree + FEEDBACK) remains the
source of truth. UI copy says STOPPED / resume; ACP identity stays **session**.

## Why

`[x]` is one interrupt. Sleep, a dropped ACP pipe, or a reboot leave the same worklog tags, but
`drive` was dead after abort, `sessions.jsonl` only records finished turns, and the connector
always opened `session/new`. Act-level recovery already existed (relaunch yokai). This adds
in-TUI continue after abort/disconnect, and conversation-level reattach when we were mid-turn.

## Consequences

- `Control::Resume`; `SupervisorEvent::Stopped` (park chrome); `StepResult::Interrupted` vs
  contract `Halt`.
- `TurnRequest` carries `live_session_path` and `resume_session_id`.
- Dirty-tree audit excludes `live-session.json` as a driver file.
- No Claude CLI `--resume`. Connector uses ACP `session/resume` then `session/load`.
