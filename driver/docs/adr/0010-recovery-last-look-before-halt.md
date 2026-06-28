# 0010 — Recovery: an intelligent last look before a halt becomes final

Status: accepted — depends on [0004](0004-autonomous-by-default.md) (the halt model) and
[0006](0006-anubis-self-correction-harness.md) (the anubis loop + budget); glossary in
[`driver/CONTEXT.md`](../../CONTEXT.md) (the *Recovery* term + its three ambiguity guards).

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

- **`step_once` refactor.** The five scattered `return Halt` sites collapse into one **classify → delegate →
  verify** seam. Recovery is **supervisor-level and orthogonal to `flow`**; `triage` is a no-op under
  `single-turn` (no loop to extend) and engages only under `flow: anubis`.
- **New `recovery:` block in `config.yml`** (per-project): `repair` (default `true`), `triage` (default
  `false`), `model` (opaque, default = phase model), `max_grants` (default `1`). Recovery is flow-independent,
  so it cannot live in `anubis.yml`.
- **New launch flags `--max-cost` (USD) / `--max-tokens`** — promotes the optional budget-guard footnote in
  `autonomous-driver.md` to a first-class, *run-wide* ceiling (all spend, recovery included). A per-run choice,
  so a flag not config, matching `--allow-gated`. Checked **pre-turn**; halt-with-note when the next turn would
  exceed it. USD is agent-reported, so it is enforceable only for agents that report cost — tokens are the
  fallback, and the count cap is the floor when neither is available.
- **New `RECOVERY.md`** — driver-owned, append-only, one prose entry per recovery event (phase id, mode,
  decision, the *why*, and a pointer: commit SHA for repair, `FEEDBACK.md` state for triage). The agent
  **emits** the note as structured result; the **supervisor persists** it (the judge→anubis pattern). Removed
  at `consolidate`; preserved in git history.
- **Audit wiring.** The ledger row gains a `recovery: {mode, outcome}` marker; the recovery turn is recorded in
  `sessions.jsonl` like any turn, so the `[w]` sessions view shows it. A new
  `SupervisorEvent::Recovering` surfaces it live in the TUI (attributed stream,
  [0008](0008-attributed-tui-stream-and-effects.md)).
- **Companion bug fix (required, ships with this).** The dirty check excludes **all** driver-owned
  `.junji/*.jsonl` (today only `ledger.jsonl` is excluded — `sessions.jsonl`, added in
  [0009](0009-per-session-records-and-the-sessions-view.md), was missed), and `junji init` lays down a
  `.gitignore` for tool noise (`.cursor/`, …). With these alone the motivating halt never fires; recovery then
  handles only the genuine uncommitted-deliverable slip.
- **Failure of recovery is terminal.** One repair attempt; if re-verification still fails, halt for real. One
  triage grant (`max_grants`); when spent, halt with the diagnosis.
- **Invariants unchanged.** "done" = ✅ + commit + gate green, decided by git and the gate. Recovery extends
  budget but never grants done. The supervisor stays thin — the intelligence is in the recovery turn, the
  verification is on disk.
- **Docs to update in lockstep when implemented:** `references/autonomous-driver.md` (halt conditions +
  recovery), `skills/junji/SKILL.md` (working-folder file list gains `RECOVERY.md`), `driver/README.md` +
  `docs/USAGE.md`, and the config reference.
