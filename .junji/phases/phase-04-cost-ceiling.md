# Phase 04 — Cost ceiling (`--max-cost` / `--max-tokens`)

Status: ✅ done (2026-06-28)

> A phase plan is a **contract**, not prose. Write it in step 3 of `next`, before touching code. Fill
> **Outcome** in step 6, on completion. When the driver runs the opt-in `anubis` flow, this plan is the
> **spec** the self-correction loop converges against — its **Explicitly out** list is the scope guard.

## Outcome

Shipped the run-wide cost ceiling (ADR-0010's third guard, beside the `max_grants` count cap and the
conservative default). Two optional launch flags — `--max-cost <USD>` and `--max-tokens <u64>` — flow
`RunArgs → Overrides → RunConfig` as per-run choices (never `config.yml`, mirroring `--allow-gated` /
`--once`); `doctor` passes both `None`. A new pure `cost_ceiling_halt(rows, max_cost, max_tokens) ->
Option<String>` sums every ledger row's `cost_usd` / `tokens` (recovery rows included — they are ordinary
rows here) and returns a halt reason when a configured ceiling is **reached** (`spent >= limit`); cost is the
preferred meter, tokens the fallback, both unset ⇒ unbounded. `step_once` reads the ledger and consults it
**immediately after `missing_gate_halt`, before `head_before` / the turn** — so the budget is enforced at
phase boundaries and a turn is never started past it. Key finding, flagged honestly: the ceiling is checked
*pre-turn* against already-recorded spend, so a single turn can overshoot and the **next** phase's pre-turn
check is what halts (we cannot know a turn's cost before running it) — the `max_grants` cap is the only
*within-phase* floor. Tokens is an **approximate** meter (the sum of each session's reported
`usage_update.used`); cost is precise. Gate green (fmt + clippy `-D warnings` + `cargo test --workspace`):
**70 junji tests** (was 67; +2 pure ceiling tests, +1 pre-turn integration that also proves recovery rows
count and that no ledger row is appended when it halts).

## Goal & scope

**In scope:**
- `--max-cost <f64>` (USD) and `--max-tokens <u64>` launch flags on `run` (`main.rs` `RunArgs`), threaded
  through `config::Overrides` into `RunConfig` (per-run, like `allow_gated` / `run_once`; `doctor` sets both
  `None`).
- A pure `cost_ceiling_halt(&[RunRecord], Option<f64>, Option<u64>) -> Option<String>` in `supervisor.rs`:
  sum `cost_usd` / `tokens` across the rows; halt when a set ceiling is reached. Cost preferred, tokens
  fallback, unset ⇒ no limit.
- Wire it into `step_once` **pre-turn** (read the ledger, check, halt before any turn), right after the
  missing-gate halt.
- Tests: pure (unset = unbounded; cost preferred; tokens fallback; `None` fields contribute 0) + one
  integration proving the halt is pre-turn (no ledger row appended; a seeded recovery row counts).

**Explicitly out:**
- **Triage** (P5) and any change to repair (P3) — recovery *modes* are untouched; this only adds a guard
  *around* the loop.
- A **config.yml `recovery.max_cost`** key — the ceiling is a per-run launch choice by locked decision, not
  a committed setting. No `RecoveryFileConfig` / `ProjectConfig` change.
- **Predictive / mid-turn enforcement** — no estimating the next turn's cost, no aborting a turn in flight.
  Enforcement is at phase boundaries only.
- **Per-phase or per-mode budgets** — the ceiling is run-wide (the whole ledger), full stop.
- Changing what `tokens` *means* or how cost is reported — we sum what the ledger already carries.
- TUI surfacing of remaining budget — out of scope; the halt reason is the only surface.

## Port from / change

- `crates/junji/src/main.rs` — `RunArgs` (add the two `#[arg(long)]` flags ~line 110–149); the `Command::Run`
  `Overrides { … }` literal (~225) and the `Command::Doctor` one (~247, both `None`).
- `crates/junji/src/config.rs` — `RunConfig` struct (~9), `Overrides` struct (~229), the `resolve()`
  `RunConfig { … }` literal (~270); test helpers `cfg()` (~293) and `overrides_in()` (~318).
- `crates/junji/src/supervisor.rs` — add `cost_ceiling_halt` (beside `missing_gate_halt` ~695); call it in
  `step_once` after the missing-gate check (~236); test helpers `cfg_with_working_folder` (~804) /
  `cfg_in_repo` (~1027).
- `crates/junji/src/tui.rs` — test helper `cfg_for` (~1808) gains the two fields.
- `crates/junji/src/ledger.rs` — `ledger::read` / `RunRecord` are the source of the sum (read only; no
  change).

## Approach

- **Meters:** `cost_usd: Option<f64>` summed via `filter_map` (preferred); `tokens: Option<u64>` summed via
  `filter_map` (fallback). `None` fields contribute nothing. Comparison is `spent >= limit` (reached ⇒
  halt) — `>=`, not `==`, so no `clippy::float_cmp`.
- **Purity seam:** the summation + threshold is the free fn `cost_ceiling_halt` (parallel to
  `missing_gate_halt`, also `-> Option<String>`); the I/O (`ledger::read`) stays in `step_once`. That keeps
  the budget logic unit-testable without a ledger file, the seam this project favors.
- **Placement:** pre-turn, with the other preconditions (after `missing_gate_halt`, before `head_before`),
  so a halt costs zero turns. The ledger is the cross-process accumulator (the autonomous driver spawns a
  fresh process per phase), so the sum is genuinely run-wide across the whole project.
- **No new deps.** Flags are plain `Option<f64>` / `Option<u64>` via clap's `FromStr`.

## Risks & mitigations

- **Misread as predictive ("never exceed").** → It can't be: a turn's cost is unknown until it runs. Documented
  as phase-boundary enforcement (overshoot by at most one turn; `max_grants` is the within-phase floor) in the
  Outcome, the carry-forward, and the halt message wording.
- **Token sum looks authoritative but is approximate** (sum of per-session `usage_update.used`). → Cost is the
  preferred meter; tokens are explicitly the *fallback*; flagged honestly (HOW-WE-WORK › report metrics
  honestly). The message says "tokens", cost says "$".
- **A test could pass even if the check were post-turn** (a halt is a halt). → The integration asserts the
  ledger row count is *unchanged* after `step_once`, which is only true if the turn never ran (the turn path
  always appends a row) — a direct pre-turn proof.
- **New fields break every `RunConfig`/`Overrides` literal.** → Enumerated in *Port from*; the compiler is the
  checklist (no `..Default::default()` shortcut exists for these structs).

## Tests & parity gate

`CONTEXT.md › Verification bar` in full: `cargo fmt --all -- --check` · `cargo clippy --all-targets
--all-features -- -D warnings` · `cargo test --workspace`. New junji tests:
- `cost_ceiling_halt`: `unset_ceilings_impose_no_limit` (both `None`, large spend ⇒ `None`);
  `cost_is_preferred_then_tokens_is_the_fallback` (cost reached ⇒ cost msg; tokens reached with cost unset ⇒
  tokens msg; under-limit ⇒ `None`; `None`-valued rows contribute 0).
- `step_once_halts_pre_turn_at_the_cost_ceiling` — seed `ledger.jsonl` (incl. one `recovery: Some(...)` row)
  summing past `max_cost`; assert `Halt` carrying "cost ceiling" **and** `ledger::read(...).len()` unchanged
  (the turn never ran). "Unset ⇒ unbounded" needs no new integration test — every existing `step_once` test
  already runs with both ceilings `None`.

## Acceptance checklist

- [x] `--max-cost` / `--max-tokens` parse on `run`, thread to `RunConfig`; `doctor` passes `None`.
- [x] `cost_ceiling_halt` is pure, cost-preferred/token-fallback, unset ⇒ unbounded; wired pre-turn in
      `step_once`.
- [x] Full verification bar exits 0 (language gates + the test-suite oracle + repo gates) — 70 junji tests.
- [x] Worklog compacted (this phase `✅`; carry-forward updated); committed per standing overrides.
