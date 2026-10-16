# Publish through the connected host's OAuth MCP

The publisher uses the host and named Jira MCP connection reviewed by Junji connect. It does not
inherit coding models, tier fallbacks, or runtime agent overrides. This supersedes the credential
proxy in ADR-0063 and follows framework ADR-0015. Coding turns do not receive Koi-injected Jira
connections. The publishing agent uses host-managed OAuth without a Koi token store or refresh loop.

Verified local progress remains the supervisor's responsibility. Publication reads are reported by
the trusted publishing agent rather than independently audited by a Koi proxy. Unavailable host
connections and authentication requiring interaction leave publication pending while local work
continues. Reconnection is explicit, preserves issue bindings and requires review before host changes.
