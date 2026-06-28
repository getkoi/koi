# Phase 03 — Repair mode (default-on) + surface it

Status: ✅ done (2026-06-28)

> A phase plan is a **contract**, not prose. Write it in step 3 of `next`, before touching code. Fill
> **Outcome** in step 6, on completion.

## Outcome

Wired **repair** — the first recovery behavior. The `Verdict::Halt` arm of `step_once` now, when
`cfg.recovery.repair && recovery::repairable(&facts)`, calls `Supervisor::repair` instead of halting: a
`1..=max_grants` loop that emits `Recovering`, spawns a scoped recovery turn (capturing its `AgentText`),
records it as a session, re-verifies the contract on disk (worklog ✅ + HEAD moved vs the phase's original
`head_before` + gate green + clean tree, reusing `classify`), persists a `RECOVERY.md` note and a ledger row
carrying `RecoveryMarker{Repair, outcome}`, and returns `Advanced` on a clean re-verify, else loops/halts.

- **`recovery.rs`:** `repairable(&ContractFacts)` = `gate.passed && advanced && (!commit_made ||
  !dirty.is_empty())` (the green-gate principle — a red gate or a stall is never repairable); `repair_prompt`
  (commit only the genuine deliverable as a new commit, never tool/driver noise, then emit a JSON note);
  `EmittedNote` + `parse_emitted` (the judge→anubis pattern — JSON span first `{`…last `}`, `None` on
  failure). `Recoverability` stays defined-but-unused (P5) under an item-level `#[allow(dead_code)]`.
- **`supervisor.rs`:** `repair` + a text-capturing `run_recovery_turn` (model = `recovery.model` over the
  phase `model` — the opaque passthrough, now wired; `ApproveAll`) + `append_recovery_ledger_row` +
  `build_repair_note` (agent-emitted, else fact-derived — robust). `is_driver_audit_log` **broadened** to
  also exclude `RECOVERY.md`, so persisting the note never trips the re-verify or the next phase's clean-tree
  check. `FakeConnector` refactored to a clamped sequence of `{effect, text}` behaviors (scripts the phase
  turn then the recovery turn; single-behavior constructors repeat, so P0/P1 tests are untouched).
- **`config.rs`:** `RunConfig::recovery_path()`; tightened the P2 allows — dropped the `RunConfig.recovery`
  and `RecoveryConfig` allows (now read), keeping a field allow only on `RecoveryConfig.triage` (P5).

