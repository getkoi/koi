# 0004 — Runtime descriptors in the user cache

- **Status**: Accepted
- **Date**: 2026-09-05

## Context

An Orihon server must be discoverable across CLI invocations and worktrees without
placing process state in an artifact bundle or repository. The descriptor key must
distinguish the same artifact ID used in different canonical projects. Tests also need
a deterministic way to isolate runtime state.

## Decision

Orihon stores runtime descriptors below the operating system's per-user cache directory
in an `orihon/runtime/` directory. `ORIHON_RUNTIME_DIR` overrides that directory for
tests and controlled environments. A descriptor filename combines a SHA-256 hash of the
canonical project path with the artifact ID.

## Consequences

Runtime state remains outside the worktree and is naturally scoped to the local user.
The same artifact ID in two projects cannot collide. Cache cleanup may remove a live
descriptor, so `open` must tolerate a missing descriptor and the server must recreate
it atomically.
