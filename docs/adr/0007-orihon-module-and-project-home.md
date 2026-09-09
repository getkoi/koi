# 0007 — Orihon module and project home under `.koi/orihon/`

- **Status**: Accepted
- **Date**: 2026-09-05

## Context

koi separates durable project infrastructure under `.koi/` from Junji's disposable
working folder at `.koi/run/` (ADR-0004). Orihon is a new independent module for
agent-authored, human-reviewed artifacts. It needs a stable project-local home without
becoming a Junji verb or being removed by `consolidate`. Its disposable draft workspace
must not create accidental Git changes, while a user must be able to preserve an
artifact as an ordinary project record.

## Decision

Orihon ships as an independent `orihon` CLI crate and the exported `skills/orihon/`
helper skill. It is not part of Junji verb dispatch and does not participate in Yokai's
phase driver.

`.koi/orihon/` is Orihon's project-home root and survives Junji consolidation. Draft
artifact bundles live below its local artifact workspace. `orihon ignore` shows the
repository ignore change and applies it only after the user confirms. Durable promotion
always asks the user for a destination, then moves the complete bundle to the selected
normal project location.

## Consequences

Orihon's project state is discoverable under the existing `.koi/` root without adding a
second top-level convention. Draft artifacts stay disposable and Git-clean after the
user enables the ignore rule. A durable artifact becomes a visible Git change at a
user-chosen path. Junji's fixed method vocabulary and working-folder lifecycle remain
unchanged.
