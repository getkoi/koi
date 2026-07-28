# Tengu

The self-correction implementation harness. Tengu drives a coding agent to converge a working tree to "green" against a
configured set of **sensors** — applying **guides** before each attempt and **feedback** after — then yields
a **verdict**. It is *junji-agnostic* and callable on any repo: it knows nothing of phases, commits, or
worklogs. Like the driver, it is **thin** — all engineering intelligence lives in the coding agent and the
judge, never in tengu. It reaches every agent through the shared `tori` crate (the same port the yokai
supervisor uses); it never edits the working tree itself.

## Language

**Tengu**:
The whole self-correction implementation harness — the loop, the sensors, the feedback thread, and the
verdict together. A junji-agnostic component: it takes a spec + sensors + guides + budget, converges the
tree, and returns a verdict. Commits nothing, marks nothing.
_Avoid_: driver, supervisor (those are yokai/junji), linter, CI, agent.

**Loop**:
The control cycle tengu runs: `implement → computational sensors → (judge if authoritative sensors
green) → write feedback → correct → …` until convergence or budget exhaustion. The brain of tengu;
carries no knowledge of *what* the code should be. The judge turn is skipped when any authoritative
computational sensor is red — it cannot grant convergence, so running it would only burn another
agent session.
_Avoid_: pipeline, workflow, orchestrator.

**Iteration**:
One pass of the loop — a single fresh coder **turn** followed by computational sensors, then (only
when those authoritative sensors are green) an optional judge turn. Tengu's unit of work; it sits
*below* a junji phase (one phase contains one tengu loop). Each coder/judge turn is a fresh agent
process that rehydrates from the working tree + `FEEDBACK.md` + the spec.
_Avoid_: phase, step, attempt-as-session.

**Sensor**:
A check tengu runs after an iteration to judge the produced code. Two kinds — computational and inferential
(below). A sensor produces signal that drives self-correction; declared **authoritative** or **advisory**.
_Avoid_: test, check, gate (the gate is the *aggregate* of authoritative computational sensors), validator, linter.

**Computational sensor**:
A deterministic command or script; exit 0 ⇒ pass. fmt, lint, build, tests, the correctness oracle —
junji/yokai discover these from `.koi/sensors/*.sh` (one script per sensor). Fast, reliable. The only
kind that can be authoritative for convergence.
_Avoid_: oracle (that's one instance), gate-as-synonym-for-all-sensors, gate.sh.

**Inferential sensor** (the **Judge**):
A read-only agent turn that reviews the produced diff against the spec and emits findings — LLM review,
non-deterministic. Run only after every authoritative computational sensor is green (otherwise skipped).
Run with read-only permissions; it edits nothing and does not write `FEEDBACK.md` — it emits findings as
JSON, and tengu parses and persists them. Each finding carries a severity: *blocking* (vetoes
convergence) or *nit* (informational). Its findings can drive correction or cause a **halt**, but it
**never promotes work to "done"** — only computational sensors can say yes. The conservative-only rule. A
finding tengu cannot parse is surfaced but does not veto — the gate, not the judge, is the authority.
_Avoid_: gate, approver, reviewer-as-authority, linter.

**Authoritative vs advisory**:
Three roles, by what a signal can do to convergence. An *authoritative* computational sensor is a **gate**:
it must be green. The **judge** is *advisory* in the conservative-only sense — its *blocking* findings
**veto** convergence (driving another correction, or a halt at budget) but can **never grant** it; the judge
cannot flip a red gate green. Everything else — advisory computational sensors, judge *nits* — is
**informational**: recorded to the feedback thread, decisive of nothing. So convergence ⇔ every authoritative
sensor green **and** no unresolved blocking judge finding.
_Avoid_: required/optional; "authoritative judge" (the judge is never a gate, only a veto).

**Guide**:
Feedforward context injected into the coder's prompt **before** it acts, to raise first-pass correctness —
either a file **reference** ("read these first") or a short **inline** imperative. Caller-supplied and static
for the run. The counterpart to feedback: a guide steers before, the feedback thread corrects after.
_Avoid_: rule, sensor (a sensor checks after), prompt, instruction.

**Turn prompt**:
Markdown-shaped string tengu builds for a Turn — Plan/Seal/build-spec (junji-oriented helpers) and
coder/judge (method-agnostic loop). Lives in `crates/tengu/prompts/`. Distinct from a **Guide**
(feedforward content) and a **Spec** (task body).
_Avoid_: skill, subagent, system prompt, guide.

**Feedback thread** (`FEEDBACK.md`):
The on-disk, append-only record of sensor and judge findings. Tengu is its **sole writer**; the coder reads
it on the next iteration. The durable channel that carries correction context across fresh, memoryless agent
turns — the loop's analogue of the worklog's carry-forward decisions.
_Avoid_: log, report, review comments, transcript.

**Spec**:
The task tengu is converging toward — caller-supplied, opaque to tengu. When junji is the caller, the spec
*is* the phase plan (`phases/phase-NN-*.md`), whose `Explicitly out` list doubles as scope guardrails.
Standalone, it is any task description.
_Avoid_: phase plan (that's junji's name for one kind of spec), ticket, requirements.

**Budget**:
The bound on the loop — a maximum iteration count and/or token ceiling. Exhaustion *without* convergence
yields a `not-converged` verdict; the caller decides what that means (junji halts).
_Avoid_: timeout, retry limit, max-turns.

**Verdict**:
The loop's terminal result that tengu returns: `converged` (all authoritative sensors green, no unresolved
blocking judge findings) or `not-converged` (budget exhausted). Reports the final per-sensor states, the
judge's findings, and iterations used. Tengu returns it; the caller owns the consequence — "done" is never
tengu's word.
_Avoid_: result, outcome, done, pass/fail.

