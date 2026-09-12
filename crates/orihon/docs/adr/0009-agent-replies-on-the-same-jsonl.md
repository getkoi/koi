# 0009 — Agent replies on the same JSONL

- **Status**: Accepted
- **Date**: 2026-09-12

## Context

A submitted comment often asks a question rather than requesting an edit.
Putting the answer only in chat loses it when the next window opens. A second
store next to `feedback.jsonl` would split the review record the bundle is
supposed to keep together.

## Decision

`orihon reply <id> --to <feedback_id> --body "..."` appends one
`agent_replied` event to the same `feedback.jsonl`. The event points at the
human comment id and carries its own reply id. The reader shows it as Agent
in that thread. The server remains the only writer; the CLI posts through the
open artifact's loopback service.

`agent_acknowledged` and `comment_resolved` stay later append-only events on
the same log.

## Consequences

A promoted bundle keeps questions and answers with the source. Agents answer
in-thread without inventing a parallel conversation file. The log grows with
every reply, and a reply to a stale comment still records against the
historical target. The skill must treat a comment that asks for an answer as
a reply, not as a silent source edit.
