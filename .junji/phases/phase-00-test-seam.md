# Phase 00 — Build the test seam (the oracle)

Status: ✅ done (2026-06-28)

> A phase plan is a **contract**, not prose. Written in step 3 of `next`, before touching code; **Outcome**
> filled on completion.

## Outcome

Extracted the contract decision out of `Supervisor::step_once` into a **pure** `classify(&ContractFacts) ->
Verdict` (`Advanced | Retry | Halt(String)`) in `crates/junji/src/supervisor.rs`, preserving the exact check
order and every halt message; `step_once` now gathers the facts and maps the `Verdict` back to a `StepResult`
(setting/clearing `stalled_phase`, emitting the retry `Log`). Added a reusable test-only `FakeConnector` (impl
`AgentConnector`) with an optional `effect` closure that simulates the agent's work on the tree. Tests: 5 pure
`classify` cases (advance / first-miss-retry / repeat-stall / no-commit / red-gate / dirty) + 2
`FakeConnector`-driven `step_once` integrations (retry→stall, and marked-done-without-commit). **Gate green:**
`cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test
--workspace` all exit 0 (52 junji tests).

Two findings worth carrying forward (see WORKLOG): the **green-advance `step_once` integration is naturally
blocked by the unfixed `sessions.jsonl` dirtiness** (the very P1 bug) — so P0 proves the seam through the
Retry/Halt paths + pure `classify`, and the end-to-end *advance* integration lands in P1 once `sessions.jsonl`
is excluded. And `dirty_paths` now runs **unconditionally** before `classify` (a benign extra read-only `git
status` on halt paths) — the `Verdict` is provably identical to the old short-circuiting sequence.

## Goal & scope

**In scope:** Stand up the deterministic seam every later recovery phase is verified through, as a
**behavior-preserving refactor** of the supervisor's contract check:

1. Extract the post-turn verification tail of `Supervisor::step_once` into a **pure** function
   `classify(&ContractFacts) -> Verdict`, where `ContractFacts` is plain data gathered from git + the worklog
   + the gate, and `Verdict` is `Advanced | Retry | Halt(String)`. The check order (progress + one-retry
   stall guard → commit → gate → clean tree) and every halt message stay byte-identical to today.
2. Rewire `step_once` to gather the facts, call `classify`, and map the `Verdict` back to today's
   `StepResult` + side effects (set/clear `stalled_phase`, emit the retry `Log`).
3. Add a `FakeConnector` (test-only impl of `acp_connector::AgentConnector`) so a whole `step_once` can be
   driven in a test without spawning a real agent.
4. Tests: exhaustive **pure** `classify` cases (every advance/retry/halt branch) + at least one
   `FakeConnector`-driven `step_once` (happy path advances; one halt path).

**Explicitly out** (push to later phases as follow-ups, do not do here):
- The `Verdict::Remediable(repair|triage)` / `Verdict::Terminal` variants and any recovery behavior → **P2+**.
- The dirty-check fix (excluding `sessions.jsonl`) and `init` `.gitignore` → **P1** (keep today's
  ledger-only filter here, unchanged, so this phase is purely a refactor).
- `recovery:` config, `RECOVERY.md`, ledger marker, `Recovering` event, cost ceiling → later phases.
- Any change to *what* the contract decides — this phase only moves the decision behind a pure function.

## Port from / change

- `crates/junji/src/supervisor.rs` — the verify block (~222–303) becomes `ContractFacts` + `classify`; the
  `mod tests` (~479) gains `FakeConnector` + the new tests.
- Read-only references: `crates/acp-connector/src/lib.rs` (`AgentConnector`, `TurnRequest`, `TurnSummary`,
  `ProgressEvent`), `crates/junji/src/domain.rs` (`GateOutcome`), `crates/junji/src/gate.rs`.

## Approach

- `ContractFacts { phase_id, advanced, commit_made, gate: GateOutcome, dirty: Vec<String>, already_stalled }`
  — `gate` is **moved** into the facts (its `passed`/`code` are read for the ledger + `PhaseVerified` event
  before the move, both `Copy`), so no `Clone` is forced on `GateOutcome`.
- `classify` is pure (no I/O, no clock, no agent) — it only reads the facts and returns a `Verdict`. This is
  the property that makes the contract unit-testable.
- `step_once` still gathers `dirty` via `vcs::dirty_paths` (filtered of the driver-owned ledger, exactly as
  today). The only operational difference: `dirty_paths` is now computed unconditionally rather than only
  after the earlier checks pass — a benign extra **read-only** `git status` on halt paths (the run is halting
  anyway). The `Verdict` returned is provably identical to the old sequence.
- `FakeConnector { summary: TurnSummary }` returns its configured summary from `run_turn` (optionally drains
  no events); tests build a temp git repo + working folder (worklog + `gate.sh`) following the existing
  `vcs.rs` / `cfg_with_working_folder` patterns.

## Risks & mitigations

- **Silent behavior drift in the refactor** → `classify` mirrors the exact branch order + messages; pure
  unit tests assert each branch, including both stall sub-cases (first miss → `Retry`, repeat → `Halt`).
- **Forcing `Clone`/`Debug` on `GateOutcome`** → move it in; derive only `Debug` on `ContractFacts`.
- **`step_once` test needs real git + gate** → reuse the temp-repo pattern already in `vcs.rs` tests; keep
  the `FakeConnector` path minimal (happy + one halt).

## Tests & parity gate

The full bar (`cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`,
`cargo test --workspace`) exits 0. New tests: `classify` covers Advanced / Retry / Halt(no-commit) /
Halt(gate-red) / Halt(dirty) / Halt(stalled-twice); a `FakeConnector` test drives one full `step_once`.

## Acceptance checklist

- [x] `classify(&ContractFacts) -> Verdict` extracted, pure, behavior-preserving (messages + order intact).
- [x] `step_once` rewired through it; `stalled_phase` set/cleared + retry `Log` preserved.
- [x] `FakeConnector` added; 2 `step_once` runs driven end-to-end in tests.
- [x] `classify` unit tests cover every branch.
- [x] Full verification bar exits 0 (fmt + clippy + `cargo test --workspace`).
- [x] Worklog compacted (P0 `✅`; carry-forward updated); committed per standing overrides.
