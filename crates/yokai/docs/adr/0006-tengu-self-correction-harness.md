# 0006 — Tengu: a self-correction harness with an advisory judge

Status: accepted — depends on [0005](0005-workspace-split-extract-acp-connector.md); glossary in
[`crates/tengu/CONTEXT.md`](../../../tengu/CONTEXT.md)

## Decision

**`tengu`** is a *junji-agnostic* crate that drives a coding agent to converge a working tree to
"green" against configured **sensors**, applying **guides** (feedforward) before each iteration and
a **feedback thread** (`FEEDBACK.md`) after. Sensors are **computational** (commands, exit 0 ⇒
pass) or **inferential** (the **judge**, a read-only agent turn). The judge is **advisory-only**:
it can drive correction or, unresolved at budget, force a halt, but it **never** promotes work to
"done" — only computational sensors decide convergence. Tengu takes `spec + sensors + guides +
budget`, returns a `Verdict`, and **commits nothing, marks nothing**. Yokai calls it **in-process**
as Act 2 of the `next` flow (Plan → Build → Seal). Each iteration is a **fresh agent turn**; the
connector ([0005](0005-workspace-split-extract-acp-connector.md)) is tengu's only agent-facing
dependency. The model is from harness engineering (Fowler): feedforward *guides* steer before
acting; feedback *sensors* correct after.

## Context

The gate is computational, one-shot, verdict-only: on red the supervisor *halts*; it never feeds the
failure back to the agent. Harness engineering frames this as feedback-only — the missing piece is a
*self-correction loop* that pairs feedforward guides with feedback sensors so the agent fixes
issues before a human sees them. An *inferential* sensor (a review agent) expresses checks the
computational gate cannot.

Yokai's load-bearing invariant — in every connector ADR — is "done = ✅ + commit + gate green; the
gate is commands that exit 0, **never a judgment call**; never trust the agent." A
non-deterministic judge cannot be allowed to decide "done."

## Why

- **The conservative-only judge dissolves the conflict.** The judge can only ever be *more*
  conservative (extend the loop, or halt for a human), **never** *less* (never pass work the
  deterministic gate rejects). The computational gate stays the sole thing that can say "yes," so
  "never a judgment call" survives; the judge is a sensor that says "not yet, here's why." It
  mirrors human review: request-changes blocks, approve never bypasses CI.
- **Tengu stays thin, like the driver.** It edits nothing; coder and judge are both agent turns
  through the connector; tengu holds only loop / sensor / feedback / budget control. "Intelligence
  lives in the agent, not the orchestrator" holds one level down.
- **Junji-agnostic ⇒ reusable.** Knowing nothing of phases / commits / worklog, tengu drops into
  any repo standalone; yokai is just one caller.
- **In-process, not subprocess.** Tengu is trusted harness code, the same tier as the supervisor;
  the subprocess + on-disk-contract discipline exists to distrust the *agent*, which is still a
  fresh subprocess per turn via the connector. `lib + bin` means standalone `tengu` and in-process
  yokai share one code path.

## Considered options

- **Judge can hard-block "done" (authoritative)** — rejected *for yokai*: breaks "never a judgment
  call." Retained as a *standalone* tengu configuration for judgment-heavy tasks without a strong
  computational bar ("make this UI nicer"),
  where the user knowingly accepts non-determinism. Tengu supports per-sensor
  authoritative/advisory; yokai always pins the judge advisory + computational sensors authoritative.
- **Persistent agent session across iterations** — rejected: forces a session lifecycle into the
  shared connector and breaks disposable-context; fresh-per-iteration keeps the port one-shot.
- **Yokai shells out to a `tengu` binary (subprocess + verdict file)** — rejected: a process wall
  buys no safety against trusted code; in-process is type-safe and drift-free.
- **Let the judge write `FEEDBACK.md`** — rejected: the judge is read-only; tengu is the *sole
  writer*, so the judge stays a pure sensor with no side effects.

## Consequences

- Crate `tengu` (lib + bin). Computational sensor execution and outcomes live here.
- `FEEDBACK.md` is an on-disk artifact during a loop; tengu is its sole writer; a fresh coder turn
  rehydrates from working tree + `FEEDBACK.md` + spec.
- Yokai's `next` runs **Plan** (agent) → **Build** (tengu) → **Seal** (agent) → contract check. The
  junji skill (`SKILL.md`, `HOW-WE-WORK.template.md`, `phase-plan.template.md`) documents the
  3-act flow; the agent's protocol stops after Plan when tengu is driving.
- Budget exhaustion without convergence → `not-converged` → yokai **halts** (same model as a red
  gate or a stall); `FEEDBACK.md` persists for the human.
- The judge needs *structured* output (at least a blocking-vs-nit signal) so tengu can apply the
  conservative-only rule programmatically — defined together with the `FEEDBACK.md` format.
- **Verification is unchanged for yokai:** tengu's `verdict.converged` is an *input* to the
  contract, not a replacement. "done" is still phase ✅ + a new commit + gate green.
