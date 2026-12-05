# 0071 — Aborts stop the agent gracefully first; a second abort forces

Status: accepted. Amends [ADR-0041](0041-tui-resume-after-abort.md) (how `[x]` stops the
in-flight turn) and [ADR-0065](0065-headless-closed-pipe-stops-the-run.md) (how a closed
pipe stops the agent). Uses Tori's `CancelToken` from
[ADR-0068](0068-acp-v1-correctness-graceful-cancel-and-close-policy.md).

## Decision

Every place yokai stops work while an agent turn may be live goes through an `AbortHandle`
(`crates/yokai/src/abort.rs`). A `CancellableConnector` wraps the real connector and puts the
handle's `CancelToken` on every turn that has none, and counts the turns in flight.

- **First abort.** When a turn is in flight, yokai cancels it with `session/cancel` and waits for
  the work to unwind, bounded by `STOP_BOUND` (11 seconds: Tori's 5 s grace + 4 s shutdown
  slack + 2 s for the caller). The agent ends with `cancelled`, its session is kept, and the
  run parks resumable. When nothing is in flight (sensors, the gate, idle), the work is dropped
  at once, as before.
- **Second abort, or the bound runs out.** The work is dropped, which kills the adapter's process
  group at once (the old behaviour, kept as the fallback).
- Turns started after an abort never reach the agent (they return `cancelled` at once). A resume
  installs a fresh token.

Per path:

| Path | First request | Second request / bound |
| --- | --- | --- |
| Cockpit `[x]` / stop chip | `stopping…` state, footer chip `x force stop` | kill, park as `aborted — in-flight phase killed` |
| Cockpit quit (`[q]`, `y`) | the cockpit stays open (`stopping…`) until the drive loop stops | `q`/`x`/`Esc` again forces; a deadline over the bound closes it regardless |
| Headless closed pipe | stderr note, wait up to the bound (events discarded) | drop the run, exit 141 |
| Supervisor `drive` | `Control::Abort`/`Quit` while a turn is live ⇒ graceful | another `Abort`/`Quit` ⇒ force |
| Preparation jobs | `c`/`Esc`: "Stopping the agent (sent session/cancel)… press c again to force" | `c` again kills; `q`, `e` and leaving setup wait bounded, then kill |

A cancelled turn is recorded in `sessions.jsonl` with `stop_reason: cancelled` and
`is_error: false`. Tool calls still open when a turn ends show as cancelled in the cockpit and in
headless output.

## Why

- `SIGKILL` mid-turn never lets the agent save its state, which makes the session harder to
  resume and can leave partial writes. `session/cancel` is the ACP way to stop a turn.
- A bound keeps an unattended or impatient stop from hanging on an adapter that ignores cancel; a
  second press gives a human the old instant stop.

## Considered options

- **Keep dropping the future** — rejected (see Why); it stays the fallback.
- **Wait without a bound** — rejected: one stuck adapter would hold the run or the terminal.
- **A separate "force" key** — rejected: pressing the same key again is easier to discover and
  matches common terminal tools.

## Consequences

- Stopping a live turn takes up to 11 seconds unless forced. The cockpit says so.
- Quitting setup (`q`) while an agent proposal is running can block the setup screen for up to
  the bound before it closes.
- The second-abort force kills like before; sessions stay resumable either way.
