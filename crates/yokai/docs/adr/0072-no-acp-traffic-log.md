# 0072 — No ACP traffic log

Status: accepted. Keeps "Tori retains nothing" from
[ADR-0066](0066-autonomous-permission-and-non-retention.md) without exception. Replaces an
unreleased draft of this record that added an opt-in `--acp-log` flag.

## Context

When an agent adapter misbehaves (hangs in `initialize`, answers something Tori cannot map, stops
for no visible reason), the progress stream and the stderr tail are sometimes not enough, and a
developer wants the raw JSON-RPC traffic. A flag that recorded it to a file was built and then
removed before any release.

## Decision

Yokai and Tori have no traffic log: no flag, no setting, no environment variable. Tori writes only
the live-session handle (ids only). The SDK's `AcpAgent::with_debug` callback keeps only the
adapter's stderr tail, surfaced when a turn fails.

To see the traffic, capture it from outside: put a small wrapper script between yokai and the
adapter (found on `PATH` before the real one, it runs the adapter and copies its stdin and stdout
to a file).

## Why

- The log was the only place Tori persisted session content: prompts, file contents, diffs and
  possibly credentials. Masking could only be best-effort, so the file was a liability by nature.
- It would be used rarely, and mostly by koi maintainers debugging an adapter, not by the
  developers running phases.
- A wrapper script gives the same wire view with no code, no sensor exceptions and nothing for
  yokai to guard.

## Considered options

- **An opt-in `--acp-log <file>` flag** (launch-only, redacted, capped, a new `0600` file outside
  the repository, refused in sandbox mode) — built, then rejected for the reasons above.
- **A `tracing` subscriber on the SDK's trace output** — rejected: unredacted, and the architecture
  sensor forbids subscribers.

## Consequences

- The architecture sensor again allows file writes only in `live_session.rs`.
- Debugging an adapter's wire traffic is a maintainer task done outside koi. Do not re-add a
  traffic log without a new ADR.
