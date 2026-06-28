# Recovery (junji driver) worklog

**Next action:** `/junji next`

See `CONTEXT.md` (orientation/decisions/verification bar), `PLAN.md` (the strategy), and `HOW-WE-WORK.md`
(the "do the next task" protocol). **Living document — compacted as phases complete.**

Status: `⬜ pending` · `🟡 in progress` · `✅ done (compacted)`. A phase that must not auto-run (destructive,
irreversible, or needs a human decision) is flagged `🔒 gated`.

## Carry-forward decisions

_Non-obvious facts later phases depend on — populated as phases land. Keep this current; it is the memory a
fresh window inherits._

- **Cargo workspace lives in `driver/`**, not the repo root — `.junji/gate.sh` `cd`s into it. The `.junji/`
  working folder sits at the repo root (`/Users/matheusps/wpc/skills`).
- **Test seam built (P0):** the contract decision is the pure `classify(&ContractFacts) -> Verdict` in
  `supervisor.rs`; drive `step_once` in tests via the test-only `FakeConnector` (optional
  `effect: Fn(&Path)` closure to simulate the agent's work on the tree — including committing, now proven by
  the green-advance test). Reuse both for P3/P5 scenarios. `async-trait` is a junji `[dev-dependency]`.
- **`dirty_paths` runs unconditionally** before `classify` (a benign extra read-only `git status` on halt
  paths) — the `Verdict` is identical to the old short-circuiting sequence.
- **Dirty-check seam (P1):** the `step_once` dirty filter is now
  `.filter(|p| !is_driver_audit_log(p, working_folder_rel_to_repo(&cfg).as_deref()))` — `is_driver_audit_log`
  is **pure** (a `.jsonl` directly inside the working folder). When P2 reshapes `Verdict` into
  `{Remediable, Terminal}`, the dirty facts still flow in unchanged; recovery's *repair* re-verify reuses
  this same exclusion so the driver's own logs never block a recovered commit.
- **`init` writes a repo-root `.gitignore` (P1):** marker line `# --- junji: coding-agent & tool droppings
  ---`; `ensure_gitignore` is idempotent on it. The init `opts()` test helper now defaults `repo` to the
  temp working folder (was `"."`, which would write into the real cwd) — mirror that in any new init/main
  test (relevant to P4's `--max-cost`/`--max-tokens`). P6 docs must mention the `.gitignore`.
- **`FEEDBACK.md` is anubis's sole writer** — triage must feed the re-run through an anubis *guide*, never by
  writing `FEEDBACK.md`.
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

### ⬜ P2 — Recovery substrate (types · config · notes · audit)
Inert data layer, no behavior wired yet: the `recovery` module; `Verdict::{Remediable(repair|triage),
Terminal}`; the `recovery:` block in `config.yml` (`repair` default-on, `triage` opt-in, `model` opaque
passthrough → phase model, `max_grants` default 1); the append-only `RECOVERY.md` writer (the supervisor
persists an agent-emitted result); a `recovery` marker on the ledger row; the `SupervisorEvent::Recovering`
variant. Read: `config.rs`, `ledger.rs`, `supervisor.rs` (events). Verifiable: config-parse tests, a
`RECOVERY.md` write test, ledger-marker round-trip. depends_on: P0.

### ⬜ P3 — Repair mode (default-on) + surface it
Wire `classify → repair`: on a green-gate bookkeeping miss, spawn ONE fresh recovery turn (scoped prompt —
commit the deliverable / tick ✅; never stage tooling/driver files), re-verify the contract on disk, commit
via a **new commit** (never `--amend`), honor the count cap, persist the `RECOVERY.md` note + ledger marker,
and emit/render `Recovering` in the TUI. Read: `supervisor.rs`, `vcs.rs`, `tui.rs`. Verifiable (FakeConnector):
an uncommitted-deliverable phase recovers and advances; a still-dirty re-verify halts; the cap is respected;
the note is written. depends_on: P1, P2.

### ⬜ P4 — Cost ceiling (`--max-cost` / `--max-tokens`)
Run-wide, optional launch flags; sum cost/tokens across the run (from the ledger) and **pre-turn** halt with a
note when the next turn would exceed the ceiling; unset = unbounded (the account balance is the bound). Read:
`main.rs` (flags), `supervisor.rs` (the loop / pre-turn check), `ledger.rs` (cost). Verifiable: a run halts
pre-turn at the ceiling; unset imposes no limit. depends_on: P0.

### ⬜ P5 — Triage mode (opt-in) + surface it
Wire the anubis `BuildHalted` path → triage: a recovery turn reads `FEEDBACK.md`, emits a diagnosis +
decision; on concrete convergence evidence grant ONE more bounded anubis run with the diagnosis injected as an
anubis **guide** (re-enter Build, decrement `max_grants`), else halt **with the diagnosis** written to
`RECOVERY.md`. Conservative by default; never writes `FEEDBACK.md`; never exceeds `max_grants` or the cost
ceiling; never declares done. Read: `anubis_flow.rs` (`BuildHalted` ~158–177), `crates/anubis` (guides,
`Verdict`), `supervisor.rs`. Verifiable (FakeConnector + simulated non-converge): one steered re-run or a
diagnosed halt; cap + ceiling enforced. depends_on: P2, P3, P4.

### ⬜ P6 — Docs in lockstep
Update the prose ADR-0010 lists: `skills/junji/references/autonomous-driver.md` (halt conditions + recovery),
`skills/junji/SKILL.md` (working-folder list gains `RECOVERY.md`; note recovery), `driver/README.md`,
`driver/docs/USAGE.md`, and the config reference. (`consolidate` later finalizes ADR-0010 itself.) Verifiable:
docs match shipped behavior; the gate stays green. depends_on: P0–P5.
