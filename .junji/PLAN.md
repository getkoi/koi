# Recovery (junji driver) — plan

**The strategy doc — the north-star a human reads.** Written by `plan`, sharpened by `grill`, decomposed
into phases by `refine`. Holds the *why* and the *argument*; the binding execution facts are promoted into
`CONTEXT.md` (which wins for execution — this file wins for rationale). Design of record:
`driver/docs/adr/0010-recovery-last-look-before-halt.md`.

> The filesystem is the durable memory. The context window is a disposable cache.

## Problem / request

The junji driver runs phases unattended, but today **any** post-phase imperfection becomes a hard halt that
stops for a human — even trivial ones that aren't the agent's fault. The motivating case (observed in the
field): a phase whose **gate was green** and **commit was made** still halted on a dirty working tree naming
three paths — `.junji/sessions.jsonl` (the driver's **own** session-log write), `.cursor/` (editor noise),
and `README.md` (one genuinely uncommitted deliverable). Stopping a human for any of these defeats the point
of launch-and-leave autonomy; the first two aren't even the agent's doing.

We want the driver to **self-recover from small, remediable problems** and continue — and, where a phase's
`anubis` self-correction loop ran out of budget, to **read the feedback and decide** whether another run is
warranted rather than halting blindly. Throughout, it must **keep durable notes of what it did and why**, and
it must never compromise the load-bearing invariant: *"done" = ✅ + a new commit + gate green, decided by git
and the gate — never the agent.*

## Chosen approach

Insert a **recovery** step between detecting a contract violation and returning a final halt. After producing
a phase's work, the supervisor gathers the contract facts (advanced, commit made, gate state, dirty paths,
anubis verdict) and **classifies** the outcome — `Clean → Advanced`, `Remediable → recover`,
`Terminal → Halt` — collapsing today's five scattered `return Halt` sites into one seam. A remediable verdict
spawns **one fresh agent turn** (the same untrusted-subprocess pattern used for phase work) and then
**re-verifies the contract on disk**. Two modes, split by gate state:

- **repair** — gate **green**, bookkeeping unfinished: the turn commits a left-behind deliverable or ticks a
  phase the gate already proved done (a **new commit**, never `--amend`).
- **triage** — anubis **non-converged**: the turn reads `FEEDBACK.md`, diagnoses *why*, and either grants
  **one** more bounded anubis run (its diagnosis handed in as an anubis *guide*) or halts **with a written
  diagnosis**. It never touches code.

Recovery is **conservative by default**, bounded by a **count cap** (`max_grants`, default 1) and an optional
**run-wide cost ceiling**, and it can extend budget but **never declares "done" — only the gate does**. It is
supervisor-level and orthogonal to `flow`. `repair` ships on by default; `triage` is opt-in. Notes land in a
driver-owned, append-only `RECOVERY.md` (agent emits a structured result; the supervisor persists it — the
same judge→anubis pattern). A **companion bug fix** ships alongside: exclude all driver-owned `.junji/*.jsonl`
from the dirty check (today only `ledger.jsonl` is excluded — `sessions.jsonl` was missed), and have
`junji init` lay down a `.gitignore` for tool noise. With that fix alone the motivating halt never fires.

## Reasoning & alternatives

The whole design was grilled before this plan (see ADR-0010 › Considered options for the full record). The
load-bearing reframe: **the motivating halt was mostly bugs, not a recovery case** — so the naive idea, "an
agent that commits whatever's dirty," would have written editor noise and the driver's own audit file into
project history and masked the dirty-check bug. Hence the split into *prevent the noise* (the companion fix)
and *recover genuine slips* (the agent).

- **Green-gate principle.** A green gate is objective proof the *code* is correct, so the only things left to
  fix are *bookkeeping* — mechanical, cheap to re-verify, impossible to abuse to pass bad code. That is why
  repair is safe and stays narrow.
- **Triage extends, never grants.** Granting another anubis run is a *resource* decision (the same shape as
  the judge's "veto → another iteration"); flipping a red gate to converged is a *correctness* decision it
  cannot make. This is what lets triage coexist with "never a judgment call" (ADR-0006).
- **An optional guard can't be the only guard.** Unattended, the real control is the conservative default;
  the count cap is the structural floor that holds even with no cost ceiling set and an agent that reports no
  cost; the cost ceiling is the economic ceiling on top; the account balance is the ultimate finite bound.
- **Rejected:** blind auto-commit (commits noise, hides the bug); recovery as trusted in-process supervisor
  code (breaks the thin-supervisor invariant; a good diagnosis needs an LLM); recovery fixing a red gate by
  writing code (that *is* anubis — duplication); unbounded triage retries (defeats the budget); letting
  recovery promote work to "done" (reintroduces the judgment call); config in `anubis.yml` / notes in
  `WORKLOG.md` (repair is flow-independent → `config.yml`; the worklog is compacted, forward-looking, and
  agent-owned).

## Key decisions

The terse, binding form of these lives in `CONTEXT.md › Locked decisions`; here they keep their argument.

- **Seam over scattered halts:** one `classify → delegate → verify` point — because recovery must intercept
  *every* terminal path uniformly, and a single seam is far easier to reason about and test than five edits.
- **Recovery is an agent turn, re-verified on disk:** keeps intelligence in the agent and the supervisor
  thin, exactly as phase execution already does. Trust is preserved because the same contract re-checks the
  result.
- **Two modes by gate state (repair / triage):** they differ in what the turn may do (act on the tree vs.
  adjudicate continuation) and in their guards — conflating them is precisely the fuzziness grilling removed.
- **Model is an opaque passthrough (`recovery.model`):** honors "run the strongest model" as *config*, while
  the driver keeps its model-agnosticism (it never names or ranks models).
- **Cost ceiling is a per-run launch flag (`--max-cost`/`--max-tokens`), not config:** matches the repo's
  config-vs-flag rule (`--allow-gated`, `--once` are flags); promotes the existing optional budget-guard
  footnote to a first-class, enforced ceiling.
- **`RECOVERY.md` for notes, supervisor-persisted:** satisfies "keep notes of what it did and why," reuses
  the existing audit tiers (ledger per-phase, sessions per-turn), and respects agent-untrusted/driver-records.
- **Companion dirty-check fix ships with the feature:** it is the actual cause of the motivating halt and
  must not be papered over by recovery.

## Success criteria

- The motivating halt **no longer fires** (companion fix + repair); `.junji/sessions.jsonl` and ignored tool
  noise never count as uncommitted work.
- A phase that leaves a **real** deliverable uncommitted is auto-committed and the run continues, with a
  `RECOVERY.md` entry and a ledger marker — no human needed.
- An `anubis` non-convergence is **triaged**: at most one steered re-run on concrete evidence, otherwise a
  halt carrying a written diagnosis — never an unbounded retry, always under the cost ceiling.
- All guards are enforced; **terminal halts stay terminal** (gated, missing gate, agent error, single-turn
  gate-red, stall); the contract definition is unchanged and still gate-decided.
- The verification bar is green: `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D
  warnings`, `cargo test --workspace`; recovery behavior is covered by **deterministic** tests via a fake
  connector + a pure classification function.

## Open questions

- **Standing overrides defaulted, confirm or change:** branch `feat/recovery`, and "commit per phase locally,
  do not push automatically — human opens the PR." Easily edited in `CONTEXT.md › Standing overrides`.
- None blocking `refine`.
