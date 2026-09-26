# 0008 — Selection comments and derived presentation anchors

- **Status**: Accepted (extended by [0011](0011-comment-mode-element-targets.md))
- **Date**: 2026-09-12

## Context

ADR 0002 records comments against a semantic component id plus optional quote
evidence. Early reader chrome offered a dropdown of titled components. That
missed the common case: a person selects a sentence mid-prose and wants the
comment next to that selection. Re-anchoring after a live source edit also
needed a split between what was stored and what the reader currently paints.

## Decision

Any readable text in the artifact can receive a comment. A selection captures
the nearest component id, a source span hint, and a text quote with prefix and
suffix. Comments without a selection still target a component id.

The JSONL event stores that **historical target** and never changes it. The
reader derives a **presentation anchor** on each source revision: matching
component id, then unique quote inside that component, then unique quote in
the document. Failure is visible as stale. Zen mode hides comment chrome; it
does not drop stored events.

## Consequences

Reviewers can mark a claim without the author wrapping it in a titled
component. Agents keep an immutable target they can act on after edits.
Re-anchoring can fail after a large rewrite, and those comments stay in the
log as stale rather than being silently moved. The reader must keep selection
capture, highlight painting, and re-anchor logic in step with the render AST.
