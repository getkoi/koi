# Host agents choose Jira operations; the runtime owns publication authority

Status: credential proxy and publication evidence boundary superseded by [ADR-0015](0015-host-managed-oauth-mcp.md).

Jira discovery and operation selection belong to a dedicated host-side agent using MCP tools,
not a growing collection of provider-specific setup rules in the runtime. Junji exposes connection
setup as `connect`: a board URL, secure authentication when needed, and one readable approval.
The agent resolves technical configuration and asks only about unresolved business choices.

The local board remains authoritative. The runtime determines which accepted work and verified
progress may be published, retains issue bindings and delivery receipts, and prevents duplicate or
out-of-scope publication. A failed or interrupted agent turn leaves publication pending or requiring
review; agent narration never establishes local completion or successful remote delivery.

The publisher is separate from sandboxed coding agents. ACP supplies its MCP connection, while
credentials stay in the host credential transport rather than prompts or project files. Setup
inspection cannot mutate Jira. Publication is limited to the reviewed destination and accepted work;
existing authorization continues to cover later accepted cards. Reconnection preserves existing
bindings and does not itself authorize issue creation.

This supersedes the runtime-owned discovery and recommendation mechanism in ADR-0013, while
retaining its user-approval boundary. It changes how the adapter in ADR-0012 translates work,
not the local execution model or the proposal/acceptance contract.

Approval freshness replays the successful read-only MCP discovery calls and compares their observed
results. It does not require a second agent to independently produce identical prose or settings.
Existing saved profiles and issue bindings remain compatible; the user-facing simplification does
not require migration or republishing existing issues.
