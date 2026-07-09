# 0004 — Driver runs autonomously by default; remove interactive pacing, honor gated via a launch flag

Status: accepted (revises the interaction model ADR-0001..0003 left untouched)

## Decision

The driver runs every phase start to finish with **no human keypresses**. Step mode and the auto/step
toggle are removed; the supervisor always loops until a halt condition. A single phase can still be run with
`--once` (the old "run one phase and exit" path). `🔒 gated` phases are honored **non-interactively**: the
run halts at one — a plain stop, like a red gate — unless it was launched with `--allow-gated`, which is the
human go-ahead given once up front instead of a per-phase `[g]` keypress. The TUI stays as a live read-only
cockpit with two escape-hatch keys only — `[q]`/Esc (quit) and `[x]` (abort the in-flight phase and halt).
Completion still surfaces the `consolidate` hint and never auto-runs it.

## Context

The supervisor shipped with a step/auto axis and an interactive gated-approval flow — a human pressed
`[space]` to release each phase and `[g]` to approve a `🔒` one. `references/autonomous-driver.md` had
always envisioned an *external* supervisor looping fresh processes unattended, but the in-process driver grew
a human-paced TUI on top of that core.

In practice the pacing was friction, and the interactive gated flow was fragile: the `[space]`/`[g]` keys
were always live (the footer advertised `[g] approve gated` on every frame), and a stray `[g]` while in auto
mode was drained as `approve_gated = true` in `drive`, silently pre-approving the *next* gated phase and
defeating the very stop it was meant to enforce. The wanted workflow is launch-and-leave.

## Why

- The safety net for an unattended run is already **git + the gate + the fixed branch + the push policy +
  the stall guard** — never per-keypress confirmation. Interactive pacing duplicated a guarantee the
  on-disk contract (phase ✅ + new commit + gate green) already enforces.
- Moving the gated go-ahead to a **launch flag** preserves the one property that actually matters unattended
  — the driver won't *silently* auto-run a phase the plan author flagged irreversible — while removing all
  interactivity. The human decision happens once, at launch, not per phase.
- Fewer states, less to go wrong: no `AwaitingAdvance`/await-gated branches, no auto/step toggle, no mid-run
  approval. `drive` collapses to "loop `step_once` until halt."

## Considered options

- **Delete gated entirely (cosmetic `🔒`)** — rejected: `🔒` is a *junji-framework* marker that
  `/junji bootstrap` still writes into `WORKLOG.md` and `worklog::parse` still reads. Ignoring it would
  auto-run destructive work with no opt-out, reversing `autonomous-driver.md`'s invariant for no real gain.
- **Keep interactive gating, just fix the `[g]` bug** — rejected: retains the pacing friction the workflow
  is trying to shed.
- **Halt at gated with no override** — rejected: too rigid; you'd have to hand-edit the worklog to proceed.
- **Flag-gated autonomy (`--allow-gated`), pacing removed** — chosen.

## Consequences

- **Removed:** `--auto`, `[space]`, `[a]`, `Control::Proceed`, `Control::ToggleAuto`,
  `SupervisorEvent::AwaitingAdvance` / `AwaitingGated` / `ModeChanged`, the `auto` field on `RunConfig`, and
  `drive`'s blocking await-advance branch. `step_once` is unchanged — it was already the single-phase
  primitive, and it already took `allow_gated` as a parameter.
- **Added:** `--allow-gated` (off by default) and `--once`; headless and the TUI share both. `--once`
  preserves single-phase runs (the old `auto == false` early return).
- **Agent-side authorization:** `--allow-gated` also appends a line to the agent prompt. The agent's own
  `next` protocol (HOW-WE-WORK.md) stops at a 🔒 phase, so without telling the agent the phase is
  pre-authorized, the driver's go-ahead would simply stall on the agent's refusal. `HOW-WE-WORK.template.md`,
  `skills/junji/SKILL.md`, and `references/autonomous-driver.md` note the override.
- The TUI is now a monitor plus two escape hatches. `[x]` means **abort-and-halt** — there is no longer a
  step to re-release an aborted phase, so it stops the run for inspection instead of leaving it pending.
- **Verification and the contract are unchanged:** "done" is still phase ✅ + a new commit + gate green,
  decided by git and the gate, never the agent's self-report. Halt conditions are unchanged except that
  await-gated becomes a plain halt (or proceeds under `--allow-gated`).
- Docs updated in lockstep: `references/autonomous-driver.md`, `skills/junji/SKILL.md`, `driver/CONTEXT.md`
  (the *Gated phase* term + the example dialogue), `driver/README.md`, and `driver/docs/USAGE.md`.
