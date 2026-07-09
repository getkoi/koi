# 0003 — Remove acpx; the native ACP connector is the only connector

Status: accepted — supersedes the acpx connector of [0001](0001-acpx-connector.md); completes the
reversal begun in [0002](0002-native-acp-connector.md)

## Decision

Delete the acpx connector. `NativeAcpConnector` — the driver speaking ACP directly via the
`agent-client-protocol` crate — becomes the sole `AgentConnector`. The `--connector` flag,
`PermissionMode::Policy` / `--policy-file`, and the acpx-only `codex`/`gemini` recipes go with it. The
`AgentConnector` **trait stays**: it keeps the supervisor agent-agnostic and leaves the port open for a
future connector (a re-added acpx, a headless single-binary client) without touching the supervisor.

## Context

ADR-0001 chose acpx as the only connector; ADR-0002 added the native connector, made it the default, and
demoted acpx to a fallback "still required for `--policy-file`, codex, and gemini." In practice the
workflow is claude + cursor — both fully covered by native. The trigger was surfacing **model selection**
(read/set the ACP `Model` session-config option, see [CONTEXT.md](../../CONTEXT.md)): acpx can pass
`--model` but can't cleanly report the running model back, so keeping it meant a permanent
choose-vs-observe asymmetry across two connectors for capabilities the current workflow never uses.

## Why

- **One code path.** No `--connector` branch, no second event mapping to keep in sync, ~290 lines
  (`acpx.rs`) plus its tests deleted. Model selection — and any future ACP feature — is implemented once.
- **Drops a dependency we don't control.** No `npm i -g acpx`; no treating acpx's young NDJSON schema as a
  versioned contract (ADR-0001 and ADR-0002 both flagged these as irritants). Node is now confined to the
  Claude adapter, exactly as ADR-0002 wanted.
- **The capabilities we lose are reachable later, natively.** codex/gemini are adapter recipes in
  `agent_command`; `--policy-file` is Rust-native policy in the `request_permission` callback that
  ADR-0002 already shaped `decide()` for. Neither requires acpx to return.

## Considered options

- **Keep acpx as a fallback (ADR-0002 status quo)** — rejected: it earns its keep only for
  codex/gemini/`--policy-file`, none of which the current workflow uses, and it forces a two-connector
  asymmetry on every new ACP feature.
- **Remove the `AgentConnector` trait too (single concrete type)** — rejected: the trait is nearly free,
  keeps the supervisor untouched and agnostic, and is the documented port from ADR-0001/0002. The
  plausible future is re-adding a connector, so the seam stays.
- **Remove acpx; native is the sole connector behind the retained trait** — chosen.

## Consequences

- **Agents are claude + cursor only.** Driving codex/gemini now means adding their adapter recipes to
  `agent_command` first — a code change, no longer a `--connector acpx` escape hatch.
- **`PermissionMode` loses `Policy`.** The three coarse modes (approve-all / approve-reads / deny-all),
  which the native connector evaluates itself, are the whole permission surface. Fine-grained policy is a
  future `request_permission` feature, not a flag.
- **`doctor` stops preflighting acpx** and checks the native path instead (node for the Claude adapter,
  `cursor-agent` for Cursor) — the repoint ADR-0002 listed as pending.
- **Docs** (README, USAGE) drop their acpx install / login / `--connector` sections.
- Verification is unchanged and still never trusts the connector: "done" = phase ✅ + new commit + gate green.
