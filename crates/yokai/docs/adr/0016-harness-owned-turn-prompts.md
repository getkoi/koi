# 0016 — Turn prompts live in harness crates

Status: accepted

## Decision

Each implementation harness owns its turn-prompt markdown under `crates/<harness>/prompts/`:

- **oni** — `plan.md`, `implement.md`
- **tengu** — `plan.md`, `seal.md`, `build-spec.md`, `coder.md`, `judge.md`
- **amabie** — `repair.md`, `triage.md`

Yokai embeds **no** turn-prompt strings. It calls harness builders (`oni::prompts::*`,
`tengu::{plan,seal,build_spec}`, `amabie::{repair_prompt,triage_prompt}`) when composing a Turn.
Oni Plan and tengu Plan are **separate files** and may diverge. There is no shared prompt crate and
no `yokai-sdk`; **tori** remains the only shared agent port.

## Context

ADR-0014 said yokai owns junji-specific prompting. That made prompts hard to find and coupled the
driver to every harness's wording. Findability and ownership per harness matter more than a single
owner of every string.

## Why

- **Discoverability** — `crates/*/prompts/` is the obvious home.
- **Independence** — harnesses can evolve their wording without editing yokai.
- **ADR-0014 preserved for integration** — still no shared harness trait; compile-time Flow
  dispatch; in-process calls over tori.

## Consequences

- ADR-0014's "Yokai owns junji-specific prompting" applies to *when* to call and *how* to wire
  guides/specs, not to the storage of prompt text.
- Standalone CLIs stay as they are (oni/tengu opaque `--spec`; amabie `--mode`); junji-shaped
  prompts are library helpers for the driver.
