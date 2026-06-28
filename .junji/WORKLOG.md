# Recovery (junji driver) worklog

**Next action:** `/junji consolidate`

See `CONTEXT.md` (orientation/decisions/verification bar), `PLAN.md` (the strategy), and `HOW-WE-WORK.md`
(the "do the next task" protocol). **Living document — compacted as phases complete.**

Status: `⬜ pending` · `🟡 in progress` · `✅ done (compacted)`. A phase that must not auto-run (destructive,
irreversible, or needs a human decision) is flagged `🔒 gated`.

## Carry-forward decisions

_Non-obvious facts later phases depend on — populated as phases land. Keep this current; it is the memory a
fresh window inherits._

- **Cargo workspace lives in `driver/`**, not the repo root — `.junji/gate.sh` `cd`s into it. The `.junji/`
  working folder sits at the repo root (`/Users/matheusps/wpc/skills`).
- **Test seam (P0):** the contract decision is the pure `classify(&ContractFacts) -> Verdict` in
  `supervisor.rs`; drive `step_once` in tests via the test-only `FakeConnector` (now a scripted sequence —
  see the repair entry). `async-trait` is a junji `[dev-dependency]`.
- **`dirty_paths` runs unconditionally** before `classify` (a benign extra read-only `git status` on halt
  paths) — the `Verdict` is identical to the old short-circuiting sequence.
- **Dirty-check seam (P1, broadened P3):** the `step_once`/repair dirty filter is
  `.filter(|p| !is_driver_audit_log(p, working_folder_rel_to_repo(&cfg).as_deref()))` — `is_driver_audit_log`
  is **pure**: a `.jsonl` **or `RECOVERY.md`** directly inside the working folder. The contract `Verdict
  {Advanced, Retry, Halt}` is **unchanged** (recovery added a *separate* `recovery::Recoverability`).
- **Recovery types & config (P2):** `domain::RecoveryMode {Repair,Triage}` (`Copy`, `as_str()`);
  `domain::RecoveryMarker {mode, outcome}` on `RunRecord.recovery: Option<_>` (serde `default` +
  `skip_serializing_if` → non-recovery rows unchanged); `recovery::RecoveryNote {phase, mode, decision, why,
  pointer}` + `append_note` (append-only `RECOVERY.md`, header-once, **timestamp-free** — the ledger marker
  carries time). Config: `RunConfig.recovery: RecoveryConfig {repair, triage, model:Option, max_grants}`
  (`Default` repair-on/triage-off/max_grants-1; `model None ⇒ reuse phase model`, opaque); `RecoveryFileConfig`
  (`deny_unknown_fields`); `RunConfig::recovery_path()` → `.junji/RECOVERY.md`,
  `RunConfig::feedback_path()` → `.junji/FEEDBACK.md` (P5).
- **Repair wired (P3):** `step_once`'s `Halt` arm → `Supervisor::repair` when `recovery.repair &&
  recovery::repairable(facts)` (= `gate.passed && advanced && (!commit_made || !dirty.is_empty())`). Loop
  `1..=max_grants`: emit `Recovering` → `run_recovery_turn(repair_prompt, ApproveAll)` (**captures
  `AgentText`**; model = `recovery.model` over phase model) → `sessions::record(role "recovery")` → re-verify
  on disk (HEAD vs the **phase's** `head_before`; reuse `classify`) → persist `build_repair_note`
  (`parse_emitted` JSON, fact fallback) via `append_note` + `append_recovery_ledger_row(.., mode, outcome)` (a
  **separate** ledger row carrying `RecoveryMarker`) → `Advanced` or loop/`Halt`. `run_recovery_turn(prompt,
  permission)` and `append_recovery_ledger_row(.., mode, ..)` were generalized in P5 so triage reuses them.
- **Triage wired (P5) — the anubis twin of repair:** `step_once`'s `BuildHalted` arm (after recording the
  failed Build's ledger row) → `Supervisor::triage` when `recovery.triage`. Loop `1..=max_grants`: emit
  `Recovering{Triage}` → `run_recovery_turn(triage_prompt, **ApproveReads**)` (read-only — triage never
  touches code) → re-check the ceiling (`cost_ceiling_halt`; the grant is past `step_once`'s pre-turn gate) →
  pure `recovery::triage_step(ceiling, parse_triage(text))` → **Grant** `{guide,diagnosis}` ⇒
  `anubis_flow::rerun_with_guide` (Build→Seal with the diagnosis as a `anubis::Guide::Inline`) then **re-verify
  on disk** (`classify`, never anubis's `converged`); **Halt** ⇒ diagnosis to `RECOVERY.md`. Each attempt
  persists a `## P — triage` note + a `RecoveryMarker{Triage,…}` ledger row (`merge_summaries` folds
  adjudication + re-run cost). `anubis_flow::run` was split into `run` (Plan) + behavior-preserving
  `build_and_seal(carried_cost, extra_guides)`; `rerun_with_guide` passes an empty carried summary so no
  phantom Plan cost is folded. **Conservative**: only an explicit `grant:true` proceeds; decline/unreadable/
  ceiling all halt-with-diagnosis.
