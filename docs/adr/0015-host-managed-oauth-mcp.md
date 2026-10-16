# The agent host owns Jira OAuth and the MCP connection

Junji connect uses the publishing agent host's official Atlassian Jira MCP connection and browser
OAuth. Koi does not implement Jira login, hold tokens, refresh credentials, or proxy MCP calls.
The new connection workflow is OAuth-only. Existing OS credentials are left untouched, and saved
profiles, issues, bindings and receipts survive explicit reconnection.

The reviewed publisher names its agent host and MCP server. Publication stays attached to that
host rather than following coding candidates or model tiers. ACP does not guarantee that a new
session inherits configured servers or reuses OAuth; missing access is reported as pending rather
than triggering token copying, an API fallback, another agent, or unattended login. Users complete
OAuth through the host's interactive connection UI, never through Koi or chat.

Direct MCP replaces the scoped proxy in ADR-0014. The runtime still enforces accepted work,
publication requests, exact local approval and completion proofs. The trusted host and publishing
agent enforce remote tool use. Reported reads are checked for destination, identity, mapping and
content, but they are agent-reported evidence, not an independent transport audit. Koi cannot
intercept each remote write or prove the provenance of a reported response. This boundary is
accepted to remove custom credential and mediation infrastructure. Missing readbacks and uncertain
creates remain pending or require reconciliation, never blind creation retries.

Approval freshness repeats the exact discovery reads through the saved host and compares reported
results plus local board/profile hashes. Publication failure never changes local engineering
verdicts. Headless authentication problems leave delivery pending and never open sign-in.
