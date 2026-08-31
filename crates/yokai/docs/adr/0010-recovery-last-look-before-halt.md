# 0010 — Recovery: an intelligent last look before a halt becomes final

Status: accepted — amended by [0044](0044-recovery-continue-and-saves.md). Depends on
[0004](0004-autonomous-by-default.md) (the halt model) and
[0006](0006-tengu-self-correction-harness.md) (the tengu loop + budget); glossary in
[`CONTEXT.md`](../../CONTEXT.md).

## Decision

Insert a **recovery** step between detecting a contract violation and returning a final halt. After producing
a phase's work, the supervisor gathers the contract facts (advanced, commit made, gate state, dirty paths,
tengu verdict) and **classifies** the outcome into `Clean → Advanced`, `Remediable → recover`, or
`Terminal → Halt`. A remediable verdict spawns **one fresh agent turn** — the same untrusted-subprocess
pattern the supervisor already uses for phase work — and then **re-verifies the contract on disk**. Recovery
has two modes, split by gate state:

- **repair** (gate **green**, bookkeeping unfinished): the turn commits a left-behind deliverable or ticks a
  phase that the gate already proved done. It acts on the tree; a **new commit**, never `--amend`. Writing `[done]`
  is permitted **only** under `gate green ∧ commit made` — it *transcribes* what the gate decided, it does
  not decide "done".
- **triage** (tengu **non-converged**): the turn reads `FEEDBACK.md`, diagnoses *why* the loop didn't
  converge, and either grants **one** more bounded tengu run (its diagnosis handed in as a *guide*) or halts
  **with a written diagnosis** instead of the terse `not-converged`. It never touches code.

Recovery is **conservative by default** (halt-with-diagnosis unless concrete evidence warrants another
attempt), bounded by a **count cap** (`max_grants`, default 1) and the run's optional **cost ceiling**, and it
may extend the budget but **never declares "done" — only the gate does**. `repair` ships **on by default**;
`triage` is **opt-in**. The recovery model is an **opaque passthrough** (`recovery.model`, defaulting to the
phase model); the driver never names or ranks models.

## Context

Every verification failure in `step_once` becomes a `Halt` at one of several return sites — even the trivial
ones. A motivating case: a phase whose **gate was green** and **commit was made** halted because the working
tree was dirty, naming `.koi/run/sessions.jsonl`, `.cursor/`, and `README.md`. That one error bundled three
unrelated causes — the driver's *own* session-log write (the dirty check excludes `ledger.jsonl` but not
`sessions.jsonl`), editor noise that belongs in `.gitignore`, and one genuinely uncommitted deliverable. An
unattended run should not stop a human for any of these; the first two aren't even the agent's fault. But the
naive fix — "an agent that commits whatever's dirty" — would write editor noise and the driver's own audit
file into project history and mask the dirty-check bug forever.

The hard constraint is the load-bearing invariant from every connector ADR and reaffirmed in
[0004](0004-autonomous-by-default.md)/[0006](0006-tengu-self-correction-harness.md): **"done" = `[done]` + a new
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
- **Triage extends, never grants.** Granting another tengu run is a *resource* decision — the same shape as
  the judge's "veto → another iteration" in [0006](0006-tengu-self-correction-harness.md). Flipping a red
  gate to converged is a *correctness* decision, and triage cannot make it. The conservative-only rule that
  let the judge coexist with "never a judgment call" is exactly what lets triage coexist with it too.
- **An optional guard can't be the only guard.** Unattended, the real control is the conservative default; the
  count cap (default 1) is the structural floor that holds even with no cost ceiling set and an agent that
  reports no cost; the cost ceiling is the economic ceiling on top; the account balance is the ultimate finite
  bound. Layered, not single-point.
- **Repair-default-on / triage-opt-in mirrors tengu's rollout shape.** Repair is cheap, safe, and *is* the
  motivating halt, so it earns default-on (the autonomy ethos of [0004](0004-autonomous-by-default.md)).
  Triage spends real budget, so it ships behind a flag.

## Considered options

- **Blindly commit the dirty tree** — rejected: commits editor/driver noise into project history and hides the
  dirty-check bug. The motivating example is precisely where this does the wrong thing.
- **Recovery as trusted supervisor code (parse `FEEDBACK.md` and commit in-process, no agent turn)** —
  rejected: puts work-intelligence in the supervisor, breaking the thin-supervisor invariant; a good diagnosis
  needs an LLM, and a hand-rolled committer can't generalize across repos.
- **Recovery fixes a red gate by writing code itself** — rejected: that is tengu. Recovery triages whether to
  spend more tengu budget; it does not become a second coder.
- **Unbounded triage retries** — rejected: defeats the very budget tengu exists to enforce; an unattended
  loop would drain the account on optimistic "one more run".
