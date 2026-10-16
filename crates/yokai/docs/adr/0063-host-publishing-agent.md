# A host-side agent publishes supervisor-authorized progress

Status: connection ownership and publisher selection superseded by [ADR-0064](0064-pinned-host-oauth-publication.md).

Yokai delegates Jira discovery and operations to a host-side publishing agent over the existing
Tori ACP connector. Coding turns remain unable to publish progress: the supervisor first verifies
local execution and supplies only authorized publication work to the publisher. This replaces the
native Jira operation-selection policy in ADR-0062, not supervisor ownership of engineering verdicts.

Generic MCP server configuration belongs to Tori session setup, including restored sessions and
transport capability checks. Jira policy and credentials do not belong to the ACP connector.
Publication stays outside the execution sandbox, reuses durable bindings and delivery receipts,
and remains optional and recoverable when an agent or the external service is unavailable.
