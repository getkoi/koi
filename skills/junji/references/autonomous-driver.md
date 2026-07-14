# Autonomous driver — looping `next` without a human

The `junji` skill is the **per-phase intelligence**. To run a project unattended, a thin external
supervisor (e.g. a small Rust CLI, a shell loop, a CI job) replaces the human who types "do the next
task" and `/compact`. The supervisor carries **no work-intelligence** — it only enforces the objective
contract that the `next` verb already guarantees on disk.

This works because of the central insight: a fresh process *is* a clean context window. There is nothing
to compact between phases — state transfers through `.mugen/run/`, not through a resumed
conversation. So the driver only has to *spawn*, then *verify the contract held*.

**Precondition.** The driver presumes the project is already **planned**: a human (or an earlier step) ran
`begin` → `plan` → `refine`, so `.mugen/run/` exists with a populated phase list. The driver only loops `next`
and finishes with `consolidate` — it never plans or grills.

## The loop

1. Parse `.mugen/run/WORKLOG.md`; find the first `⬜` phase. None left → go to step 4.
2. If it's `🔒 gated`, **halt for a human** — never auto-run an irreversible/terminal phase *unless a human
   pre-authorized it up front* (bare `yokai` does this by default and tells the agent so in the prompt;
   `yokai --guarded` restores the halt). Without that pre-authorization, stop here.
3. Spawn a **fresh** Claude Code run (no `--resume`; the fresh process is the clean context):

   ```bash
   claude -p "Read .mugen/run/HOW-WE-WORK.md and do the next task" \
     --output-format json \
     --permission-mode acceptEdits \
     --max-turns 300
   ```

   Then **verify the contract held**:
   - the phase is now `✅` in `.mugen/run/WORKLOG.md`,
   - a new commit exists (`git HEAD` advanced),
   - the verification bar from `.mugen/run/CONTEXT.md` re-runs green (via `bash .mugen/gate.sh`).

   If any check fails → halt (allow **one** retry in a fresh window for a stall, then stop). Otherwise
   loop back to step 1.
4. Spawn one final run: `/junji consolidate` to collapse `.mugen/run/` into the single deliverable
   spec (per `.mugen/run/CONTEXT.md › Deliverable spec model`).

## Why this is safe

The supervisor never decides *what the code should be* — it only checks that the same objective gate a
human would check (**phase marked done + commit exists + gate green**) passed on disk. The
differential/correctness oracle defined in `plan` is doing the real quality assurance; the driver
just refuses to advance until it's green. That is why defining a strong verification oracle in `plan`
is the single highest-leverage decision for unattended runs.

### Safety envelope (halt conditions)

- **Complete:** no `⬜` phases remain → run `consolidate`, exit 0.
- **Halt for human (not a failure):** the next phase is `🔒 gated` and the run was launched with
  `--guarded` (safer mode). Bare `yokai` pre-authorizes gated phases.
- **Halt on broken contract:** phase didn't mark itself `✅`; or the gate re-run is red; or the work is left
  uncommitted / the tree is dirty. Never paper over a violated on-disk invariant. *Exception:* when the gate
  is **green** but bookkeeping is unfinished (marked `✅` with no new commit, or a dirty tree of
  contract-attributed paths), **repair** (see "Recovery", on by default) restores a clean tree first and
  only halts if the re-verify still fails — set `recovery.repair: false` to restore the unconditional halt.
- **Liveness guard:** if two consecutive fresh windows fail to advance the *same* phase, halt — don't
  burn tokens respawning a stuck phase.
