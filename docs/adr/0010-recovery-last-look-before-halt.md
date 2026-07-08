# 0010 — Recovery: an intelligent last look before a halt becomes final

Status: accepted — **implemented** on `feat/recovery` across seven phases (P0–P6, 2026-06-28). Depends on
[0004](0004-autonomous-by-default.md) (the halt model) and [0006](0006-anubis-self-correction-harness.md)
(the anubis loop + budget); glossary in [`driver/CONTEXT.md`](../../CONTEXT.md) (the *Recovery* term + its
three ambiguity guards).

## Decision

Insert a **recovery** step between detecting a contract violation and returning a final halt. After producing
a phase's work, the supervisor gathers the contract facts (advanced, commit made, gate state, dirty paths,
anubis verdict) and **classifies** the outcome into `Clean → Advanced`, `Remediable → recover`, or
`Terminal → Halt`. A remediable verdict spawns **one fresh agent turn** — the same untrusted-subprocess
pattern the supervisor already uses for phase work — and then **re-verifies the contract on disk**. Recovery
has two modes, split by gate state:

- **repair** (gate **green**, bookkeeping unfinished): the turn commits a left-behind deliverable or ticks a
  phase that the gate already proved done. It acts on the tree; a **new commit**, never `--amend`. Ticking ✅
  is permitted **only** under `gate green ∧ commit made` — it *transcribes* what the gate decided, it does
  not decide "done".
- **triage** (anubis **non-converged**): the turn reads `FEEDBACK.md`, diagnoses *why* the loop didn't
  converge, and either grants **one** more bounded anubis run (its diagnosis handed in as a *guide*) or halts
  **with a written diagnosis** instead of the terse `not-converged`. It never touches code.

Recovery is **conservative by default** (halt-with-diagnosis unless concrete evidence warrants another
attempt), bounded by a **count cap** (`max_grants`, default 1) and the run's optional **cost ceiling**, and it
may extend the budget but **never declares "done" — only the gate does**. `repair` ships **on by default**;
`triage` is **opt-in**. The recovery model is an **opaque passthrough** (`recovery.model`, defaulting to the
phase model); the driver never names or ranks models.

## Context

Today every verification failure in `step_once` becomes a `Halt` at one of five scattered return sites — even
the trivial ones. The motivating case: a phase whose **gate was green** and **commit was made** halted because
the working tree was dirty, naming `.junji/sessions.jsonl`, `.cursor/`, and `README.md`. That one error
bundled three unrelated causes — the driver's *own* session-log write (the dirty check excludes `ledger.jsonl`
but not `sessions.jsonl`), editor noise that belongs in `.gitignore`, and one genuinely uncommitted
deliverable. An unattended run should not stop a human for any of these; the first two aren't even the agent's
fault. But the naive fix — "an agent that commits whatever's dirty" — would write editor noise and the
driver's own audit file into project history and mask the dirty-check bug forever.

The hard constraint is the load-bearing invariant from every connector ADR and reaffirmed in
[0004](0004-autonomous-by-default.md)/[0006](0006-anubis-self-correction-harness.md): **"done" = ✅ + a new
commit + gate green, decided by git and the gate, never the agent; the supervisor carries no
work-intelligence.** Any recovery mechanism must not become a second, trusted brain that can pass work the
gate rejects.

## Why

- **Classify mechanically, delegate the judgment, verify on disk.** Classification reads only deterministic
  facts (green/red, dirty, advanced). The judgment lives in a *fresh agent turn*, and its output is
  re-verified against the same contract — never trusted. This is the existing untrusted-subprocess discipline
  applied to the failure path, so the supervisor stays thin and the invariant survives intact.
- **The green-gate principle keeps repair safe.** A green gate is objective proof the *code* is correct, so
  the only things left to fix are *bookkeeping* — mechanical, cheap to re-verify, and impossible to use to
  pass bad code. Repair lives entirely there.
- **Triage extends, never grants.** Granting another anubis run is a *resource* decision — the same shape as
  the judge's "veto → another iteration" in [0006](0006-anubis-self-correction-harness.md). Flipping a red
  gate to converged is a *correctness* decision, and triage cannot make it. The conservative-only rule that
  let the judge coexist with "never a judgment call" is exactly what lets triage coexist with it too.
