# 0003 — Native ACP connector only

Status: accepted — amended by [0066](0066-autonomous-permission-and-non-retention.md): the three
user-facing permission modes are gone; Tori keeps two internal postures (approve-all for write
roles, approve-reads for read-only roles). Amended by [0073](0073-agents-from-the-acp-registry.md): Tori holds
no per-agent recipes and no `npx` fallback; the caller resolves each agent's launch from `PATH` or a
`koi agents install`.

## Decision

The driver speaks ACP directly via the `agent-client-protocol` crate through **`NativeAcpConnector`**
— the sole **`AgentConnector`** implementation. There is no `--connector` flag and no alternate
connector backend. **`PermissionMode`** exposes three coarse modes (approve-all / approve-reads /
deny-all), evaluated in Rust via the `request_permission` callback. The **`AgentConnector` trait**
stays: it keeps the supervisor agent-agnostic and leaves the port open for a future connector
without touching the supervisor.

## Why

- **One code path.** Model selection and every ACP feature are implemented once — no second event
  mapping to keep in sync.
- **Controlled dependency surface.** Node is confined to the Claude and Codex adapters; Cursor and
  OpenCode serve ACP natively.
- **The port stays thin.** The trait is nearly free, keeps the supervisor untouched and agnostic,
  and documents the seam for a plausible future connector.

## Considered options

- **Remove the `AgentConnector` trait too (single concrete type)** — rejected: the trait keeps the
  supervisor agent-agnostic and documents the port; a future connector can plug in without a
  supervisor rewrite.
- **Native ACP as the sole connector behind the retained trait** — chosen.

## Consequences

- **Agents are claude + cursor + opencode + codex.** Each agent's adapter recipe lives in
  `agent_command`. Cursor and OpenCode serve ACP natively; Claude and Codex use Node adapters
  (`@agentclientprotocol/claude-agent-acp` and `@agentclientprotocol/codex-acp`).
- **`doctor` preflights the native path** (node for the Claude and Codex adapters, `cursor-agent`
  for Cursor, `opencode` for OpenCode).
- **Verification never trusts the connector:** "done" = phase `[done]` + new commit + gate green.
