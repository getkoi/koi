# 0006 — Introduce anubis: a self-correction harness with an advisory judge

Status: accepted — depends on [0005](0005-workspace-split-extract-acp-connector.md); glossary in
[`crates/anubis/CONTEXT.md`](../../crates/anubis/CONTEXT.md)

## Decision

Add **`anubis`**, a *junji-agnostic* crate that drives a coding agent to converge a working tree to "green"
against configured **sensors**, applying **guides** (feedforward) before each iteration and a **feedback
thread** (`FEEDBACK.md`) after. Sensors are **computational** (commands, exit 0 ⇒ pass — the relocated
`gate.sh`) or **inferential** (the **judge**, a read-only agent turn). The judge is **advisory-only**: it can
drive correction or, unresolved at budget, force a halt, but it **never** promotes work to "done" — only
computational sensors decide convergence. Anubis takes `spec + sensors + guides + budget`, returns a
`Verdict`, and **commits nothing, marks nothing**. junji calls it **in-process** and **opt-in** (a flag), as
Act 2 of a re-split `next` flow (Plan → Build → Seal). Each iteration is a **fresh agent turn**; the connector
([0005](0005-workspace-split-extract-acp-connector.md)) is anubis's only agent-facing dependency. The model
is from harness engineering (Fowler): feedforward *guides* steer before acting; feedback *sensors* correct
after.

## Context

Today the gate is computational, one-shot, verdict-only: on red the supervisor *halts*; it never feeds the
failure back to the agent. Harness engineering frames this as feedback-only — the missing piece is a
*self-correction loop* that pairs feedforward guides with feedback sensors so the agent fixes issues before a
human sees them. We also want an *inferential* sensor (a review agent) the computational gate cannot express.

But junji's load-bearing invariant — in every connector ADR — is "done = ✅ + commit + gate green; the gate is
commands that exit 0, **never a judgment call**; never trust the agent." A non-deterministic judge cannot be
allowed to decide "done."

## Why

- **The conservative-only judge dissolves the conflict.** The judge can only ever be *more* conservative
  (extend the loop, or halt for a human), **never** *less* (never pass work the deterministic gate rejects).
  The computational gate stays the sole thing that can say "yes," so "never a judgment call" survives; the
  judge is a sensor that says "not yet, here's why." It mirrors human review: request-changes blocks, approve
  never bypasses CI.
- **Anubis stays thin, like the driver.** It edits nothing; coder and judge are both agent turns through the
  connector; anubis holds only loop / sensor / feedback / budget control. "Intelligence lives in the agent,
  not the orchestrator" survives one level down.
- **Junji-agnostic ⇒ reusable.** Knowing nothing of phases / commits / worklog, anubis drops into any repo
  standalone; junji is just one caller.
- **In-process, not subprocess.** Anubis is trusted harness code, the same tier as the supervisor; the
  subprocess + on-disk-contract discipline exists to distrust the *agent*, which is still a fresh subprocess
  per turn via the connector. `lib + bin` means standalone `anubis` and in-process junji share one code path.
- **Opt-in.** The default junji flow is unchanged; a flag enables the loop — matching the "I want it as an
  option" requirement and de-risking rollout.

## Considered options

- **Judge can hard-block "done" (authoritative)** — rejected *for junji*: breaks "never a judgment call."
  Retained as a *standalone* configuration for no-oracle tasks ("make this UI nicer"), where the user
  knowingly accepts non-determinism. Anubis supports per-sensor authoritative/advisory; junji always pins the
  judge advisory + a computational gate authoritative.
- **Persistent agent session across iterations** — rejected: forces a session lifecycle into the shared
  connector and breaks disposable-context; fresh-per-iteration keeps the port one-shot.
- **junji shells out to an `anubis` binary (subprocess + verdict file)** — rejected: a process wall buys no
  safety against trusted code; in-process is type-safe and drift-free.
- **Let the judge write `FEEDBACK.md`** — rejected: the judge is read-only; anubis is the *sole writer*, so
  the judge stays a pure sensor with no side effects.

## Consequences

- New crate `anubis` (lib + bin). `gate.rs` + `GateOutcome` move here as the canonical computational sensor.
- `FEEDBACK.md` is a new on-disk artifact during a loop; anubis is its sole writer; a fresh coder turn
  rehydrates from working tree + `FEEDBACK.md` + spec.
- junji's `next` re-splits into **Plan** (agent) → **Build** (anubis) → **Seal** (agent) → contract check,
  behind the opt-in flag. The junji skill (`SKILL.md`, `HOW-WE-WORK.template.md`, `phase-plan.template.md`)
  documents the 3-act flow; the agent's protocol stops after Plan when anubis is driving.
- Budget exhaustion without convergence → `not-converged` → junji **halts** (same model as a red gate or a
  stall); `FEEDBACK.md` persists for the human.
- The judge needs *structured* output (at least a blocking-vs-nit signal) so anubis can apply the
  conservative-only rule programmatically — defined together with the `FEEDBACK.md` format.
- **Verification is unchanged for junji:** anubis's `verdict.converged` is an *input* to the contract, not a
  replacement. "done" is still phase ✅ + a new commit + gate green.
