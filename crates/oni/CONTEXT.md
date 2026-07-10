# Oni

The one-turn implementation harness. Oni gives a coding agent an opaque task,
streams that Turn's progress, and returns its summary. It is method-agnostic and
knows nothing of phases, contracts, sensors, commits, or worklogs.

## Language

**Oni**:
The whole one-turn harness: one caller-supplied task becomes exactly one agent
Turn through tori. Oni reports operational completion, never implementation
correctness, and makes no decision about whether the caller's work is done.
_Avoid_: driver, supervisor, method, loop, single-pass.

## Flagged ambiguities

- **"Oni" vs "Turn"** — Oni is the harness; a Turn is the existing connector
  unit it executes exactly once. There is no separate "pass" unit.
- **"Completed" vs "correct"** — a successful Oni run means the connector Turn
  completed. Only a caller with its own verification contract can decide whether
  the resulting implementation is correct or done.
