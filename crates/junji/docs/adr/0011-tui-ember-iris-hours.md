# 0011 — TUI Ember / Iris hours with best-effort terminal detect

Status: accepted — revises the auto-detect rejection in
[0008](0008-attributed-tui-stream-and-effects.md); brand hours align with
[`DESIGN.md`](../../../../DESIGN.md) (The Sentinel: Ember night / Iris day).

## Decision

The cockpit themes are **Ember** (night, orange heat on void) and **Iris** (day, violet
heat on cool stone) — not generic dark/light. Each still paints its own `bg` so the
cockpit never inherits the terminal ground (0008 upheld). `[t]` still cycles the registry
with a smooth cross-fade.

**Initial hour** resolves as: `--theme` / `JUNJI_THEME` → OSC query via
`terminal-colorsaurus` (before `ratatui::init` and the input thread) → Ember fallback.
Detection is best-effort only; failures, timeouts, and non-TTYs land on Ember. The intro
sentinel follows the active hour (void + eye heat); armor and blood lacquer stay shared.

Theme choice remains a per-session view preference — never written to `config.yml`
(persistence still deferred from 0008).

## Why

- Brand parity with the site: one Sentinel myth, two hours, heat as the scarce accent.
- OSC detect before init avoids the stdin race that made auto-detect unreliable when
  mixed with the background key-reader thread — the concrete failure mode behind 0008's
  rejection, not detection itself.
- Explicit override keeps the choice honest when the terminal lies or the user wants the
  other hour on a mismatched system preference.

## Considered options

- **Keep generic dark/light** — rejected: drifts from DESIGN.md and the site dual theme.
- **Detect only, no flag** — rejected: OSC is imperfect across tmux/SSH; override is cheap.
- **Flag/env only, no detect** — rejected: site-like default (follow the ambient hour) is
  worth the best-effort query when it works.
- **Persist to config.yml** — still deferred: not project config (0007).
