# 0007 — Guarded dispatch and publish

Status: accepted

## Decision

`--guarded` is a launch-only clap bool (default off). It is not a `komori.yml` key, not
copied by `--inherit-koi`, and not implied by `--permission`. Overlay copies `guarded`
from the flag only; a yaml `guarded:` value is ignored.

When `guarded` is true, the Watch asks twice, in fixed order, after bot skip / attempt
cap / cost ceiling (those still short-circuit with no ask):

1. **Dispatch stop** — before `attempt += 1`, before `state = working`, before `run_turn`.
   Approve continues the existing turn path. Deny persists `parked` for that comment
   version (`denied dispatch`); `attempt` is unchanged; no turn; `StepOutcome::Progressed`.
2. **Publish stop** — after the group check returns Ready, before the one host push + replies.
   One approval covers ff-push **and** every pending thread reply in the batch. Deny persists
   `parked` (`denied publish`) on all pending; no push, no replies; local HEAD is not reset.
   Approve then one push then replies then Replied as ADR-0004. `Stop::Publish { id,
   produced_commit, body }` names HEAD and the first pending id/body; the approval still
   covers the whole group.

Verify is not wrapped. Red check / no-commit still Park from verify with no publish ask.
Empty reply / turn error still park before verify.

Bare `komori <n>` (`guarded == false`) is autonomous: dispatch → verify → publish with no
stdin wait, no approver call, no awaiting event. `--permission` remains the agent tool
axis (`approve-all` / `approve-reads` / `deny-all`).

Headless reads stdin at a stop. `std::io::stdin().is_terminal()` is checked **at the
stop**, not at overlay: a quiet guarded Watch with no TTY may keep polling. No TTY at a
stop is Halted (`no TTY for guarded approval`) — not Approve, not silent park-as-deny.
On a TTY: print a DESIGN-obedient prompt, flush, read one line. `y` / `yes` (trim, ASCII
case-insensitive) → Approve; `n` / `no` and any other successful read (including empty)
→ Deny; EOF or read error → Halted. Explicit `n` is Deny (park), not Halted.

`Approver::decide` is the test seam (`Stop::{Dispatch, Publish}`, `Decision::{Approve,
Deny}`). Production `StdinApprover` does the TTY check + prompt + `read_line`. `host.rs`
stays unaware of approval; `verify` / `publish` / `verify_then_publish` signatures are
unchanged. Watch splits verify then (maybe) publish so the publish stop fits between
them. Deny must persist `parked` (not leave `unseen`) so `run_watch` does not busy-loop
(`Progressed` does not sleep). This is not yokai's `--guarded` (halt at marked backlog
headings).

## Context

P5 shipped autonomous Watch: one turn per unseen thread, then host verify + publish, with
`--permission` as tools only. Humans still need a launch mode that asks before a turn
starts and before GitHub writes, without a cockpit and without wrapping the check.

## Why

- **Two stops, one publish unit.** Dispatch is the spend. Publish is one ff-push plus every
  pending reply together (ADR-0004). Asking once after the group check keeps the host write
  atomic from the human's view.
- **Fail closed on a missing TTY.** Auto-approve in a pipe would push without a reader.
  Silent deny would mass-park every unseen thread. Halted stops the Watch.
- **Deny parks.** `run_watch` does not sleep on `Progressed`. Leaving the thread unseen
  would re-ask immediately. Parked returns to unseen only on a new comment version.
- **Launch flag, not yaml.** Autonomous is the default. A committed `komori.yml` must not
  flip asking on for every `komori <n>`.
- **`--permission` stays tools.** Conflating `deny-all` with this launch mode would block
  agent tools instead of asking a human about dispatch and publish.

## Considered options

- **Wrapping verify** — rejected: red check / no-commit already park inside verify; asking
  before the check runs would stall on work that will not publish.
- **Auto-approve when stdin is not a TTY** — rejected: fail closed; Halted, not Approve.
- **Silent park-as-deny on missing TTY** — rejected: would park every unseen thread.
- **Leaving deny as unseen** — rejected: busy-loop; `Progressed` does not sleep.
- **`guarded` in `komori.yml` / `--inherit-koi`** — rejected: launch-only; extra yaml keys
  already ignored.
- **Conflating `--permission deny-all` with launch mode** — rejected: that flag is the
  agent tool axis.
- **TUI keys / ratatui in this slice** — rejected: events + stdin only; P7 binds keys to
  awaiting variants.
- **A new thread state (`denied` / `skipped` / `rejected`)** — rejected: Deny is `parked`.
- **Copying yokai's `--guarded` meaning** — rejected: name only; komori does not halt
  because a backlog heading is marked.

## Consequences

- `crates/komori` gains `approval` (`Stop`, `Decision`, `Approver`, `StdinApprover`,
  `parse_line`, `require_tty`, `decide_from`). Clap `--guarded` sits beside `--headless`.
  Overlay grows `guarded: bool` from the flag. `StepInput` carries `guarded` and an
  optional `&dyn Approver`. `step_once` asks at the two stops; `run_watch` constructs
  `StdinApprover` only when `overlay.guarded`. Komori-owned `SupervisorEvent::Awaiting`; headless
  lines are `guarded  dispatch  <id>` and `guarded  publish  <id>` (two spaces after
  `guarded`). Never print `done` / `complete` / `merge-ready` / `yoru`.
- No new crates. No ratatui. `std::io::IsTerminal` on stdin. No yokai crate dep.
  `dispatch.rs` still does not call `run_turn`. Git / `gh` stay `std::process::Command`.
- Tests inject `Approver` plus the existing fake `AgentConnector` / `Gh.program` / temp
  git repos. No live agent, no live `gh`, no network, no real TTY.
- Glossary terms stay in `CONTEXT.md`. This ADR holds the guarded-launch facts; do not
  dump the two stops into the glossary.
