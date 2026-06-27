# Autonomous driver — looping `next` without a human

The `junji` skill is the **per-phase intelligence**. To run a project unattended, a thin external
supervisor (e.g. a small Rust CLI, a shell loop, a CI job) replaces the human who types "do the next
task" and `/compact`. The supervisor carries **no work-intelligence** — it only enforces the objective
contract that the `next` verb already guarantees on disk.

This works because of the central insight: a fresh process *is* a clean context window. There is nothing
to compact between phases — state transfers through `.junji/`, not through a resumed
conversation. So the driver only has to *spawn*, then *verify the contract held*.

**Precondition.** The driver presumes the project is already **planned**: a human (or an earlier step) ran
`begin` → `plan` → `refine`, so `.junji/` exists with a populated phase list. The driver only loops `next`
and finishes with `consolidate` — it never plans or grills.

## The loop

1. Parse `WORKLOG.md`; find the first `⬜` phase. None left → go to step 4.
2. If it's `🔒 gated`, **halt for a human** — never auto-run an irreversible/terminal phase *unless a human
   pre-authorized it up front* (the Rust driver's `--allow-gated`, which also tells the agent so in the
   prompt). Without that pre-authorization, stop here.
3. Spawn a **fresh** Claude Code run (no `--resume`; the fresh process is the clean context):

   ```bash
   claude -p "Read .junji/HOW-WE-WORK.md and do the next task" \
     --output-format json \
     --permission-mode acceptEdits \
     --max-turns 300
   ```

   Then **verify the contract held**:
   - the phase is now `✅` in `WORKLOG.md`,
   - a new commit exists (`git HEAD` advanced),
   - the verification bar from `CONTEXT.md` re-runs green.

   If any check fails → halt (allow **one** retry in a fresh window for a stall, then stop). Otherwise
   loop back to step 1.
4. Spawn one final run: `/junji consolidate` to collapse the working folder into the single deliverable
   spec (per `CONTEXT.md › Deliverable spec model`).

## Why this is safe

The supervisor never decides *what the code should be* — it only checks that the same objective gate a
human would check (**phase marked done + commit exists + gate green**) passed on disk. The
differential/correctness oracle defined in `plan` is doing the real quality assurance; the driver
just refuses to advance until it's green. That is why defining a strong verification oracle in `plan`
is the single highest-leverage decision for unattended runs.

### Safety envelope (halt conditions)

- **Complete:** no `⬜` phases remain → run `consolidate`, exit 0.
- **Halt for human (not a failure):** the next phase is `🔒 gated` and the run was not pre-authorized
  (`--allow-gated`).
- **Halt on broken contract:** phase didn't mark itself `✅`; or marked done with no commit; or the gate
  re-run is red. Never paper over a violated on-disk invariant.
- **Liveness guard:** if two consecutive fresh windows fail to advance the *same* phase, halt — don't
  burn tokens respawning a stuck phase.
- **Budget guard (optional):** sum `total_cost_usd` from each run's JSON output; halt past a ceiling.

Run on the project's dedicated branch (honoring the push policy in `CONTEXT.md › Standing overrides`);
optionally a git worktree per run for isolation. Keep a **run ledger** (one line per phase: phase id,
session id, turns, cost, gate result) so a human can audit the whole unattended run afterward.

## Optional: the anubis self-correction flow

The Rust driver can run each phase as a **3-act flow** (`--flow anubis`) instead of a single turn. It splits the
`next` protocol across three steps, leaving the on-disk contract (and this safety envelope) unchanged:

1. **Plan** — a fresh agent run does steps 1–3 only: load state, research, write `phases/phase-NN-<slug>.md`,
   then **stop before implementing**.
2. **Build** — an `anubis` loop converges the implementation (steps 4–5): a coder turn → run the gate
   (authoritative) + an advisory **judge** (a read-only review turn) → on red, append findings to
   `FEEDBACK.md` → repeat until the gate is green and the judge raises no blocking finding, or an iteration
   budget is spent. The judge can **veto** convergence (drive another iteration) but never **grant** it —
   only the gate decides green. If the loop can't converge, the driver **halts before Seal** and leaves
   `FEEDBACK.md` for a human.
3. **Seal** — a fresh agent run does steps 6–7: compact the worklog (`✅`, carry-forward, Outcome) and make
   the one commit.

anubis is a separate, junji-agnostic component (it also runs standalone on any repo); the driver wires the
phase plan in as its spec and the verification bar in as its authoritative sensor. See the driver's ADR-0006
and `crates/anubis/CONTEXT.md`.
