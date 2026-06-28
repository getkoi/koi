# Recovery (junji driver) — context

**Stable.** Skeleton laid by `begin`; filled by `plan`, which promotes the load-bearing facts up from
`PLAN.md`. Edited later only when a *locked decision* genuinely changes (rare; record the change under
"Standing overrides"). A fresh execution window reads this first to absorb the whole frame.

## What this is

Adding **recovery** to the junji driver's supervisor — an intelligent "last look" that intercepts *remediable*
post-phase halts (an uncommitted deliverable; an `anubis` loop that ran out of budget) and resolves them with
a bounded, re-verified agent turn, instead of stopping for a human. Rust, in `driver/crates/junji` with small
touches to `anubis`. Full rationale in `PLAN.md`; design of record in
`driver/docs/adr/0010-recovery-last-look-before-halt.md`; domain glossary (the `Recovery` term) in
`driver/CONTEXT.md`.

## Locked decisions

The settled choices from grilling, in **binding fact-form** — each a decision later phases must not
relitigate. Rationale lives in `PLAN.md › Key decisions`; CONTEXT wins for execution, PLAN for the why.

- **Architecture:** recovery is **supervisor-level and orthogonal to `flow`**; the post-turn verify path
  becomes one `classify → delegate → verify` seam, replacing today's five scattered `return Halt` sites. It
  is *not* inside anubis.
- **Trust model:** classification is **mechanical** (deterministic facts only); judgment lives in **one fresh
  agent turn**; its output is **re-verified on disk**. The supervisor stays thin. "done" = ✅ + a new commit +
  gate green, decided by git and the gate — never the agent's self-report.
- **Two modes (by gate state):** **repair** (gate green — commit a left-behind deliverable or tick ✅, allowed
  only under `gate green ∧ commit made`; a **new commit**, never `--amend`) and **triage** (anubis
  non-converged — read `FEEDBACK.md`, grant ONE more bounded anubis run with the diagnosis injected as an
  anubis *guide*, else halt-with-diagnosis). Triage never touches code and **never declares done — only the
  gate does**.
- **Guards:** conservative by default (halt-with-diagnosis unless concrete convergence evidence); **count
  cap** `max_grants` (default 1); an optional **run-wide cost ceiling**. Recovery may extend budget, never
  grant "done".
- **Rollout & config:** `repair` **on by default**, `triage` **opt-in**. Config lives in a `recovery:` block
  in `config.yml` (flow-independent → NOT `anubis.yml`): `repair`, `triage`, `model`, `max_grants`.
  `recovery.model` is an **opaque passthrough** defaulting to the phase model — the driver never names or
  ranks models.
- **Cost ceiling:** run-wide, optional, set by **launch flags** `--max-cost` (USD) / `--max-tokens` (a
  per-run choice → flag, not config; matches `--allow-gated`/`--once`). Checked **pre-turn**; halt-with-note
  when the next turn would exceed it. USD is agent-reported (enforceable only when reported) → tokens are the
  fallback → the count cap is the floor.
- **Notes:** a driver-owned, append-only **`RECOVERY.md`** (the agent emits a structured result; the
  supervisor persists it — the judge→anubis pattern). The ledger row gains `recovery: {mode, outcome}`; the
  recovery turn is recorded in `sessions.jsonl`. A new `SupervisorEvent::Recovering` surfaces it in the TUI.
  `consolidate` removes `RECOVERY.md`; git history is the archive.
- **Companion bug fix (ships with this):** the dirty check excludes **all** driver-owned `.junji/*.jsonl`
  (today only `ledger.jsonl` is excluded — `sessions.jsonl`, added in ADR-0009, was missed: the literal cause
  of the motivating halt); `junji init` writes a `.gitignore` for tool noise (`.cursor/`, …).
- **Scope boundary — terminal halts stay terminal:** gated (human), missing `gate.sh` (planning gap), agent
  error, single-turn gate-red (that is anubis's job, not recovery's), stall-after-retry. Recovery engages
  only on the remediable set {marked-done-no-commit, dirty-with-real-deliverable, anubis-non-converged}.

## Verification bar (load-bearing — this is how "done" is decided)

