# 0023 — Four pastel hours (yoru / yoi / asa / hiru)

Status: accepted — supersedes [0011](0011-tui-ember-iris-hours.md). Brand hours align with
[`DESIGN.md`](../../../../DESIGN.md) (The Sentinel: four Catppuccin-inspired pastel hours).

## Decision

The cockpit themes are **yoru**, **yoi**, **asa**, and **hiru** — Japanese day-cycle names on a
Catppuccin Mocha → Macchiato → Frappé → Latte ladder, with cooler Tokyo-Night neutrals on the dark
hours and one sakura-mauve accent. Not generic dark/light, and not Ember/Iris. Each paints its own
`bg` so the cockpit never inherits the terminal ground (0008 upheld). `[t]` / the mouse Theme chip
cycles the registry with a smooth cross-fade.

**Initial hour** resolves as: `--theme` / `YOKAI_THEME` → OSC query via `terminal-colorsaurus`
(before `ratatui::init` and the input thread) → dark ambient maps to **yoru**, light to **hiru** →
**yoru** fallback. Detection is best-effort only; failures, timeouts, and non-TTYs land on yoru. The
intro sentinel follows the active hour (void + sakura accent eyes); armor and blood lacquer stay
shared across hours.

Theme choice remains a per-session view preference — never written to `config.yml` (persistence still
deferred from 0008). The site uses the same four `data-theme` ids for brand parity.

## Why

- Brand parity with the site: one Sentinel myth, four comfortable pastel hours, sakura-mauve accent.
- Eye comfort: soft pastels instead of harsh lacquer void / scarce heat.
- OSC detect before init avoids the stdin race that made auto-detect unreliable when mixed with the
  background key-reader thread (0008 / 0011).
- Explicit override keeps the choice honest when the terminal lies or the user wants a middle hour
  (`yoi` / `asa`) that detect cannot pick.

## Considered options

- **Keep Ember / Iris** — rejected: rebrand chose four Catppuccin-rooted hours with Japanese names.
- **Name hours Mocha / Latte** — rejected: flattens brand into upstream Catppuccin; Japanese day-cycle
  names carry the product voice.
- **Detect only, no flag** — rejected: OSC is imperfect across tmux/SSH; override is cheap.
- **Persist to config.yml** — still deferred: not project config (0007).