- **An optional guard can't be the only guard.** Unattended, the real control is the conservative default; the
  count cap (default 1) is the structural floor that holds even with no cost ceiling set and an agent that
  reports no cost; the cost ceiling is the economic ceiling on top; the account balance is the ultimate finite
  bound. Layered, not single-point.
- **Repair-default-on / triage-opt-in mirrors how anubis shipped.** Repair is cheap, safe, and *is* the
  motivating halt, so it earns default-on (the autonomy ethos of [0004](0004-autonomous-by-default.md)).
  Triage spends real budget, so it ships behind a flag to de-risk rollout, exactly as the anubis loop did.

## Considered options

- **Blindly commit the dirty tree** — rejected: commits editor/driver noise into project history and hides the
  dirty-check bug. The motivating example is precisely where this does the wrong thing.
- **Recovery as trusted supervisor code (parse `FEEDBACK.md` and commit in-process, no agent turn)** —
  rejected: puts work-intelligence in the supervisor, breaking the thin-supervisor invariant; a good diagnosis
  needs an LLM, and a hand-rolled committer can't generalize across repos.
- **Recovery fixes a red gate by writing code itself** — rejected: that is anubis. Recovery triages whether to
  spend more anubis budget; it does not become a second coder.
- **Unbounded triage retries** — rejected: defeats the very budget anubis exists to enforce; an unattended
  loop would drain the account on optimistic "one more run".
- **Let recovery promote work to "done" when it looks close** — rejected: reintroduces the judgment call
  [0006](0006-anubis-self-correction-harness.md) spent its whole design removing.
- **Put recovery config in `anubis.yml`; keep notes in `WORKLOG.md`** — rejected: repair is flow-independent
  (single-turn phases leave dirty trees too), so config belongs in `config.yml`; and `WORKLOG.md` is compacted
  (notes get trimmed), forward-looking, and agent-owned.

## Consequences

Built on `feat/recovery` in **seven independently-verified phases (P0–P6)**, each gated by `cargo fmt --all --
--check` · `cargo clippy --all-targets --all-features -- -D warnings` · `cargo test --workspace` (final suite:
75 junji + 24 anubis + 11 acp-connector tests). What shipped, reconciled with the design:

- **The verification seam (P0).** The post-turn contract check was extracted from `step_once` into a **pure**
  `classify(&ContractFacts) -> Verdict {Advanced | Retry | Halt}` — behavior-preserving (exact check order and
  halt messages), and the property that makes the whole feature deterministically testable. Recovery hangs off
  the `Halt` arm (repair) and the anubis `BuildHalted` arm (triage). The designed three-way `Recoverability`
  enum was **built inert (P2) then removed (P5)** as unused scaffolding: repair is gated by a pure bool
  predicate `recovery::repairable(&facts)` and triage by the `recovery.triage` flag — together with the two
  arms these cover the classification without a dedicated type, and nothing depended on the enum.
- **Recovery is supervisor-level and orthogonal to `flow`.** *repair* (P3, default-on) handles a green-gate
  bookkeeping miss; *triage* (P5, opt-in) handles anubis non-convergence and is a no-op under `single-turn`.
  Both run a `1..=max_grants` loop: emit `SupervisorEvent::Recovering` → spawn one scoped agent turn →
  **re-verify the contract on disk via the same `classify`** (never the agent's self-report, never anubis's
  `converged`) → persist a note + a ledger row → advance or halt. repair's turn runs `ApproveAll` and commits a
  genuine deliverable (a **new commit**, never `--amend`); triage's turn runs **read-only** (`ApproveReads`),
  reads `FEEDBACK.md`, and — conservatively, only on an explicit grant — hands its diagnosis to one more
  bounded anubis run as a `Guide::Inline` (it never writes `FEEDBACK.md`). To reuse Build→Seal for the granted
  re-run, `anubis_flow::run` was split into Plan + a behavior-preserving `build_and_seal`, which also gave the
  anubis flow its first end-to-end test coverage.
- **`recovery:` block in `config.yml` (P2).** `RecoveryConfig { repair: true, triage: false, model: <opaque,
  default = phase model>, max_grants: 1 }`, parsed from a `deny_unknown_fields` file form. Flow-independent, so
  not in `anubis.yml` — as the design argued.