**Key finding (a default-behavior change worth flagging for P6 / the ADR Consequences):** turning repair on
by default **reclassifies** a previously-terminal halt — "phase marked ✅ but no commit, under a green gate" —
into a *repairable* case (it's in the remediable set), so `step_once` now attempts repair there instead of
halting with "produced no commit". The P0 integration test that asserted the old halt was pinned to the raw
contract path with `cfg.recovery.repair = false` (and now documents the interception). `recovery.repair=false`
restores the pre-recovery behavior exactly.

**Gate green:** `cargo fmt --all -- --check` · `cargo clippy --all-targets --all-features -- -D warnings` ·
`cargo test --workspace` all exit 0 — **67 junji tests** (was 62: +2 pure `recovery` tests, +3 repair
`FakeConnector` integrations; the `is_driver_audit_log` test gained `RECOVERY.md` cases).

## Goal & scope

Wire the first recovery behavior: **repair**. When the initial contract `classify` returns `Halt` on a
**green-gate bookkeeping miss**, instead of halting, spawn ONE fresh recovery turn (capped by `max_grants`),
re-verify the contract on disk, and advance if it's now clean — else halt for real. This makes the motivating
case (a real deliverable left uncommitted under a green gate) self-heal. Repair is on by default
(`cfg.recovery.repair`).

**In scope:**

1. **`recovery::repairable(&ContractFacts) -> bool`** (pure): `gate.passed && advanced && (!commit_made ||
   !dirty.is_empty())` — the green-gate bookkeeping misses (`marked-done-no-commit` under a green gate, and
   `dirty-with-real-deliverable`). Stall (`!advanced`) and gate-red stay terminal.
2. **`recovery::repair_prompt(phase_id, &dirty)`** — the scoped turn prompt: the gate is green and phase
   `<id>` is done, but `<paths>` are uncommitted; commit **only** the genuine deliverable as a **new commit**
   (never `--amend`); do **not** stage tool noise (`.cursor/`, `.DS_Store`) or driver files (`.junji/*.jsonl`,
   `.junji/RECOVERY.md`); then emit a one-line JSON note `{"decision","why","pointer"}`. Don't touch code or
   other phases.
3. **`recovery::parse_emitted(text) -> Option<EmittedNote>`** — the judge→anubis pattern: extract the JSON
   object span (first `{` … last `}`) into `{decision, why, pointer}`; `None` on no/!parse (mirrors
   `judge::parse_findings`). The supervisor builds the final `RecoveryNote` from it, falling back to a
   fact-derived note when the agent emitted nothing parseable.
4. **`Supervisor::repair(...)`** wired into the `Verdict::Halt` arm of `step_once` (only when
   `cfg.recovery.repair && repairable(&facts)`): a `1..=max_grants` loop that emits `Recovering`, spawns the
   recovery turn (capturing its `AgentText`), records it as a session, re-verifies the contract on disk
   (worklog ✅ + HEAD moved vs the phase's original `head_before` + gate green + clean tree), persists a
   `RecoveryNote` to `RECOVERY.md` and a ledger row carrying the `RecoveryMarker {Repair, outcome}`, and
   returns `Advanced` on a clean re-verify, else loops/halts. The recovery turn's model is
   `cfg.recovery.model` over `cfg.model` (the opaque passthrough, now wired).
5. **`RunConfig::recovery_path()`** → `working_folder/RECOVERY.md` (deferred from P2).
6. **Broaden the dirty-check exclusion** (`is_driver_audit_log`): a direct child of the working folder that
   is a `.jsonl` **or** named `RECOVERY.md` is driver-owned and excluded — so persisting the note never
   trips the re-verify (or the next phase's) clean-tree check, exactly as the `.jsonl` logs don't.
7. **Tighten the P2 `#[allow(dead_code)]`s that go live:** drop the allow on `RunConfig.recovery` and the
   struct-level allow on `RecoveryConfig` (its `repair`/`model`/`max_grants` are now read — keep a
   field-level allow only on `triage`, read in P5); switch `recovery.rs` from a module-level `#![allow]` to
   an item-level allow on just `Recoverability` (still unused until P5).
8. **`Recovering` is now emitted** (P2 added the variant + the minimal `main.rs`/`tui.rs` render arms).

**Explicitly out** (record as follow-ups; do **not** do here):
- **Triage / the anubis non-converge path** (`BuildHalted`), the `Recoverability` classifier, `FEEDBACK.md`,
  guide injection. → **P5.** P3 uses a `bool` predicate; P5 folds repair+triage into `Recoverability`.
- **The cost ceiling** (`--max-cost`/`--max-tokens`). → **P4.** P3 honors only the count cap.
- **Ticking ✅ for a forgot-to-tick phase** — that path is `!advanced`, which `classify` already routes to
  `Retry` (a fresh run re-ticks), so repair never sees it; repair only ever *commits*.
- **Amend detection in code** — "new commit, never `--amend`" is a prompt instruction; the contract
  (clean tree + gate green + commit) is the real guard (thin supervisor, re-verify on disk).
- **Richer TUI rendering** of `Recovering` (attributed colors) beyond the P2 driver-line — fine as-is.

## Port from / change

- **`recovery.rs`:** add `repairable`, `repair_prompt`, `EmittedNote` + `parse_emitted` (mirror
  `anubis/src/judge.rs::parse_findings` — span from first `{` to last `}`, serde_json, `None` on failure);
  move the `#![allow(dead_code)]` to an item-level allow on `Recoverability`.
- **`config.rs`:** add `RunConfig::recovery_path()`; drop the `RunConfig.recovery` field allow and the
  `RecoveryConfig` struct allow, add a field allow on `RecoveryConfig.triage`.
- **`supervisor.rs`:** the `Verdict::Halt` arm of `step_once` (~363) calls `self.repair(...)` when enabled +
  repairable; new `async fn repair(&self, facts, head_before, st, tx) -> Result<StepResult>`; a
  text-capturing `run_recovery_turn` (mirror `anubis_flow::agent_turn` + the judge's `AgentText`
  accumulation at `anubis/src/lib.rs:259`); broaden `is_driver_audit_log` + its unit test; **refactor
  `FakeConnector`** to a clamped sequence of per-turn behaviors `{effect, text}` so one `step_once` can
  script the phase turn then the recovery turn (keep `noop`/`with_effect` as a single repeated behavior so
  P0/P1 tests are untouched); add the P3 tests.
- **Read-only:** `anubis_flow.rs` (turn spawning), `anubis/src/judge.rs` (parse pattern), `anubis/src/lib.rs`
  (AgentText capture), `vcs.rs` (`head`, `dirty_paths`), `tui.rs`/`main.rs` (the render arm, already present).

## Approach

- **Dispatch:** in `step_once`, `Verdict::Halt(reason) => if self.cfg.recovery.repair &&
  recovery::repairable(&facts) { self.repair(facts, head_before, st, tx).await } else { Halt(reason) }`.
- **`repair` loop** (`1..=max_grants`): emit `Recovering{phase, Repair}`; `run_recovery_turn` (scoped prompt,
  `model = recovery.model.or(model)`, `ApproveAll`) → `(summary, text)`; `sessions::record(..., role
  Some("recovery"))`; re-gather facts on disk (`worklog::is_done`, `vcs::head` vs the phase's `head_before`,
  `gate::run`, filtered `dirty_paths`); `classify(&re_facts)`; build `RecoveryNote` (agent's
  `parse_emitted`, else fact fallback; `pointer` = new HEAD); `recovery::append_note` + a ledger row with
  `recovery: Some(RecoveryMarker{Repair, outcome})`; `Advanced` ⇒ clear stall + return `Advanced`, else next
  attempt; after the loop, `Halt`.
- **Ordering / the dirty trap:** `RECOVERY.md` and the recovery ledger/session rows are all driver-owned and
  excluded from the clean-tree check (step 6 broadens the predicate for `RECOVERY.md`), so persisting them
  never dirties the re-verify or the next phase. No `--amend`; the agent makes a fresh commit, re-verified on
  disk.
- **Re-verify runs the full gate** — the contract is ✅ + commit + **gate green** + clean; a commit-only
  change keeps it green, and re-running is cheap in tests (trivial `gate.sh`). Never trust the turn's
  self-report.

## Risks & mitigations

- **Same connector serves the phase turn and the recovery turn** → `FakeConnector` becomes a clamped
  sequence of behaviors; `with_turns([phase, recovery])` scripts both, single-behavior constructors repeat
  (P0/P1 tests unchanged).
- **Persisting `RECOVERY.md` dirties the re-verify** → broaden `is_driver_audit_log` to exclude it (peer of
  the `.jsonl` logs); covered by the extended predicate unit test.
- **Agent emits no parseable note** → `parse_emitted` returns `None`; the supervisor falls back to a
  fact-derived note (phase, mode, the committed paths, the new SHA) — robust, mirroring `JudgeReport`'s
  `parse_error` path. Tested both ways.
- **Infinite/over-budget repair** → the `1..=max_grants` loop (default 1) is the structural cap; a failed
  re-verify halts. (The cost ceiling is P4.)
- **Repair masking a real failure** → `repairable` requires `gate.passed`; a red gate or a stall is never
  repairable, so repair can only ever finish *bookkeeping* the gate already validated (the green-gate
  principle). The contract, not the agent, decides done.

## Tests & parity gate

Full bar (`cargo fmt --all -- --check` · `cargo clippy --all-targets --all-features -- -D warnings` · `cargo
test --workspace`) exits 0. New tests:
- **`recovery` (pure):** `repairable` truth table (green+dirty ✓, green+no-commit ✓, red ✗, `!advanced` ✗,
  clean ✗); `parse_emitted` parses a `{decision,why,pointer}` object and returns `None` on garbage.
- **`supervisor` (FakeConnector):** (1) a phase that commits its ✅ work but leaves a real file uncommitted →
  repair commits it and `step_once` returns `Advanced`, with a `RECOVERY.md` entry written; (2) a recovery
  turn that does **not** clean the tree → still-dirty re-verify → `Halt`; (3) `max_grants` respected (count
  the recovery turns); (4) the agent's emitted JSON note is persisted (vs. the fact fallback when none).

## Acceptance checklist

- [x] `repairable` + `repair_prompt` + `parse_emitted` added (pure, unit-tested).
- [x] `step_once` repairs a green-gate bookkeeping miss: recovers + advances, or halts when re-verify fails.
- [x] `max_grants` cap honored; recovery turn recorded as a session; `Recovering` emitted.
- [x] `RECOVERY.md` note persisted (agent-emitted, fact fallback) + ledger `RecoveryMarker`; `RECOVERY.md`
      excluded from the clean-tree check; `recovery_path()` added.
- [x] P2 `allow(dead_code)`s tightened (only `Recoverability` + `RecoveryConfig.triage` remain).
- [x] Full verification bar exits 0 (fmt + clippy `-D warnings` + `cargo test --workspace`).
- [x] Worklog compacted (this phase `✅`; carry-forward updated); committed per standing overrides.