"Done" is commands that exit 0, never a judgment call. Run all of these in step 5 of every phase; mirrored in
`.junji/gate.sh`. The Cargo workspace is in `driver/` (the gate script `cd`s there).

- **Language / repo gates:** `cargo fmt --all -- --check` · `cargo clippy --all-targets --all-features -- -D
  warnings` · `cargo test --workspace`.
- **Correctness oracle:** the **test suite is the oracle** — this is a feature, not a port, so no
  differential/golden check applies. Recovery is made deterministically testable through a **`FakeConnector`**
  (impl of `acp_connector::AgentConnector`) plus a pure **`classify(facts) → Verdict`** function, so
  classification, the guards (count cap / cost ceiling), the repair/triage decisions, the dirty-check fix,
  `recovery:` config parsing, and `RECOVERY.md` persistence are all unit-testable **without spawning a real
  agent**. **P0 builds this seam** — it does not exist yet (supervisor tests today cover only
  `missing_gate_halt`); until then any recovery test fails closed, holding the gate red.
- **Commit hygiene:** conventional commits, scope `junji` / `anubis` / `driver`.

## File map

- **Change:** `driver/crates/junji/src/` — `supervisor.rs` (the verify→halt seam; classification; recovery
  dispatch + re-verify), `config.rs` (`recovery:` block + ceiling plumbing), `anubis_flow.rs` (triage
  re-entry + guide injection), `ledger.rs` (recovery marker), `sessions.rs` (recovery turn), `vcs.rs` +
  `init.rs` (dirty-check fix + `.gitignore`), `tui.rs` (`Recovering` event), `main.rs`
  (`--max-cost`/`--max-tokens`). New: a `recovery` module + the `RECOVERY.md` writer.
- **Reuse (shape only — do not redesign):** `acp-connector`'s `AgentConnector` trait + `TurnRequest` /
  `TurnSummary`; `anubis`'s `Verdict`, guides, and `FEEDBACK.md` (**anubis is its sole writer** — recovery
  feeds the re-run via a *guide*, it never writes `FEEDBACK.md`).
- **Leave untouched:** the contract definition (✅ + commit + gate green); gated handling; the gate's
  authority as the only thing that can say "done".
- **Fixtures:** temp git repos + a fake connector (follow the existing pattern — `vcs.rs` tests already drive
  real temp git repos).

## Deliverable spec model

How `consolidate` renders the final document — detected from the host repo's native convention, recorded here
as data so a headless window reproduces it.

- **Format:** **ADR** — the repo's native convention (`driver/docs/adr/`; there is no `specs/` dir).
- **Section outline (authoritative — `consolidate` follows THIS verbatim):**
  1. `Decision` — what was built, in fact-form.
  2. `Context` — the problem and the load-bearing invariant it had to respect.
  3. `Why` — the reasoning that survived grilling.
  4. `Considered options` — alternatives and why each was rejected.
  5. `Consequences` — what shipped, reconciled with reality; new config/flags/artifacts; invariants preserved.
- **Location:** `driver/docs/adr/`.
- **Filename:** `0010-recovery-last-look-before-halt.md` — `consolidate` **finalizes the existing ADR-0010**
  (reconcile Consequences with what actually shipped, fold in findings/gotchas from the phase Outcomes, note
  it implemented), rather than writing a new file. The design ADR already exists; the deliverable is the
  as-built ADR. **Never `SPECIFICATION.md`.**

## Standing overrides

Durable user directives that outrank the default protocol. Honor verbatim in every window.

- **Branch:** `feat/recovery` — all phases commit here. _(Default set by `plan`; change here if preferred.)_
- **Push policy:** commit per phase **locally**; **do not push automatically** — the human pushes / opens the
  PR (matches the repo's PR-based flow; safe for unattended runs). _(Default; change here if preferred.)_
- **Never weaken the gate or the contract** to make recovery "succeed" — a recovery that can't re-verify
  green halts for real.

## Code style & commits

- Rust 2021, workspace in `driver/`. Match the surrounding style; module/item doc-comments (`//!`, `///`) as
  in the existing crates. Must be `cargo fmt`-clean and `cargo clippy -D warnings`-clean.
- Conventional commits, e.g. `feat(junji): add recovery classification seam`,
  `fix(junji): exclude sessions.jsonl from the dirty check`.
