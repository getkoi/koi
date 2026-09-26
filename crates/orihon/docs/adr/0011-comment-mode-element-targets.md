# Comment mode targets blocks and selected text

- **Status**: Accepted
- **Date**: 2026-09-19

## Context

ADR 0008 lets a reviewer select any readable text. Comments without a selection
still stored a component id, but the reader only opened a composer from a text
range, and commenting was always on. Reviewers also need to mark a catalog block
(a Decision, FileCard, note) without selecting a sentence. Hover-inspect that
fires while filling a Question form is noise.

## Decision

Commenting is **Comment mode**, off until Ctrl/⌘I or the statusline Comment
toggle (ignored inside fields). The UI string is Comment, never Inspect. While
on, hover any block in the artifact column (not a `commentable` whitelist; skip
TOC, chrome, rail, statusline, composer). Click comments that element. Selecting
≥2 characters comments the quote and does not also fire the block-click path.
Question controls still work when Comment mode is off.

The JSONL **historical target** gains optional `origin`: `"selection"` | `"element"`.
Missing `origin` means selection. Element comments keep `component_id`, optional
`source_span`, and a display excerpt in `text_quote` when one exists. Re-anchor
resolves element comments by component id even if the excerpt moved. Selection
comments keep quote-based re-anchor. History is still never rewritten.

## Consequences

A later agent can tell a block mark from a sentence mark. MDX stays the authoring
surface; no new catalog components are required. Existing JSONL without `origin`
still loads. Comment mode must be on before hover or selection opens the composer.
