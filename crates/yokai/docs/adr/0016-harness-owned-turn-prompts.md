# 0016 — Turn prompts live in harness crates

Status: superseded by [0039](0039-yokai-owns-build-and-recovery.md)

## Decision

Each implementation harness owns its turn-prompt markdown under `crates/<harness>/prompts/`:

- **tengu** — `plan.md`, `seal.md`, `build-spec.md`, `coder.md`, `judge.md`
- **amabie** — `repair.md`, `triage.md`

Yokai embeds **no** turn-prompt strings. It calls harness builders (`tengu::{plan,seal,build_spec}`,
`amabie::{repair_prompt,triage_prompt}`) when composing a Turn. There is no shared prompt crate and
no `yokai-sdk`; **tori** remains the only shared agent port.

## Context

Turn prompts lived in yokai, which made them hard to find and coupled the driver to every harness's
wording. Findability and ownership per harness matter more than a single owner of every string.

## Why

- **Discoverability** — `crates/*/prompts/` is the obvious home.
- **Independence** — harnesses can evolve their wording without editing yokai.
- **Compile-time dispatch** — no shared harness trait; in-process calls over tori.

## Consequences

- Yokai owns *when* to call and *how* to wire guides/specs, not the storage of prompt text.
- Standalone CLIs stay as they are (tengu opaque `--spec`; amabie `--mode`); junji-shaped prompts are
  library helpers for the driver.
