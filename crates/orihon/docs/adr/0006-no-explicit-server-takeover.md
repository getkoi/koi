# 0006 — No explicit server takeover

- **Status**: Accepted
- **Date**: 2026-09-05

## Context

Repeated `open` calls need one feedback writer per artifact. A force-takeover option
would have to distinguish a slow healthy process from a dead or unrelated one and could
create two writers during races. The accepted coordination contract already defines
healthy reuse and stale descriptor removal.

## Decision

Orihon v1 has no explicit takeover flag. `open` reuses a descriptor only when the health
response matches its PID and random instance ID. A missing, malformed, unreachable, or
mismatched descriptor is stale and is removed before a new server start.

## Consequences

The ordinary path has no destructive process-replacement control and preserves a single
known writer. A wedged process with a healthy matching endpoint must be stopped rather
than taken over. The accepted residual concurrent-start race remains and requires test
coverage.
