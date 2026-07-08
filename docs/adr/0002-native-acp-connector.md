# 0002 — Add a native ACP-client connector beside acpx; acpx becomes the fallback

Status: accepted (revises 0001) — its acpx-fallback half was later removed by [0003](0003-remove-acpx-single-native-connector.md); native is now the sole connector

## Decision

Add a second `AgentConnector` that speaks ACP directly via the Rust `agent-client-protocol` crate (v1.x),
launching each agent's **ACP adapter** itself — Cursor through its native `cursor-agent acp` server, Claude
through the Node `claude-agent-acp` adapter. It ships *beside* the acpx connector behind the same trait,
becomes the default once validated, and leaves acpx selectable as a fallback. This reverses ADR-0001's roles:
acpx was primary with a native client as a hypothetical fallback; now the native connector is primary and
acpx is the fallback.

## Context

ADR-0001 chose acpx and parked the native client as "more code for the same result, kept as a possible
future connector if acpx becomes a liability." Two facts moved that line:

- The primary workflow is now **frequent switching between Claude and Cursor**, so ACP's single normalized
  surface is a hard requirement — which rules out per-agent native CLIs (ADR-0001 option a).
- **Cursor shipped native ACP** (`cursor-agent acp`, 2026-03-04): no adapter, no Node. Claude still needs the
  Node `claude-agent-acp` adapter. So the agnostic surface no longer has to flow through acpx.

Standing irritants with acpx: a separate `npm i -g acpx` on top of the agent you already install; young and
fast-moving (v0.11) with an NDJSON schema we treat as a versioned contract; and it interposes a Node adapter
even for Cursor, which no longer needs one.

## Why

- **Linear.** The driver becomes the ACP client and holds typed protocol messages instead of re-parsing
  acpx's flattened NDJSON with stringly-typed `Value` lookups.
- **Fewer dependencies we don't control.** We depend on the official `agent-client-protocol` crate (v1.0.0,
  2026-06-24) plus the agents' own adapters, not a single-maintainer wrapper CLI.
- **Less Node.** Cursor runs Node-free; Node is confined to the Claude adapter. It is *not* eliminated —
  Claude Code is not a native ACP agent (Anthropic: NOT_PLANNED) — but it leaves half the workflow.
- **Opens per-tool-call permission control** in Rust via the `request_permission` callback, which acpx's
  coarse `--approve-all` / `--policy` flags cannot express. Deferred, but now reachable.

## Considered options

- **Keep acpx as primary** — rejected: its install ergonomics, Node-for-Cursor, and young single-maintainer
  schema are the very things prompting the change. Retained as fallback.
- **Direct Anthropic API connector (no Node, no ACP)** — rejected: Claude-only, discards the agnostic
  surface the Claude↔Cursor workflow needs, and forces the driver to absorb the agent's tool loop —
  contradicting its thin-orchestrator identity (CONTEXT.md). That is a different product, not a connector.
- **Per-agent native headless CLIs** (`claude -p`, `cursor-agent …`) — rejected again (ADR-0001 option a):
  N output formats to parse and keep in sync; frequent switching becomes a code-path fork instead of an
  `--agent` flag.
- **Native ACP-client connector beside acpx** — chosen.

## Consequences

- A new `NativeAcpConnector` implements the existing `AgentConnector` trait; the supervisor is untouched.
  acpx stays reachable via a `--connector acpx` escape hatch.
- The driver now owns, per agent, what acpx did: the adapter launch recipe (`cursor-agent acp`; spawning +
  version-pinning `claude-agent-acp`), the permission mapping (`request_permission`), auth, and each agent's
  `session/update` quirks. Scoped to **claude + cursor**; others added when actually run. Churn risk
  relocates from "track acpx's NDJSON" to "track adapter invocations + the ACP Client" — still isolated at
  the connector boundary.
- `PermissionMode::Policy(file)` is **not** supported by the native connector in v1 (no acpx to read the
  file); policy-file runs use the acpx fallback. The `request_permission` callback is shaped so Rust-native
  policy evaluation can be added later without touching the trait.
- Verification is unchanged and still never trusts the connector: "done" = phase ✅ + new commit + gate green.
- Mid-run abort can become a clean ACP `session/cancel` rather than killing the subprocess (`kill_on_drop`) —
  optional follow-up.

## Validation (before flipping the default)

acpx stays the default until the native connector is proven, covering the ~zero soak on a one-day-old
v1.0.0:

- Drive a real Claude phase (via `claude-agent-acp`) and a real Cursor phase (via `cursor-agent acp`); map
  `session/update` → `ProgressEvent` and `usage_update` → cost/tokens, with captured-line regression tests
  mirroring `acpx.rs`.
- Confirm headless auth reuse for both (cursor login, claude login) with fail-fast on missing auth.
- Determine whether `fs/*` client methods are needed (agents appear to do their own file IO via tool calls)
  and implement only if an adapter requires them.

### Results (2026-06-25, first smoke run via the ignored `live_*` tests)

- **Cursor (`cursor-agent acp`, native): validated end-to-end.** A real trivial turn produced
  `AgentText("READY")` + `stop: EndTurn` and a real `sessionId`. No `usage_update` was emitted for so
  small a turn, so cost/tokens came back `None` — handled, not an error. Confirms the agnostic surface
  works against a *native* (no-Node) agent.
- **Claude (`@agentclientprotocol/claude-agent-acp`, Node adapter): validated end-to-end.** A real turn
  produced `AgentText("READY")` + `stop: EndTurn`, a real `sessionId`, and a `usage_update` → cost
  ($0.142) and tokens (23692) — so the ledger gets cost/tokens for Claude. **Adapter caveat:** the SDK's
  `zed_claude_code()` default (`@zed-industries/claude-code-acp`) failed `session/new` here with `-32603
  "Query closed before response received"` despite valid `claude` OAuth creds (`claude -p` worked) — the
  new adapter-stderr diagnostic pinned the fault to that adapter, not our protocol. The connector now uses
  the `@agentclientprotocol` build, the one acpx validated on this machine (ADR-0001).

Both agents now drive a real turn through the connector and the representative `session/update` fixtures
match the live shapes. **On this basis the default was flipped to `native`**, with acpx retained as the
`--connector acpx` fallback (still required for `--policy-file`, codex, and gemini). A full *phase* run
(real edits + gate green) on the native default remains a recommended follow-up — it no longer gates the
default. `doctor` still preflights the acpx path only; repointing it at the native default is a follow-up.
