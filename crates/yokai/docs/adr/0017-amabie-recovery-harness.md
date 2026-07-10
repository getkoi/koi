# 0017 — Amabie is the recovery harness

Status: accepted

## Decision

Extract repair and triage into a new **`amabie`** crate (`lib + bin`), parallel to oni and tengu:

- Owns repair/triage **turn prompts**, parsers, `triage_step`, and `RECOVERY.md` note helpers.
- Exposes `amabie::run(RunRequest, connector, events) -> (TurnSummary, text)`.
- Yokai **classifies** contract failures and decides whether to call Amabie; Amabie does not
  declare a phase done.

## Context

Recovery lived entirely in `yokai::recovery` and the supervisor, while oni/tengu already owned
their turn loops. Healing deserved the same harness shape.

## Why

- **Symmetric harness family** — oni (one turn), tengu (loop), amabie (recovery).
- **Standalone debug** — `amabie run --mode repair|triage` without driving a full phase.
- **Thin driver** — yokai keeps contract classification and tengu re-entry on grant.

## Consequences

- Workspace member `crates/amabie`; yokai depends on it.
- `yokai::recovery` retains `repairable` (needs driver `ContractFacts`) and re-exports amabie
  helpers for call-site convenience.
