# Amabie

The recovery harness. Amabie runs a scoped agent Turn to **repair** a green-gate
bookkeeping miss or **triage** a tengu non-convergence, then returns the turn's
summary and emitted text. It never declares a phase done — the driver re-checks
the contract on disk.

## Language

**Amabie**:
The recovery harness: repair and triage turns, their turn prompts, parsers, and
`RECOVERY.md` note helpers. Yokai classifies whether to call it; Amabie owns how
the recovery turn is phrased and what it emits.
_Avoid_: driver, supervisor, self-heal, retry.

**Repair**:
A recovery turn when the gate is green and the phase is marked done but a
deliverable was left uncommitted. The turn commits only the genuine deliverable.
_Avoid_: fix, patch.

**Triage**:
A read-only recovery turn when tengu did not converge. It diagnoses `FEEDBACK.md`
and may grant one more bounded tengu run; it never edits code.
_Avoid_: retry, second opinion-as-authority.

**Turn prompt**:
Markdown-shaped string Amabie builds for a recovery Turn (`prompts/repair.md`,
`prompts/triage.md`).
_Avoid_: skill, subagent, system prompt.
