# 0067 — Track the latest ACP SDK major, speak stable protocol v1

Status: accepted. Refines the SDK choice in [ADR-0003](0003-native-acp-connector-only.md).

## Decision

Tori follows the newest major release of the `agent-client-protocol` Rust SDK (5.x at the time of
writing) and keeps speaking **stable ACP protocol v1**:

- connections start with `Client.v1()` and initialize with `ProtocolVersion::V1`;
- no `unstable_*` Cargo feature is enabled, `unstable_protocol_v2` included;
- only the SDK features Tori uses are enabled (`process`, to spawn the adapter).

The SDK major and the protocol version are separate choices. A new SDK major is adopted when it
lands; a new protocol version, or an unstable protocol feature, is adopted only when it is
stabilized and Tori needs it, with its own decision record.

The SDK pins one exact schema release (`agent-client-protocol-schema`), so message types are used
through `agent_client_protocol::v1::schema`, never through a direct schema dependency.

## Why

- SDK releases carry the fixes Tori depends on: process-group shutdown of `npx`-wrapped adapters,
  bounded stderr capture, redacted warning logs, and new schema fields that parse instead of
  failing. Staying on an old major means backporting none of that.
- Every agent Tori drives today (Claude and Codex adapters, Cursor, OpenCode) speaks v1. The draft
  v2 protocol and the `unstable_*` features may change in any SDK minor release, which would turn
  routine `cargo update` runs into protocol changes.

## Considered options

- **Stay on SDK 1.x** — rejected: frozen fixes and an old schema; the gap grows with every release.
- **Adopt protocol v2 with the SDK** — rejected: draft, behind an unstable feature, and no target
  agent needs it.
- **Enable selected unstable features** (session close, token usage) — rejected for now: their wire
  shape may still change; each one can be revisited when it is stabilized.

## Consequences

- Each SDK major is a migration in `crates/tori` only; the update-mapping tests with real JSON
  payloads in `native_acp.rs` are the guard that the v1 behaviour did not change.
- New `session/update` variants from newer schemas fall into Tori's ignore arm until a change
  handles them on purpose.
- The SDK still offers no way to set the adapter's working directory, so the child inherits
  Yokai's (unchanged from ADR-0066).
