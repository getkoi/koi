# 0080 — Every turn prompt is a file, with shared text included once

Status: accepted. Extends [ADR-0039](0039-yokai-owns-build-and-recovery.md), which moved the turn
prompts into `crates/yokai/prompts/`.

## Context

Three prompts were not files: the sensors, assessment and sandbox proposal prompts were one-line
`format!` strings in `src/preparation/`, untested and hard to read. They also prefixed a whole
policy file from `skills/yokai/references/`, including the review, smoke and save procedure that a
read-only proposal turn must not perform. Separately, one paragraph of unattended-work boundaries
was pasted into four prompts, and in the coder prompt it contradicted the build spec.

## Decision

- `prompts/propose-sensors.md`, `propose-assessment.md` and `propose-sandbox.md` hold the proposal
  prompts; `src/preparation/prompts.rs` fills them in one pass, so text inside a value is never
  read as a placeholder.
- Each policy file has a `## Review and approval` heading. `guidance::Operation::proposal` returns
  the text before it, and proposal prompts open with that. `yokai guidance` and the helper skill
  still get the whole file.
- `prompts/shared/unattended.md` and `prompts/shared/legacy-progress.md` hold the text several
  prompts include.
- Prompts state the target behaviour and end on a "Done when". A prohibition stays only as a
  guardrail (credentials, `git commit --amend`, discarding work), next to the positive target.
- `prompts/triage.md`, which no code included, is removed.

## Consequences

Tests and mocks match on phrases of the prompt text, so a wording change updates them in the same
commit (`crates/yokai/AGENTS.md` › Turn prompts).
