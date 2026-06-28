# Phase 05 — Triage mode (opt-in) + surface it

Status: ✅ done (2026-06-28)

> A phase plan is a **contract**, not prose. Write it in step 3 of `next`, before touching code. Fill
> **Outcome** in step 6, on completion.

## Outcome

Shipped **triage**, the second recovery mode — the anubis-non-converged twin of repair. When `flow: anubis`
exhausts its Build budget with the gate still red, `step_once`'s `BuildHalted` arm (after recording the
failed Build's ledger row) calls `Supervisor::triage` if `recovery.triage` is on. Triage mirrors repair's
`1..=max_grants` loop: emit `Recovering{Triage}` → run a **read-only** (`ApproveReads`, so it cannot touch
code) adjudication turn that reads `FEEDBACK.md` and emits a JSON `{grant, diagnosis, guide}` → re-check the
cost ceiling (the grant is past `step_once`'s pre-turn gate, so triage re-enforces P4's `cost_ceiling_halt`
itself) → the pure, conservative `recovery::triage_step` decides: **Grant** re-enters Build→Seal steered by
the diagnosis as a `Guide::Inline` (`anubis_flow::rerun_with_guide`) and **re-verifies the contract on disk**
via `classify` — anubis's `converged` is never trusted as "done"; **Halt** (decline / unreadable / ceiling)
writes the diagnosis to `RECOVERY.md` and stops. Each attempt persists a `## P — triage` note + a
`RecoveryMarker{Triage,…}` ledger row (adjudication + re-run cost merged).

