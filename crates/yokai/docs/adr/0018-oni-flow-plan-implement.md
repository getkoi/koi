# 0018 — Oni flow is Plan → Implement

Status: accepted

## Decision

Yokai's **`flow: oni`** runs two acts, each one `oni::run` Turn:

1. **Plan** — `oni::prompts::plan` (HOW-WE-WORK steps 1–3; write the phase plan; stop).
2. **Implement** — `oni::prompts::implement` (HOW-WE-WORK steps 4–7 through compact + commit).

There is no Seal act on the oni flow. The **oni harness** remains exactly one Turn per `oni::run`
call; the CLI still takes one opaque `--spec`. Session labels are `Oni · Plan` and
`Oni · Implement`.

## Context

A single "do the next task" turn mixed planning and implementation. Splitting Plan from Implement
matches tengu's Plan act while keeping oni the fast path (two Turns, no self-correction loop).

## Why

- **Shared planning shape** with tengu (separate prompt copies; may diverge).
- **Clearer sessions** — two recorded turns instead of one opaque phase turn.
- **Harness contract unchanged** — `oni::run` is still one Turn; the flow adapts it twice.

## Consequences

- Supersedes the reading of ADR-0014 that an oni *phase* is a single Turn.
- `Act::Implement` is oni-flow-only; tengu keeps Plan / Build / Seal.
