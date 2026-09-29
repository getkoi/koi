# Explicit assessment approval and focused setup steps

Status: accepted. Amends assessment acceptance and setup layout in
[ADR-0058](0058-flow-pace.md) and [ADR-0059](0059-discoverable-project-setup.md).
Startup and navigation are further amended by [ADR-0061](0061-setup-timeline-and-final-review.md).

## Context

Flow saved complete agent-generated assessments before the operator could review them. Setup also
repeated saved runtime values above an editable draft, accepted only uppercase field shortcuts,
and placed primary actions far below their content.

## Decision

New and edited phase assessments wait at **Review phases** in both Flow and Detail. Only
**Approve and continue** saves the choices and advances. Completeness, generation, editing, and
changing pace never imply approval. Existing complete, human-approved YAML remains authoritative;
startup does not add another approval or receipt.

Flow still starts automatically after readiness passes. Detail, `yokai setup`, and cockpit setup
wait for **Start run**. Pace controls live in Advanced; the existing `d` shortcut remains available
except where sandbox Details uses it to edit a Dockerfile.

Setup gives each decision a numbered heading, one instruction, relevant content, and nearby actions.
Assessment has its own step. The runtime form shows only current draft values. Paths, saved tier
details, theme, and pace controls live in Advanced or Details. Approval-critical commands, reasons,
gaps, replacement effects, and failures remain available during review. Short forms use their
content height; review lists and inspectors adapt to terminal width.

Runtime fields accept lowercase and uppercase `a`, `m`, `e`, and `i`. Keyboard shortcuts, clicks,
and Tab/Enter use the same controls. Text inputs and model search retain normal letter entry.
Focus stays on the edited field when a dialog closes and scrolls into view when moved.

## Consequences

- Generated and edited choices remain drafts until explicit approval; exit preserves saved YAML.
- The runtime form cannot contradict itself with a stale saved-value header.
- Regression checks cover approval in both paces, disk preservation, input isolation, equivalent
  control dispatch, and compact/wide layouts.
