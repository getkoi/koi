# 0004 — Driver runs autonomously by default; remove interactive pacing, honor gated via a launch flag

Amended by framework [ADR-0014](../../../../docs/adr/0014-one-repository.md): the `SKILL.md` links below point at the archived getkoi/junji; the skill is [`skills/junji/SKILL.md`](../../../../skills/junji/SKILL.md) in this repository.

Amended by [ADR-0053](0053-owned-onboarding-and-reviewed-gate.md): Human gates now halt by default; `--allow-gated` is explicit authorization for one invocation. Autonomous pacing is unchanged.

Status: accepted — amended by [0041](0041-tui-resume-after-abort.md): `[x]` parks the TUI
run (STOPPED) rather than halt-and-exit; `[r]` continues. Contract halt is unchanged.

## Decision

The driver runs every phase start to finish with **no human keypresses**. Step mode and the auto/step
toggle are removed; the supervisor always loops until a halt condition. A single phase can still be run with
`--once`. `[gated]` phases are honored **non-interactively**: the run halts at one — a plain stop, like a
red gate — unless it was launched with `--allow-gated`, which is the human go-ahead given once up front
instead of a per-phase `[g]` keypress. The TUI is a live read-only cockpit with escape-hatch keys only —
`[q]`/Esc (quit), `[x]` (abort the in-flight phase and park), `[r]` (resume a parked run).
Completion surfaces the `consolidate` hint and never auto-runs it.

## Context

The supervisor's interaction model had a step/auto axis and an interactive gated-approval flow — a human
pressed `[space]` to release each phase and `[g]` to approve a `[gated]` one. `references/autonomous-driver.md`
envisions an *external* supervisor looping fresh processes unattended, but the in-process driver also carried
a human-paced TUI on top of that core.

In practice the pacing was friction, and the interactive gated flow was fragile: the `[space]`/`[g]` keys
were always live (the footer advertised `[g] approve gated` on every frame), and a stray `[g]` while in auto
mode was drained as `approve_gated = true` in `drive`, silently pre-approving the *next* gated phase and
defeating the very stop it was meant to enforce. The wanted workflow is launch-and-leave.

## Why

- The safety net for an unattended run is already **git + the gate + the fixed branch + the push policy +
  the stall guard** — never per-keypress confirmation. Interactive pacing duplicated a guarantee the
  on-disk contract (phase `[done]` + new commit + gate green) already enforces.
- Moving the gated go-ahead to a **launch flag** preserves the one property that actually matters unattended
  — the driver won't *silently* auto-run a phase the plan author flagged irreversible — while removing all
  interactivity. The human decision happens once, at launch, not per phase.
- Fewer states, less to go wrong: no `AwaitingAdvance`/await-gated branches, no auto/step toggle, no mid-run
  approval. `drive` collapses to "loop `step_once` until halt."

## Considered options

- **Delete gated entirely (cosmetic `[gated]`)** — rejected: `[gated]` is a *junji-framework* marker that
  `/junji bootstrap` still writes into `BACKLOG.md` and `backlog::parse` still reads. Ignoring it would
  auto-run destructive work with no opt-out, reversing `autonomous-driver.md`'s invariant for no real gain.
- **Keep interactive gating, just fix the `[g]` bug** — rejected: retains the pacing friction the workflow
  is trying to shed.
- **Halt at gated with no override** — rejected: too rigid; you'd have to hand-edit the backlog to proceed.
- **Flag-gated autonomy (`--allow-gated`), pacing removed** — chosen.

## Consequences

- **Removed:** `--auto`, `[space]`, `[a]`, `Control::Proceed`, `Control::ToggleAuto`,
  `SupervisorEvent::AwaitingAdvance` / `AwaitingGated` / `ModeChanged`, the `auto` field on `RunConfig`, and
  `drive`'s blocking await-advance branch. `step_once` is unchanged — it was already the single-phase
  primitive, and it already took `allow_gated` as a parameter.
- **Added:** `--allow-gated` (off by default) and `--once`; headless and the TUI share both. `--once`
  preserves single-phase runs.
- **Agent-side authorization:** `--allow-gated` also appends a line to the agent prompt. The agent's own
  `next` protocol (METHOD.md) stops at a `[gated]` phase, so without telling the agent the phase is
  pre-authorized, the driver's go-ahead would simply stall on the agent's refusal. `METHOD.template.md`,
  [`SKILL.md`](https://github.com/getkoi/junji/blob/main/skills/junji/SKILL.md), and `references/autonomous-driver.md` note the override.
- The TUI is a monitor plus escape hatches. `[x]` **parks** the run (STOPPED chrome) so a human can
  inspect and `[r]` continue; it is not a contract halt. There is still no pacing to re-release a
  phase. A contract halt (gate red, stall, cost ceiling, gated-pending) stays HALT with no `[r]`
  (amended by [0041](0041-tui-resume-after-abort.md); originally abort-and-halt with no re-release).
- **Verification and the contract are unchanged:** "done" is still phase `[done]` + a new commit + gate green,
  decided by git and the gate, never the agent's self-report. Halt conditions are unchanged except that
  await-gated becomes a plain halt (or proceeds under `--allow-gated`).
- Docs updated in lockstep: `references/autonomous-driver.md`, [`skills/junji/SKILL.md`](https://github.com/getkoi/junji/blob/main/skills/junji/SKILL.md), and
  `crates/yokai/CONTEXT.md` (the *Gated phase* term + the example dialogue).
