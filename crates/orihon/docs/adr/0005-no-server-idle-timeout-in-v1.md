# 0005 — No server idle timeout in v1

- **Status**: Accepted
- **Date**: 2026-09-05

## Context

Orihon serves a local review session that may remain open while a person reads or while
an agent revises the source. An idle timeout could terminate a valid long review, and
the v1 contract already provides explicit `stop` and stale-process recovery.

## Decision

Orihon v1 has no server idle timeout. A server runs until `orihon stop`, process
termination, or operating-system shutdown.

## Consequences

Long reading sessions do not fail because no request crossed an arbitrary time bound.
Users must stop servers explicitly when they no longer need them. Stale descriptors and
dead processes remain normal lifecycle cases that `open` and `stop` must recover.
