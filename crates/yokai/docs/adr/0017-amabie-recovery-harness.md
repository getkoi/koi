# 0017 — Amabie is the recovery harness

Status: superseded by [0039](0039-yokai-owns-build-and-recovery.md)

## Decision

Repair and triage live in the **`amabie`** crate (`lib + bin`), parallel to **tengu**:

- Owns repair/triage **turn prompts**, parsers, `triage_step`, and `RECOVERY.md` note helpers.
- Exposes `amabie::run(RunRequest, connector, events) -> (TurnSummary, text)`.
- Yokai **classifies** contract failures and decides whether to call Amabie; Amabie does not
  declare a phase done.

## Context

Recovery deserves the same harness shape as tengu's turn loop — a standalone crate with its own
prompts, parsers, and CLI.

## Why

- **Symmetric harness family** — tengu (Plan → Build → Seal loop), amabie (recovery).
- **Standalone debug** — `amabie run --mode repair|triage` without driving a full phase.
- **Thin driver** — yokai keeps contract classification and tengu re-entry on grant.

## Consequences

- Workspace member `crates/amabie`; yokai depends on it.
- `yokai::recovery` retains `repairable` (needs driver `ContractFacts`) and re-exports amabie
  helpers for call-site convenience.
