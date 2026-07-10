# Oni

The one-turn implementation harness. Oni gives a coding agent an opaque task,
streams that Turn's progress, and returns its summary. The core `run` API is
method-agnostic. For junji, the crate also ships Plan/Implement **turn prompts**
that yokai's oni flow uses; the standalone CLI still takes one opaque `--spec`.

## Language

**Oni**:
The whole one-turn harness: one caller-supplied task becomes exactly one agent
Turn through tori. Oni reports operational completion, never implementation
correctness, and makes no decision about whether the caller's work is done.
_Avoid_: driver, supervisor, method, loop, single-pass.

**Turn prompt**:
A markdown-shaped string Oni builds for a junji-oriented Turn (`prompts/plan.md`,
`prompts/implement.md`). Library helpers for the driver; not used by the default CLI.
_Avoid_: skill, subagent, system prompt.

## Flagged ambiguities

- **"Oni" vs "Turn"** — Oni is the harness; a Turn is the existing connector
  unit it executes exactly once. There is no separate "pass" unit.
- **"Completed" vs "correct"** — a successful Oni run means the connector Turn
  completed. Only a caller with its own verification contract can decide whether
  the resulting implementation is correct or done.
- **"Method-agnostic" vs turn prompts** — `oni::run` stays opaque; the shipped
  Plan/Implement prompts are junji-shaped for yokai. Other callers may ignore them.
