# Anubis

The self-correction harness. Anubis drives a coding agent to converge a working tree to "green" against a
configured set of **sensors** — applying **guides** before each attempt and **feedback** after — then yields
a **verdict**. It is *junji-agnostic* and callable on any repo: it knows nothing of phases, commits, or
worklogs. Like the driver, it is **thin** — all engineering intelligence lives in the coding agent and the
judge, never in anubis. It reaches every agent through the shared `acp-connector` (the same port the junji
supervisor uses); it never edits the working tree itself.

## Language

**Anubis**:
The whole harness — the loop, the sensors, the feedback thread, and the verdict together. A junji-agnostic
component: it takes a spec + sensors + guides + budget, converges the tree, and returns a verdict. Commits
nothing, marks nothing.
_Avoid_: driver, supervisor (those are junji), linter, CI, agent.

**Loop**:
The control cycle anubis runs: `implement → sense → write feedback → correct → sense → …` until convergence
or budget exhaustion. The brain of anubis; carries no knowledge of *what* the code should be.
_Avoid_: pipeline, workflow, orchestrator.

**Iteration**:
One pass of the loop — a single fresh agent **turn** (implement or correct) followed by a sensing pass.
Anubis's unit of work; it sits *below* a junji phase (one phase contains one anubis loop). Each iteration is
a fresh agent process that rehydrates from the working tree + `FEEDBACK.md` + the spec.
_Avoid_: phase, step, attempt-as-session.

**Sensor**:
A check anubis runs after an iteration to judge the produced code. Two kinds — computational and inferential
(below). A sensor produces signal that drives self-correction; declared **authoritative** or **advisory**.
_Avoid_: test, check, gate (the gate is *one* computational sensor), validator, linter.

**Computational sensor**:
A deterministic command or script; exit 0 ⇒ pass. fmt, lint, build, tests, the correctness oracle — the
relocated `gate.sh` is the canonical one. Fast, reliable. The only kind that can be authoritative for
convergence.
_Avoid_: oracle (that's one instance), gate-as-synonym-for-all-sensors.

**Inferential sensor** (the **Judge**):
A read-only agent turn that reviews the produced diff against the spec and emits findings — LLM review,
non-deterministic. Run with read-only permissions; it edits nothing and does not write `FEEDBACK.md` — it
emits findings as JSON, and anubis parses and persists them. Each finding carries a severity: *blocking*
(vetoes convergence) or *nit* (informational). Its findings can drive correction or cause a **halt**, but it
**never promotes work to "done"** — only computational sensors can say yes. The conservative-only rule. A
finding anubis cannot parse is surfaced but does not veto — the gate, not the judge, is the authority.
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

**Feedback thread** (`FEEDBACK.md`):
The on-disk, append-only record of sensor and judge findings. Anubis is its **sole writer**; the coder reads
it on the next iteration. The durable channel that carries correction context across fresh, memoryless agent
turns — the loop's analogue of the worklog's carry-forward decisions.
_Avoid_: log, report, review comments, transcript.

**Spec**:
The task anubis is converging toward — caller-supplied, opaque to anubis. When junji is the caller, the spec
*is* the phase plan (`phases/phase-NN-*.md`), whose `Explicitly out` list doubles as scope guardrails.
Standalone, it is any task description.
_Avoid_: phase plan (that's junji's name for one kind of spec), ticket, requirements.

**Budget**:
The bound on the loop — a maximum iteration count and/or token ceiling. Exhaustion *without* convergence
yields a `not-converged` verdict; the caller decides what that means (junji halts).
_Avoid_: timeout, retry limit, max-turns.

**Verdict**:
The loop's terminal result that anubis returns: `converged` (all authoritative sensors green, no unresolved
blocking judge findings) or `not-converged` (budget exhausted). Reports the final per-sensor states, the
judge's findings, and iterations used. Anubis returns it; the caller owns the consequence — "done" is never
anubis's word.
_Avoid_: result, outcome, done, pass/fail.

## Flagged ambiguities

- **"Sensor" vs "gate"** — the **gate** (junji's verification bar) is *one* sensor: the terminal,
  authoritative, computational one. "Sensor" is the general category (computational + inferential). Never
  write "gate" to mean the whole sensor set.
- **"Judge" vs "done"** — the judge is *conservative-only*: its blocking findings can **veto** convergence
  (drive correction or force a halt), but it can **never** grant convergence or make work "done." Computational
  sensors decide the *pass* side of convergence; the judge can only subtract from it; the caller alone decides
  "done" (junji's contract). This is what keeps the driver's "never a judgment call" invariant intact.
- **"Guide" vs "feedback thread"** — two halves of the same coder prompt. Guides are *feedforward* (injected
  before acting, static). `FEEDBACK.md` is *feedback* (accumulated after acting, dynamic). Same prompt,
  opposite directions in time.
- **"Anubis" vs "junji"** — anubis is *junji-agnostic*; it knows no phases, commits, or worklog. junji is one
  caller of anubis (Act 2 of its per-phase flow). An anubis **iteration** is below a junji **phase**; anubis's
  `verdict.converged` is an input to junji's **contract**, not a replacement for it.

## Example dialogue

**Dev:** The tests pass but the judge says the error handling is sloppy. Is the phase done?
**Expert:** No — but not because the judge blocks "done." The judge is advisory: its finding goes into
`FEEDBACK.md` and the next iteration's coder tries to fix it. Convergence is still decided by the
authoritative computational sensors. The judge can keep the loop going, or at budget force a halt — it just
can't *pass* the work.
**Dev:** And if it never satisfies the judge?
**Expert:** Budget exhausts, anubis returns `not-converged`, and the caller halts. For junji that means the
phase stays pending and a human looks at `FEEDBACK.md` to see where it stuck. Anubis itself commits nothing
and marks nothing.
**Dev:** Who told the agent our conventions up front?
**Expert:** The guides — feedforward, injected before it implemented. The judge's notes are feedback,
injected after. Same agent, both halves of the loop.
