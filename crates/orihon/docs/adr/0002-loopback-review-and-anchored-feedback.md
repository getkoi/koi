# 0002 — Loopback review service and anchored feedback

- **Status**: Accepted
- **Date**: 2026-09-05

## Context

An open Orihon artifact needs local browser interactions and a separate agent CLI to
read submitted feedback. Comments must identify both the rendered element and its
origin in MDX, then remain useful after a live source update. Feedback must be durable
and must not expose in-progress reader drafts to an agent watcher. Repeated opens must
coordinate a single writer for an artifact's feedback log.

## Decision

Orihon runs one loopback-only Axum service per open artifact. It provides versioned HTTP
JSON endpoints for source and feedback, plus resumable server-sent events for live
reload and `orihon watch`. Clients address artifacts by ID, not port. The service is
coordinated by an atomically created PID descriptor with a random instance ID and health
check; advisory file locks are not used in v1.

Feedback is an append-only JSONL event log. Clicking Send batch appends one atomic
`batch_submitted` event containing every submitted comment and structured response.
Each comment records its source revision, stable semantic component ID, source span, and
text quote with surrounding context. The reader live-reloads changed source and
re-anchors comments when possible; unresolved comments are visibly stale.

## Consequences

The agent can retrieve coherent feedback batches on demand or through bounded waiting and
SSE. JSONL remains readable and reviewable as a durable record when a bundle is promoted.
The local-only service trusts same-user local processes and must reject cross-origin
browser requests. PID descriptors need atomic creation, instance health checks, and
stale-process recovery; a small concurrent-start race remains accepted in v1.
