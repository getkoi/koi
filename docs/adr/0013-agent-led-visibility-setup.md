# Agents prepare visibility connections; users approve the result

Status: discovery mechanism superseded by [ADR-0014](0014-host-agents-own-jira-operations.md).
The exact user-approval boundary remains in force.

Jira setup should begin with a board URL and an accepted backlog. The shared adapter reads the
site's metadata, recommends a supported hierarchy, resolves the signed-in Reporter and configured
field defaults, and proposes status mappings from the board's columns and each issue type's
workflow. The coding agent handles the resulting configuration and asks users only about unresolved
business choices. Authentication stays in the host credential flow.

A read-only preparation returns a complete reviewable profile or named unresolved questions.
It does not enable publication. The agent presents the destination, hierarchy, Reporter/defaults,
status mappings and automatic-publication scope, then saves the exact user-approved preparation.
The reviewed content is bound to the board revision and previous connection; saving refreshes Jira
metadata and rejects changed results. Explicit approval in chat satisfies the review boundary without
requiring a second CLI confirmation. Standalone Junji and Yokai share this contract. Existing
connection fields and other efforts' settings survive setup, and draft work still never publishes.
