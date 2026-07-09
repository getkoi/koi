# 0001 — Drive coding agents through acpx, behind our own connector trait

Status: superseded — native ACP connector became primary in [0002](0002-native-acp-connector.md); acpx was removed entirely in [0003](0003-remove-acpx-single-native-connector.md) (native is now the sole connector)

## Decision

The driver runs each phase by shelling out to **acpx** (roughly
`acpx <agent> exec --format json --json-strict --approve-all`), a community headless ACP client, and
parsing its NDJSON event stream. acpx is wrapped behind our own one-method `AgentConnector` trait, so the
rest of the driver never references acpx or ACP directly.

## Context

The driver must run a phase against a coding agent (Claude Code first; Codex, Cursor, Gemini later) and
stream progress to the TUI. Three ways to talk to those agents: (a) each agent's native headless CLI
(`claude -p`, `codex exec`, …); (b) implement an ACP client in Rust with the `agent-client-protocol`
crate; or (c) use acpx, which already speaks ACP to all of them.

## Why

acpx collapses the whole connector layer into one subprocess call: multi-agent support, one-shot stateless
runs (`exec`), machine-readable output (`--format json` → NDJSON), **auto-managed per-agent adapters** (it
`npx`-downloads `claude-agent-acp`, `codex-acp`, etc.), and unattended auto-approve (`--approve-all` /
`--policy`). Claude Code is not a native ACP agent (Anthropic marked native support NOT_PLANNED); acpx
hides that adapter for us. A native Rust ACP client is strictly more code for the same result; per-agent
CLIs mean N bespoke integrations.

## Considered options

- **Per-agent native headless CLIs** — rejected: N integrations, N output shapes, no common surface.
- **Native ACP client (Rust `agent-client-protocol` crate)** — rejected for v1: more code (implement the
  Client trait, session lifecycle, permission callbacks) for the same outcome. Kept as a *possible future
  connector* if acpx becomes a liability.
- **acpx** — chosen.

## Consequences

- Though written in Rust, the driver depends on a **Node/npm runtime** and (on first use) network access to
  fetch adapters. Acceptable because the deployment target is a developer machine running a TUI, not a
  minimal headless server. Mitigate by pinning `acpx` + adapter versions and pre-warming the cache.
- acpx is young and fast-moving (v0.11, 2026); its NDJSON schema is treated as a **versioned contract**,
  mapped to our own `ProgressEvent` at the connector boundary so churn stays isolated there.
- **Verification never depends on acpx.** "Done" is decided by git + the gate (phase ✅ + a new commit +
  gate exits 0), never by anything acpx reports.
- **Auth becomes the agent's, not the driver's.** acpx reuses the agent's own stored credentials
  (`claude auth login` / `ANTHROPIC_API_KEY`, or the equivalent for codex/cursor/gemini); the driver invokes
  acpx with `--auth-policy fail` so unattended runs fail fast instead of hanging on a login prompt.
  `junji doctor --probe` verifies this end-to-end. See [USAGE.md](../../../../docs/USAGE.md).
- Because acpx sits behind `AgentConnector`, a native `HeadlessClaudeConnector` (single binary, no Node)
  can be added later without touching the supervisor — relevant only if headless-server autonomy is ever
  required (see deployment decision: dev-machine TUI for now).

## Validation (acpx 0.11.2, 2026-06-25)

Confirmed against a real one-shot run:

- **Invocation:** program-level flags precede the agent subcommand —
  `acpx --format json --json-strict --approve-all --auth-policy fail --cwd <dir> --max-turns <n> claude exec "<prompt>"`.
  The prompt is a positional on `exec` (one-shot, no saved session).
- **Output:** `--format json` emits the **raw ACP JSON-RPC 2.0 stream** as NDJSON — *not* a flat event
  schema. Progress = `session/update` notifications keyed by `params.update.sessionUpdate`
  (`agent_message_chunk`, `agent_thought_chunk`, `tool_call`, `usage_update`, …); `sessionId` from the
  `session/new` result; **cost** from `usage_update.cost.amount`. `connector::acpx::handle()` maps exactly
  these, with a regression test built from captured lines.
- **Adapter/auth:** `@agentclientprotocol/claude-agent-acp` 0.37 auto-installs via `npx` on first use and
  picked up existing Claude auth (no extra API key needed).