- **Let recovery promote work to "done" when it looks close** — rejected: reintroduces the judgment call
  [0006](0006-tengu-self-correction-harness.md) removes by design.
- **Put recovery config in `tengu.yml`; keep notes in `BACKLOG.md`** — rejected: repair is not tengu-specific
  (phases can leave dirty trees too), so config belongs in `config.yml`; and `BACKLOG.md` is compacted (notes
  get trimmed), forward-looking, and agent-owned.

## Consequences

- The post-turn contract check lives in a **pure** `classify(&ContractFacts) -> Verdict {Advanced | Retry | Halt}`
  — behavior-preserving (exact check order and halt messages), and the property that makes recovery
  deterministically testable. Recovery hangs off the `Halt` arm (repair) and the tengu `BuildHalted` arm
  (triage). Repair is gated by a pure bool predicate `recovery::repairable(&facts)` and triage by the
  `recovery.triage` flag.
- **Recovery is supervisor-level.** *repair* (default-on) handles a green-gate bookkeeping miss; *triage*
  (opt-in) handles tengu non-convergence. Both run a `1..=max_grants` loop: emit
  `SupervisorEvent::Recovering` → spawn one scoped agent turn → **re-verify the contract on disk via the same
  `classify`** (never the agent's self-report, never tengu's `converged`) → persist a note + a ledger row →
  advance or halt. repair's turn runs `ApproveAll` and commits a genuine deliverable (a **new commit**, never
  `--amend`); triage's turn runs **read-only** (`ApproveReads`), reads `FEEDBACK.md`, and — conservatively,
  only on an explicit grant — hands its diagnosis to one more bounded tengu run as a `Guide::Inline` (it never
  writes `FEEDBACK.md`).
- **`recovery:` block in `config.yml`.** `RecoveryConfig { repair: true, triage: false, model: <opaque,
  default = phase model>, max_grants: 1 }`, parsed from a `deny_unknown_fields` file form. Not in
  `tengu.yml`.
- **Run-wide cost ceiling: `--max-cost` (USD) / `--max-tokens`.** Per-run launch flags (never config),
  threaded `RunArgs → Overrides → RunConfig`. A pure `cost_ceiling_halt` sums the ledger (recovery rows
  included) and halts **pre-turn** once spend ≥ the ceiling; cost is the preferred meter, tokens the fallback,
  both unset ⇒ unbounded. Enforcement is at **phase boundaries** — the check is pre-turn against
  already-recorded spend, so a single turn can overshoot and the *next* pre-turn check halts. `max_grants`
  (default 1) remains the within-phase floor.
- **`RECOVERY.md`.** Driver-owned, append-only, header-once, **timestamp-free** (the ledger marker carries
  the time): one `## <phase> — <mode>` block per event with the decision, the *why*, and a pointer. The agent
  **emits** the note as a structured JSON result; the **supervisor persists** it (the judge→tengu pattern).
  Removed at `consolidate`; preserved in git history.
- **Audit wiring.** `RunRecord.recovery: Option<RecoveryMarker {mode, outcome}>` with serde
  `skip_serializing_if`, so a non-recovery row is byte-identical to a row without recovery metadata; the
  recovery turn is recorded in `sessions.jsonl` like any turn (so the `[w]` sessions view shows it);
  `SupervisorEvent::Recovering` surfaces it live in the attributed TUI stream
  ([0008](0008-attributed-tui-stream-and-effects.md)).
- **Driver audit logs are not contract dirt.** A pure `is_driver_audit_log(path, wf_rel)` excludes every
  `.koi/run/*.jsonl` direct child — both `ledger.jsonl` and `sessions.jsonl` — and `RECOVERY.md`; a nested
  or non-`.jsonl` path still counts as dirty, so a real uncommitted deliverable still halts. `koi init`
  appends a marker-guarded block to the repo-root `.gitignore` (`.cursor/`, `.DS_Store`) — non-destructive
  and idempotent.
- **Failure of recovery is terminal.** repair: `1..=max_grants`, then `repair could not resolve <phase> after
  N attempt(s) — halting for a human`. triage: a declined/unreadable decision halts `triage halted <phase>:
  <diagnosis>`, an exhausted cap halts `triage could not resolve <phase> after N grant(s) — halting; the
  diagnosis is in RECOVERY.md`. A reached cost ceiling overrides a grant.
- **With repair on by default**, the previously-terminal halt "marked `[done]` + green gate + no commit / dirty
  deliverable" is a **repairable** case the driver attempts before halting. `recovery.repair: false` restores
  the unconditional halt.
- **Invariants preserved.** "done" = `[done]` + a new commit + gate green, decided by git and the gate — never the
  agent, never tengu's `converged`. Recovery extends budget but never grants "done". The supervisor stays thin
  — the intelligence is in the recovery turn, the verification is on disk.
