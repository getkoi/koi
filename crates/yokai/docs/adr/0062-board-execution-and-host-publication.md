# Board execution and host publication

Status: native Jira operation selection superseded by [ADR-0063](0063-host-publishing-agent.md).
Local board ownership, verification, and host-only publication remain in force.

The driver consumes the mandatory local board from framework ADR-0012 instead of parsing a
generated Markdown summary. Native mutations share schema and lock/revision semantics with
Junji's standalone binary. Seal completion remains provisional until the existing on-disk contract
succeeds; recovery can restore runnable state, and only verified outcomes authorize publication.

Optional Jira MCP work runs as a native host-side task from the shared `koi-board` Rust library.
Standalone Junji uses the thin `junji-board` binary over that same library. This keeps OAuth credentials in the host credential store and avoids making
coding agents responsible for supervisor-owned progress. Sandbox re-entry records local events;
it never authenticates or publishes directly. Durable publication receipts and a single-writer
lease allow restart reconciliation, while failures remain pending without changing engineering
verdicts. Tori remains an ACP connector with no provider-specific interface changes.

Pending backlog review is enforced by the shared scheduler and stage mutations. Existing in-flight
work may finish, but no new card starts and an empty unaccepted effort is never reported complete.
Review-only marker/revision/pointer changes and the non-executable proposal artifact do not invalidate
an otherwise committed phase. This exemption compares all accepted board facts to the committed
board; scope, status, outcome or unrelated metadata edits remain subject to clean-tree verification.
Completion evidence still comes exclusively from the verified commit.
