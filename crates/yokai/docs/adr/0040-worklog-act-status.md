# 0040 — Worklog act status tags

Status: accepted — extends [0036](0036-unmark-worklog-on-gate-red.md). Amended by
[0047](0047-per-phase-build-strategy.md) and [0049](0049-model-tiers.md). Method pairing: junji backlog grammar.

## Decision

`BACKLOG.md` phase headings carry **bracket tags**. Optional `[gated]`, then
exactly one **strategy** tag (`[plain]` or `[swarm]`), then exactly one **tier**
tag (`[low]` `[medium]` `[high]` `[ultra]`, ADR-0049), then exactly one status
tag, then `P{n}`, then ASCII ` - ` and the title:

```
### [plain] [medium] [todo] P0 - Title
### [swarm] [high] [planning] P0 - Title
### [plain] [medium] [building] P0 - Title
### [plain] [medium] [sealing] P0 - Title
### [plain] [medium] [done] P0 - Title (2026-08-22)
### [gated] [plain] [ultra] [sealing] P9 - Title
```

A heading with no strategy tag still parses (legacy); the driver treats it as
`[plain]`. Canonical status tags: `[todo]` `[planning]` `[building]` `[sealing]` `[done]`.
`[planning]` is the spelling. **todo** replaces the old glossary **pending**. **gated** is a
prefix tag. **plain** / **swarm** are strategy tags (ADR-0047).

### Who writes

Yokai writes the in-flight tag **before** each act it is about to run. Human `/junji next`
writes the same tags at the matching METHOD steps. Seal (the agent) still writes
`[done]` plus compact prose. The supervisor still un-marks `[done]` → `[todo]` on post-Seal
gate-red (ADR-0036), preserving `[gated]`, the strategy tag, and the tier tag when present. There is no halt tag; Build
non-convergence stays `[building]` with `FEEDBACK.md`.

Marks are uncommitted (same as a Plan file).

### Resume

`first_runnable` = the first `[planning]|[building]|[sealing]`, else the first `[todo]`.
At most one in-flight heading; two fail closed.

- Skip Plan when the phase file exists **and** when status is `[building]` / `[sealing]`.
- Skip Build when status is `[sealing]` (phase file required, else fail closed).
- When Plan is skipped (file already on disk, including iterate), write `[building]` and
  enter Build — never leave that phase as `[planning]`.

The phase-plan `Status:` line is not a source of truth. Point it at the BACKLOG heading;
do not mirror tags there.

TUI / preflight show the same tags as the heading. The rail stays live chrome;
stations are not backlog tags.

## Why

Single-character status markers mixed status and gating; tags are the shared resume
contract for the driver and `/junji next`.

## Consequences

- `PhaseStatus` is `Todo | Planning | Building | Sealing | Done`; `gated` is a separate bool;
  `BuildStrategy` is `Plain | Swarm` (ADR-0047).
- Relaunch after a killed Build resumes Build; after a killed Seal resumes Seal only.