## Flagged ambiguities

- **"Sensor" vs "gate"** — a **sensor** is one check (computational or inferential). Junji's **gate** is the
  aggregate verification-bar verdict: every authoritative computational sensor from `.koi/sensors/` must
  be green. Never write "gate" for a single script, or "sensor" for the whole bar.
- **"Judge" vs "done"** — the judge is *conservative-only*: its blocking findings can **veto** convergence
  (drive correction or force a halt), but it can **never** grant convergence or make work "done." Computational
  sensors decide the *pass* side of convergence; the judge can only subtract from it; the caller alone decides
  "done" (junji's contract). This is what keeps the driver's "never a judgment call" invariant intact.
- **"Guide" vs "feedback thread"** — two halves of the same coder prompt. Guides are *feedforward* (injected
  before acting, static). `FEEDBACK.md` is *feedback* (accumulated after acting, dynamic). Same prompt,
  opposite directions in time.
- **"Tengu" vs "junji"** — tengu is *junji-agnostic*; it knows no phases, commits, or worklog. junji is one
  caller of tengu (Act 2 of its per-phase path). An tengu **iteration** is below a junji **phase**; tengu's
  `verdict.converged` is an input to junji's **contract**, not a replacement for it.

## Example dialogue

**Dev:** The tests pass but the judge says the error handling is sloppy. Is the phase done?
**Expert:** No — but not because the judge blocks "done." The judge is advisory: its finding goes into
`FEEDBACK.md` and the next iteration's coder tries to fix it. Convergence is still decided by the
authoritative computational sensors. The judge can keep the loop going, or at budget force a halt — it just
can't *pass* the work.
**Dev:** And if it never satisfies the judge?
**Expert:** Budget exhausts, tengu returns `not-converged`, and the caller halts. For junji that means the
phase stays pending and a human looks at `FEEDBACK.md` to see where it stuck. Tengu itself commits nothing
and marks nothing.
**Dev:** Who told the agent our conventions up front?
**Expert:** The guides — feedforward, injected before it implemented. The judge's notes are feedback,
injected after. Same agent, both halves of the loop.
