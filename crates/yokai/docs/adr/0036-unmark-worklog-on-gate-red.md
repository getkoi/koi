# Un-mark WORKLOG when the gate is red after Seal

Status: accepted — extends the contract in CONTEXT and pairs with
[0035](0035-reuse-build-sensors-at-gate.md).

## Decision

A phase is **done** only when the supervisor gate is green. Seal may still mark
BACKLOG `[done]` and commit; that mark is provisional until the post-Seal gate.

When `classify` yields a **gate-red Halt** and the backlog was marked done, the
supervisor **un-marks** that phase (`[done]` → `[todo]`, drop done date, keep `[gated]`)
and leaves the file dirty — no driver commit, no soft-reset of the Seal commit. Un-mark
runs **after** classify so this step still Halts (re-classifying with `advanced=false`
would become `Retry` and re-enter tengu immediately).

## Why

Collector runs showed Build green → Seal `[done]` + product commit → gate red → Halt,
then a relaunch skipped the phase because BACKLOG stayed `[done]` (`advanced` and
`gate_passed` disagreed on disk). Fail-fast must not strand a false “done”.

## Consequences

- Relaunch retries the same phase; the Seal commit remains on `HEAD`.
- Ledger rows stay append-only facts-at-verify (`advanced: true` when Seal had
  marked done, `gate_passed: false`).
- Content-aware gate reuse (0035) reduces how often this path fires when Seal
  only committed the already-sensed product tree.