Key structural finding: the granted re-run needed the **post-Plan** half of the anubis flow (Build *and*
Seal — a converged Build still leaves the phase un-✅'d and uncommitted), so `anubis_flow::run` was split into
`run` (Plan) + a behavior-preserving `build_and_seal(carried_cost, extra_guides, …)`; the re-run calls it
with an empty carried summary so no phantom Plan cost is folded. This also gave the anubis flow its **first
end-to-end test coverage** (it had none) — the three triage integrations drive Plan→Build→(triage)→re-run via
the scripted `FakeConnector` against a real bash gate (a `test -f marker` gate flips red→green to exercise the
steered-convergence path). **`Recoverability` was removed** (not used): the ADR never committed to it, and
repair's bool predicate + triage's config flag + the `BuildHalted` branch cover classification — so **both**
remaining `#[allow(dead_code)]` are gone (the other, `RecoveryConfig.triage`, went live), plus the stale allow
on `SupervisorEvent::Recovering` (repair has constructed it since P3). Gate green (fmt + clippy `-D warnings`
+ `cargo test --workspace`): **75 junji tests** (was 67… 70; +5: 2 pure `recovery` + 3 triage integrations),
anubis 24, acp-connector 11.

## Goal & scope

**In scope:**
- Wire the anubis **`BuildHalted`** path (non-convergence) → **triage** when `recovery.triage` is on. The
  `step_once` BuildHalted arm still records the failed Build's ledger row, then — instead of halting — calls
  `Supervisor::triage`.
- `Supervisor::triage(phase, head_before, st, tx)` — mirrors the P3 repair loop (`1..=max_grants`): emit
  `Recovering{phase, Triage}` → run a **read-only** adjudication turn (`ApproveReads`, model = `recovery.model`
  over phase model) that reads `FEEDBACK.md` and emits a JSON decision → parse → **re-check the cost ceiling**
  (the granted run is past `step_once`'s pre-turn gate) → conservatively decide: grant ⇒ re-enter Build→Seal
  with the diagnosis as a guide and re-verify on disk (advance / loop / halt); decline / unreadable / ceiling
  ⇒ halt with the diagnosis written to `RECOVERY.md`.
- `recovery.rs`: `triage_prompt(phase_id, feedback_path)`, `TriageDecision {grant, diagnosis, guide}` +
  `parse_triage` (judge→anubis span parse), and the **pure** `triage_step(ceiling, decision) -> TriageStep
  {Grant{guide,diagnosis} | Halt{diagnosis}}` (conservative: ceiling overrides; grant only on explicit
  `grant:true`; unreadable ⇒ halt). **Remove `Recoverability`** (+ its `allow(dead_code)`) — unused
  scaffolding the ADR never commits to; repair's bool predicate + triage's flag cover classification.
- `anubis_flow.rs`: extract `build_and_seal(cfg, conn, phase, acfg, carried_cost, extra_guides, tx)` from
  `run()` (the post-Plan body, **byte-for-byte** cost math preserved), have `run()` call it with the Plan
  summary + `&[]`, and add `pub(crate) rerun_with_guide(...)` = `build_and_seal(.., &TurnSummary::default(),
  &[Guide::Inline(diagnosis)], ..)`. `build()` gains an `extra_guides: &[anubis::Guide]` param. Add
  `ActsOutcome::summary()`.
- `config.rs`: `RunConfig::feedback_path()` (used by anubis_flow + the triage prompt; kills a magic string).
- Drop the last `#[allow(dead_code)]`: `RecoveryConfig.triage` goes live (read in the BuildHalted arm).

**Explicitly out:**
- Any change to **repair** (P3) beyond generalizing the two shared helpers (`run_recovery_turn` gains a
  `permission` param; `append_recovery_ledger_row` gains a `mode` param). Repair's behavior is unchanged.
- **Triage writing `FEEDBACK.md`** — forbidden (anubis's sole writer); the diagnosis is injected as a
  `Guide::Inline`, no file written. Triage writes only `RECOVERY.md` (+ its ledger rows).
- **Triage declaring "done"** — the granted re-run is always re-verified by `classify` on disk (the gate is
  the arbiter), never anubis's `converged`.
- **A `config.yml` cost key / new flags** — the ceiling is P4's launch flags; reused, not re-plumbed.
- **TUI/headless polish** beyond the already-wired `Recovering` event (P2) and `RecoveryMode::Triage`.
- **Triage under the single-turn flow** — a no-op there by construction (only the anubis `BuildHalted` path
  reaches it).

## Port from / change

- `crates/junji/src/anubis_flow.rs` — `run()` (46–132), `build()` (183–284, gains `extra_guides`),
  `ActsOutcome` (27–36). Extract `build_and_seal` + add `rerun_with_guide`.
- `crates/junji/src/supervisor.rs` — the `BuildHalted` arm (~262–283); add `triage`; generalize
  `run_recovery_turn` (~497) + `append_recovery_ledger_row` (~538); import `domain::Phase`.
- `crates/junji/src/recovery.rs` — remove `Recoverability` (76–88); add `triage_prompt` / `TriageDecision` /
  `parse_triage` / `triage_step` / `TriageStep`.
- `crates/junji/src/config.rs` — add `RunConfig::feedback_path()`; drop `RecoveryConfig.triage`'s allow.
- Read-only refs: `crates/anubis/src/{guide.rs (Guide::Inline), verdict.rs (Verdict)}`.

## Approach

- **Mirror repair.** Triage is the BuildHalted twin of repair: same `Recovering` event, same per-attempt
  RECOVERY.md note + ledger row, same on-disk re-verify via `classify`. The difference is the *action* —
  repair commits; triage grants one more bounded anubis run (Build→Seal with a `Guide::Inline`).
- **Conservative core, pure.** `triage_step` is a pure function: ceiling reason overrides; otherwise grant
  only on an explicit `grant:true`; an unreadable/declined decision halts with the diagnosis. The `max_grants`
  cap is the loop bound (structural), the ceiling is `cost_ceiling_halt` (P4) re-evaluated before each grant.
- **Honest done.** The granted re-run's `converged` is *not* trusted; `classify(re_facts)` on disk decides
  advance vs. halt — so triage "extends budget, never grants done."
- **Behavior-preserving extraction.** `build_and_seal` is `run()`'s body verbatim with the Plan summary passed
  in as `carried_cost`; `run()` becomes Plan + `build_and_seal(carried=plan, extra=&[])`. The re-run passes
  `carried = TurnSummary::default()` so no phantom Plan cost is folded.

## Risks & mitigations

- **Refactoring the (untested) anubis flow breaks the normal path.** → The extraction is a verbatim move
  (same cost math); the new triage tests are the anubis flow's *first* end-to-end coverage (both converge and
  non-converge), and clippy/compile guard the seam.
- **Triage spends past the ceiling** (the grant is past the pre-turn gate). → Triage calls `cost_ceiling_halt`
  itself before every grant; `triage_step` makes the ceiling override a grant. Tested.
- **Granting on ambiguity** (the whole point of "conservative"). → `triage_step` grants *only* on
  `grant:true`; `None`/decline ⇒ halt-with-diagnosis. Pure-tested.
- **A lingering `FEEDBACK.md` dirties the re-verify.** → On a converged re-run `build_and_seal` removes it
  before Seal (existing behavior); a non-converged re-run halts before re-verify matters.

## Tests & parity gate

Full `CONTEXT.md › Verification bar`: `cargo fmt --all -- --check` · `cargo clippy --all-targets
--all-features -- -D warnings` · `cargo test --workspace`. New junji tests:
- **Pure:** `parse_triage_reads_grant_decline_or_none`; `triage_step_is_conservative_and_the_ceiling_overrides`
  (grant→Grant; decline→Halt(diagnosis); None→Halt; ceiling Some→Halt even on a grant).
- **Integration (FakeConnector scripts the act sequence; a real bash gate):**
  - `triage_halts_with_a_diagnosis_when_it_declines` — always-red gate, `grant:false` ⇒ Halt + a
    `## P0 — triage` note; phase still ⬜, no commit.
  - `triage_grants_one_steered_rerun_then_advances` — gate flips red→green via a marker the *re-run* coder
    writes; `grant:true` ⇒ Build→Seal converges, `classify` advances; note + Triage ledger row present.
  - `triage_grants_at_most_max_grants_then_halts` — always-red gate, `grant:true`, `max_grants:1`: exactly one
    grant then a "could not resolve … after 1 grant" halt.

## Acceptance checklist

- [x] BuildHalted + `recovery.triage` ⇒ `Supervisor::triage`; off ⇒ the old halt (unchanged).
- [x] Triage is conservative, ceiling- and cap-bounded, never writes `FEEDBACK.md`, never trusts `converged`.
- [x] `Recoverability` removed; both former `allow(dead_code)` gone (+ the stale `Recovering` one).
- [x] Full verification bar exits 0 (language gates + the test-suite oracle + repo gates) — 75 junji tests.
- [x] Worklog compacted (this phase `✅`; carry-forward updated); committed per standing overrides.