- **Run-wide cost ceiling: `--max-cost` (USD) / `--max-tokens` (P4).** Per-run launch flags (never config),
  threaded `RunArgs → Overrides → RunConfig` to match `--allow-gated`/`--once`. A pure `cost_ceiling_halt` sums
  the ledger (recovery rows included) and halts **pre-turn** once spend ≥ the ceiling; cost is the preferred
  meter, tokens the fallback, both unset ⇒ unbounded. As-built honesty: enforcement is at **phase boundaries**
  — the check is pre-turn against already-recorded spend, so a single turn can overshoot and the *next*
  pre-turn check halts; tokens is approximate (the sum of each session's reported `usage_update.used`), cost is
  precise. `max_grants` (default 1) remains the only within-phase floor.
- **`RECOVERY.md` (P2 writer, first written by repair in P3).** Driver-owned, append-only, header-once,
  **timestamp-free** (the ledger marker carries the time): one `## <phase> — <mode>` block per event with the
  decision, the *why*, and a pointer. The agent **emits** the note as a structured JSON result; the
  **supervisor persists** it (the judge→anubis pattern). Removed at `consolidate`; preserved in git history.
- **Audit wiring (P2/P3).** `RunRecord.recovery: Option<RecoveryMarker {mode, outcome}>` with serde
  `skip_serializing_if`, so a non-recovery row is **byte-identical** to a pre-recovery ledger and legacy rows
  parse to `None`; the recovery turn is recorded in `sessions.jsonl` like any turn (so the `[w]` sessions view
  shows it); `SupervisorEvent::Recovering` surfaces it live in the attributed TUI stream
  ([0008](0008-attributed-tui-stream-and-effects.md)).
- **Companion bug fix (P1) — the actual cause of the motivating halt.** A pure `is_driver_audit_log(path,
  wf_rel)` now excludes **every** `.junji/*.jsonl` direct child — both `ledger.jsonl` and the `sessions.jsonl`
  the old ledger-only check missed ([0009](0009-per-session-records-and-the-sessions-view.md)), broadened in P3
  to also exclude `RECOVERY.md`; a nested or non-`.jsonl` path still counts as dirty, so a real uncommitted
  deliverable still halts. `junji init` appends a marker-guarded block to the repo-root `.gitignore` (`.cursor/`,
  `.DS_Store`) — non-destructive and idempotent. With this fix alone the motivating halt never fires; recovery
  then handles only the genuine uncommitted-deliverable slip.
- **Failure of recovery is terminal (as designed).** repair: `1..=max_grants`, then `repair could not resolve
  <phase> after N attempt(s) — halting for a human`. triage: a declined/unreadable decision halts `triage
  halted <phase>: <diagnosis>`, an exhausted cap halts `triage could not resolve <phase> after N grant(s) —
  halting; the diagnosis is in RECOVERY.md`. A reached cost ceiling overrides a grant.
- **Default-behavior change (worth calling out).** With repair on by default, the previously-terminal halt
  "marked ✅ + green gate + no commit / dirty deliverable" is now a **repairable** case the driver attempts
  before halting. `recovery.repair: false` restores the old unconditional halt (pinned by a test).
- **Invariants preserved.** "done" = ✅ + a new commit + gate green, decided by git and the gate — never the
  agent, never anubis's `converged`. Recovery extends budget but never grants "done". The supervisor stays thin
  — the intelligence is in the recovery turn, the verification is on disk.
- **Docs updated in lockstep (P6).** `references/autonomous-driver.md` (a Recovery section + the corrected
  safety envelope), `skills/junji/SKILL.md` (the driver-owned-file note + a recovery pointer), `driver/README.md`,
  and `driver/docs/USAGE.md` (Recovery + cost-ceiling subsections, the `recovery:` block, the `init` `.gitignore`,
  troubleshooting rows).

**Design notes & gotchas.** junji is a **binary** crate (no `lib.rs`), so unused `pub` items fail `clippy -D
warnings` and derived `Clone`/`Debug` do **not** count as field reads — the inert P2 layer needed four
documented `#[allow(dead_code)]`; P3 tightened to two; P5 cleared both, so **none remain**. `dirty_paths` runs
unconditionally before `classify` (a benign extra read-only `git status` on halt paths; the `Verdict` is
identical to the old short-circuiting sequence). Recovery's re-verification reuses the *same* `classify` the
normal path uses, so there is exactly one definition of "done". The feature is covered end-to-end by
deterministic tests — the pure `classify` plus a scripted `FakeConnector` (behaviors consumed in order, last
repeats) — with no real agent spawned; the triage integrations flip a `test -f marker` bash gate red→green to
exercise steered convergence.
