# Flow pace is the happy path

Status: accepted. Amends the readiness hold in [ADR-0056](0056-tui-preparation-wizard.md) and the "never starts automatically" sentence in [ADR-0057](0057-sequential-preparation.md).

## Decision

Interactive preparation has two paces.

**Flow** is the default. A suggestion is the decision. Enter accepts the focused action and the surface moves on. When a generated phase assessment is complete (every unfinished phase has a tier, a strategy, and a reason), flow records it and continues. When the readiness check passes and the operator did not open preparation from the cockpit, flow starts the run.

**Detail** (`--detail`, or `d` while the surface is idle) keeps the sequential review: assessment waits for Approve and continue, and readiness waits for Start run.

Approval stays mandatory where the action is not a suggestion:

- Smoke runs the exact temporary scripts, then saves the gate only when every check passes.
- A failing gate is saved only after the operator confirms the failures are real product failures.
- Building or replacing the named sandbox still requires Approve and build.
- Human-gated phases still halt unless the launch used `--allow-gated`.

Headless startup is unchanged: it never opens preparation and never writes defaults.

The cockpit names both roles in the header. **yokai** is the driver (agent, cost, status). **junji** is the method (the live phase, or the backlog when none is running). Chrome shrinks to one line per strip when the terminal is shorter than 36 rows, and uses bordered strips when there is room. The Kitsune intro is a short, skippable beat. Preparation redraws when state changes and parks while idle.

## Why

The previous surface asked for a review at every step, including after readiness had already passed. That made detail the only pace. Flow keeps the approvals that execute scripts, mutate a sandbox, or accept a red gate, and drops the extra confirmation after a suggestion is already complete.

## Consequences

- Bare `yokai` still opens preparation only when settings, gate review, or phase assessment are missing, then enters the cockpit.
- `--detail` and `d` select the review pace. The Prepare control from the cockpit does not auto-start; the operator chooses Start run.
- Cockpit tests cover the compact and roomy layouts. Preparation tests cover flow acceptance, the detail hold, and the idle wait.
