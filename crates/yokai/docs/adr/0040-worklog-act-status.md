# 0040 — Worklog act status tags

Status: accepted — extends [0036](0036-unmark-worklog-on-gate-red.md). Method pairing:
junji worklog grammar (tags, not glyphs).

## Decision

`WORKLOG.md` phase headings carry **bracket tags**, not status glyphs. Optional `[gated]`, then
exactly one status tag, then `P{n}`, then ASCII ` - ` and the title:

```
### [todo] P0 - Title
### [planning] P0 - Title
### [building] P0 - Title
### [sealing] P0 - Title
### [done] P0 - Title (2026-08-22)
### [gated] [sealing] P9 - Title
```

Canonical status tags: `[todo]` `[planning]` `[building]` `[sealing]` `[done]`.
`[planning]` is the spelling. **todo** replaces the old glossary **pending**. **gated** is a
tag, not 🔒.

A heading that still uses ⬜ / 🟡 / ✅ / 🔒 is **not a phase**. Yokai does not parse a glyph
shim; in-flight emoji worklogs must be edited by hand.

### Who writes

Yokai writes the in-flight tag **before** each act it is about to run. Human `/junji next`
writes the same tags at the matching HOW-WE-WORK steps. Seal (the agent) still writes
`[done]` plus compact prose. The supervisor still un-marks `[done]` → `[todo]` on post-Seal
gate-red (ADR-0036), preserving `[gated]` when present. There is no halt tag; Build
non-convergence stays `[building]` with `FEEDBACK.md`.

Marks are uncommitted (same as a Plan file).

### Resume

`first_runnable` = the first `[planning]|[building]|[sealing]`, else the first `[todo]`.
At most one in-flight heading; two fail closed.

- Skip Plan when the phase file exists **and** when status is `[building]` / `[sealing]`.
- Skip Build when status is `[sealing]` (phase file required, else fail closed).
- When Plan is skipped (file already on disk, including iterate), write `[building]` and
  enter Build — never leave that phase as `[planning]`.

The phase-plan `Status:` line is not a source of truth. Point it at the WORKLOG heading;
do not mirror tags there.

TUI / preflight show the same tags as the heading (no emoji). The rail stays live chrome;
stations are not worklog tags.

## Why

Glyphs (⬜ 🟡 ✅ 🔒) mixed status, gating, and decoration in one character, and yokai's
`first_pending` skipped 🟡 — so a live phase was invisible to resume. Act-level tags let
the driver and `/junji next` share one resume contract without a second source of truth.

## Consequences

- `PhaseStatus` is `Todo | Planning | Building | Sealing | Done`; `gated` is a separate bool.
- Relaunch after a killed Build resumes Build; after a killed Seal resumes Seal only.
- Historical ADRs that say ✅ / ⬜ as the contract still mean `[done]` / `[todo]`.