- **Budget guard (cost ceiling):** with `--max-cost <usd>` or `--max-tokens <n>`, the driver sums the ledger
  **before each phase's turn** and halts pre-turn once spend ≥ the ceiling — `cost ceiling reached — the run
  has spent $X, at or above the --max-cost $Y ceiling …`. Cost is the preferred meter (precise,
  agent-reported); tokens are the fallback. Both unset ⇒ unbounded.

Run on the project's dedicated branch (honoring the push policy in `.mugen/run/CONTEXT.md › Standing overrides`);
optionally a git worktree per run for isolation. Keep a **run ledger** (one line per phase: phase id,
session id, turns, cost, gate result) so a human can audit the whole unattended run afterward.

## Implementation harnesses: oni and tengu

The Rust driver selects one of two independent, junji-agnostic implementation harnesses. **oni**
(`--flow oni`) executes the whole phase as exactly one agent turn and returns no correctness verdict.
**tengu** (`--flow tengu`) runs a 3-act self-correction flow. The no-config fallback is oni; new projects
initialized by `mugen init` default to tengu.

For tengu, Yokai splits the
`next` protocol across three steps, leaving the on-disk contract (and this safety envelope) unchanged:

1. **Plan** — a fresh agent run does steps 1–3 only: load state, research, write
   `.mugen/run/phases/phase-NN-<slug>.md`, then **stop before implementing**.
2. **Build** — an `tengu` loop converges the implementation (steps 4–5): a coder turn → run the gate
   (authoritative) + an advisory **judge** (a read-only review turn) → on red, append findings to
   `.mugen/run/FEEDBACK.md` → repeat until the gate is green and the judge raises no blocking finding, or an
   iteration budget is spent. The judge can **veto** convergence (drive another iteration) but never
   **grant** it — only the gate decides green. If the loop can't converge, the driver **halts before Seal**
   and leaves `.mugen/run/FEEDBACK.md` for a human.
3. **Seal** — a fresh agent run does steps 6–7: compact the worklog (`✅`, carry-forward, Outcome) and make
   the one commit.

oni and tengu are separate components over the shared tori Connector; each also runs standalone on any
repo, and neither depends on the other. For tengu, the driver wires the phase plan in as its spec and the
verification bar in as its authoritative sensor. See the driver's ADR-0014 and the harness glossaries in
`crates/oni/CONTEXT.md` and `crates/tengu/CONTEXT.md`.

## Optional: recovery (a last look before halt)

A *remediable* halt — one a careful human would fix in seconds rather than abandon the run over — can instead
be resolved by **one bounded, re-verified agent turn**. Recovery is supervisor-level and orthogonal to the
flow; it engages only on the remediable set and never relaxes the contract. Two modes, by gate state:

- **repair** (on by default) — the gate is **green** but the tree is still dirty (marked `✅` with
  no new commit, or contract-attributed dirty paths). A scoped turn restores a clean tree: commit a
  left-behind deliverable, or gitignore + `git rm --cached` regenerable noise (never discard product
  source; never `--amend`). Then the contract is **re-verified on disk**. Paths the supervisor’s own
  gate just dirtied do not count (ADR-0022). Success is ledgered as `resolved`.
- **triage** (opt-in) — the tengu Build **didn't converge** (it left `.mugen/run/FEEDBACK.md` behind). A
  **read-only** adjudication turn reads `.mugen/run/FEEDBACK.md` and either grants **one** more steered tengu
  run (the diagnosis injected as a tengu *guide* — triage never writes `FEEDBACK.md`) or halts with a
  diagnosis. The granted re-run is re-verified by the gate on disk: triage **extends budget, never declares
  "done."**

Both are conservative (halt-with-diagnosis unless there's concrete convergence evidence), bounded by
`max_grants` (default 1) and the cost ceiling above, and leave an append-only `.mugen/run/RECOVERY.md` note plus
a ledger row. When triage can't resolve a phase it halts — `triage halted <phase>: <diagnosis>` (it declined
to grant) or `triage could not resolve <phase> after N grant(s) — halting; the diagnosis is in RECOVERY.md`.

Config — a `recovery:` block in `.mugen/run/config.yml` (flow-independent):

```yaml
recovery:
  repair: true        # restore a clean tree when the gate is green (default on)
  triage: false       # grant one steered tengu re-run on non-convergence (opt-in)
  model:              # opaque pass-through; omitted ⇒ reuse the phase model
  max_grants: 1       # hard cap on recovery turns per phase
```

`recovery.repair: false` restores the old unconditional halt. The cost ceiling is set per run with
`--max-cost` / `--max-tokens` (a launch choice, never `config.yml`). See the driver's ADR-0010.