- **`RECOVERY.md` excluded from the clean-tree check (P3):** the driver-owned audit files (`ledger.jsonl`,
  `sessions.jsonl`, `RECOVERY.md`) all rely on the agent's `git add -A` to become tracked, then
  `consolidate`'s `git rm -r .junji/` removes them — so persisting a note never dirties a re-verify.
- **Default-behavior change (P3) — flag for P6 / ADR Consequences:** repair-on-by-default turns the old
  terminal halt "marked ✅ + no commit, green gate" into a *repairable* case (it's in the remediable set), so
  `step_once` attempts repair there now. `recovery.repair=false` restores the old halt (the P0 no-commit test
  pins this with the flag off).
- **`FakeConnector` is a scripted sequence (P3):** `FakeConnector::scripted(vec![TurnBehavior::effect(..)
  .with_text(json), ..])` — behaviors consumed in order, **last repeats**. `noop`/`with_effect` = a single
  repeated behavior (P0/P1 unchanged). **P5's triage tests drive the full anubis flow through it** —
  Plan→Build→triage→re-run→Seal, the anubis flow's *first* end-to-end coverage; a `#!/usr/bin/env bash\ntest
  -f marker` gate flips red→green to exercise steered convergence (`setup_anubis_repo` + `anubis_cfg` helpers).
- **`#[allow(dead_code)]`: none remain (P5).** P3 tightened four→two; P5 cleared both — `Recoverability` was
  **removed** (unused scaffolding the ADR never committed to; repair's bool predicate + triage's flag + the
  `BuildHalted` branch cover classification), `RecoveryConfig.triage` went live, and the stale allow on
  `SupervisorEvent::Recovering` was dropped (repair has constructed it since P3). _(Still true for any future
  inert item: junji is a binary crate, so unused `pub` items fail `clippy -D warnings`; derived
  `Clone`/`Debug` don't count as reads.)_
- **`init` writes a repo-root `.gitignore` (P1):** marker line `# --- junji: coding-agent & tool droppings
  ---`; `ensure_gitignore` is idempotent on it. The init `opts()` test helper now defaults `repo` to the
  temp working folder (was `"."`, which would write into the real cwd) — mirror that in any new init/main
  test (relevant to P4's `--max-cost`/`--max-tokens`). P6 docs must mention the `.gitignore`.
- **Cost ceiling wired (P4) — P5 triage must honor it too:** pure free fn `cost_ceiling_halt(&[RunRecord],
  Option<f64>, Option<u64>) -> Option<String>` in `supervisor.rs` (parallel to `missing_gate_halt`); sums
  ledger `cost_usd`/`tokens` (**recovery rows count**), halts on `spent >= limit`. **Cost is the preferred
  meter; tokens the fallback** (approximate — the sum of each session's `usage_update.used`; cost is precise).
  Both unset ⇒ unbounded. `step_once` reads the ledger and checks it **pre-turn** (after `missing_gate_halt`,
  before `head_before`), so enforcement is at **phase boundaries**: a turn can overshoot by one and the *next*
  pre-turn check halts (the `max_grants` cap is the within-phase floor). Flags `--max-cost`/`--max-tokens` on
  `RunArgs → Overrides → RunConfig` are **per-run launch choices, never `config.yml`** (`doctor` passes
  `None`). Triage (P5) re-checks `cost_ceiling_halt` itself before each grant (the grant is past `step_once`'s
  pre-turn gate); `triage_step` makes a reached ceiling override a grant.
- **`FEEDBACK.md` is anubis's sole writer (honored):** triage injects its diagnosis as an
  `anubis::Guide::Inline` (no file written) and persists only to `RECOVERY.md` — it never writes `FEEDBACK.md`.
- **Docs in lockstep (P6, done):** all five deltas landed in `SKILL.md`, `references/autonomous-driver.md`,
  `driver/README.md`, `driver/docs/USAGE.md` — recovery (both modes), the `recovery:` config block, the
  `--max-cost`/`--max-tokens` ceiling (halt strings quoted verbatim), `RECOVERY.md`/`FEEDBACK.md`, the
  marked-✅-no-commit default change, and the `init` `.gitignore`. Recovery had been documented nowhere.
- **`consolidate` is next (the final verb) — what it finalizes:** the deliverable is the **as-built
  ADR-0010** at `driver/docs/adr/0010-recovery-last-look-before-halt.md` — do **not** write a new file;
  reconcile its **Consequences** with what actually shipped, fold the per-phase Outcome findings (the P0–P5
  bullets above are the phase-by-phase raw material) into Consequences/design-notes, and note it
  *implemented*. Render in CONTEXT › Deliverable spec model's outline verbatim (Decision · Context · Why ·
  Considered options · Consequences). Then `git add` the finalized ADR and `git rm -r .junji/` in a **single
  commit**. Standing overrides hold: branch `feat/recovery`, commit locally, **do not push** (the human
  pushes / opens the PR).
- **Standing overrides are defaults** (branch `feat/recovery`, commit-don't-push) — confirm with the human
  before an unattended run if push behavior matters.

## Tasks

> Decomposed from `PLAN.md` / ADR-0010. One phase = one coherent, **independently-verifiable** unit, ordered
> so each depends only on earlier ones. No phase is irreversible, so none is `🔒 gated`. Verified by
> `CONTEXT.md › Verification bar` (fmt + clippy + `cargo test --workspace`); each phase adds the tests that
> prove its slice through the P0 seam.

### ✅ P0 — Build the test seam (the oracle) (2026-06-28)
Pure `classify(&ContractFacts) -> Verdict` extracted from `step_once` (behavior-preserving) + a reusable
test-only `FakeConnector`. 5 pure `classify` tests + 2 `step_once` integrations; gate green. →
`phases/phase-00-test-seam.md`.

### ✅ P1 — Companion fix: dirty check + init `.gitignore` (2026-06-28)
Dirty check now excludes **all** driver-owned `.junji/*.jsonl` via pure `is_driver_audit_log` +
`working_folder_rel_to_repo` (was ledger-only; `sessions.jsonl` slipped through — the motivating halt).
`junji init` appends a marker-guarded `.gitignore` block (`.cursor/`, `.DS_Store`) to the repo root,
non-destructive + idempotent. P0's deferred green-advance `step_once` test now lands. Gate green (56 junji
tests). → `phases/phase-01-dirty-check-gitignore.md`.

### ✅ P2 — Recovery substrate (types · config · notes · audit) (2026-06-28)
Inert data layer, no behavior wired: `domain::{RecoveryMode, RecoveryMarker}` + `RunRecord.recovery`
(serde-skipped when absent → rows byte-identical); new `recovery` module (`Recoverability {Remediable,
Terminal}`, `RecoveryNote`, append-only `RECOVERY.md` writer); the `recovery:` config block (`RecoveryConfig`,
repair-on/triage-off/max_grants-1, opaque `model`); `SupervisorEvent::Recovering`. Gate green (62 junji
tests). → `phases/phase-02-recovery-substrate.md`.

### ✅ P3 — Repair mode (default-on) + surface it (2026-06-28)
`step_once`'s `Halt` arm now calls `Supervisor::repair` when `recovery.repair && recovery::repairable(facts)`
(a green-gate bookkeeping miss): a `1..=max_grants` loop emits `Recovering`, spawns a scoped recovery turn
(captures `AgentText`; model = `recovery.model` over the phase model), re-verifies on disk (reuses
`classify`), persists a `RECOVERY.md` note (`parse_emitted`, fact fallback) + a `RecoveryMarker` ledger row,
then advances or halts. `is_driver_audit_log` broadened to exclude `RECOVERY.md`. Gate green (67 junji
tests). → `phases/phase-03-repair-mode.md`.

### ✅ P4 — Cost ceiling (`--max-cost` / `--max-tokens`) (2026-06-28)
Run-wide budget guard. `--max-cost`/`--max-tokens` flow `RunArgs → Overrides → RunConfig` (per-run, never
config; `doctor` passes `None`). Pure `cost_ceiling_halt(rows, max_cost, max_tokens)` sums every ledger row's
`cost_usd`/`tokens` (recovery rows included); `step_once` calls it **pre-turn** (right after
`missing_gate_halt`), halting on `spent >= limit`. Cost preferred, tokens fallback, unset = unbounded. Gate
green (70 junji tests). → `phases/phase-04-cost-ceiling.md`.

### ✅ P5 — Triage mode (opt-in) + surface it (2026-06-28)
`step_once`'s `BuildHalted` arm now calls `Supervisor::triage` when `recovery.triage` is on: a
`1..=max_grants` loop runs a **read-only** adjudication turn (reads `FEEDBACK.md`, emits
`{grant,diagnosis,guide}`), re-checks the cost ceiling, then conservatively (`recovery::triage_step`) either
**grants** one bounded re-run (`anubis_flow::rerun_with_guide` — Build→Seal steered by a `Guide::Inline`,
re-verified on disk by `classify`, never trusting `converged`) or **halts** with the diagnosis in
`RECOVERY.md`. `anubis_flow::run` split into Plan + behavior-preserving `build_and_seal`. `Recoverability`
removed; all `#[allow(dead_code)]` gone. Gate green (75 junji tests). → `phases/phase-05-triage-mode.md`.

### ✅ P6 — Docs in lockstep (2026-06-28)
Brought the human-facing prose into lockstep with shipped recovery (which was documented **nowhere**).
`SKILL.md` (driver-owned `RECOVERY.md`/`FEEDBACK.md` in the working-folder note; a recovery pointer in the
Autonomous-driver section), `references/autonomous-driver.md` (a new Recovery section + the safety envelope:
the honest broken-contract caveat, the pre-turn cost-ceiling halt, triage's two halts — all quoting the
shipped strings), and `driver/README.md` + `driver/docs/USAGE.md` (a Recovery subsection, the `recovery:`
config block, the `--max-cost`/`--max-tokens` ceiling, the `init` `.gitignore`, troubleshooting rows). Pure
markdown ⇒ gate green & **unchanged** (75 junji tests). → `phases/phase-06-docs-lockstep.md`.
