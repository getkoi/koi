# 0023 — Four pastel hours (yoru / yoi / asa / hiru)

Status: accepted — brand hours align with
[`DESIGN.md`](../../../../DESIGN.md) (koi's owned four-hour mix). This ADR supersedes the earlier
pastel-ladder framing that named upstream theme families; hours are koi-native only.
Amended by [0042](0042-terminal-theme.md): a fifth registry entry, **terminal**, inherits the
emulator. Hours still never inherit. `[t]` snaps (0008); the cross-fade wording below is stale.

## Decision

The cockpit themes are **yoru**, **yoi**, **asa**, and **hiru** — Japanese day-cycle names on koi's
sakura / lacquer / iron mix (neutrals and accents remapped per hour; `hiru` is AA-first). Not
generic dark/light. Each paints its own `bg` so the cockpit never inherits the terminal ground
(0008 upheld). `[t]` / the mouse Theme chip cycles the registry with a smooth cross-fade.

**Initial hour** resolves as: `--theme` / `YOKAI_THEME` → OSC query via `terminal-colorsaurus`
(before `ratatui::init` and the input thread) → dark ambient maps to **yoru**, light to **hiru** →
**yoru** fallback. Detection is best-effort only; failures, timeouts, and non-TTYs land on yoru. The
intro sentinel follows the active hour (void + sakura accent eyes); armor and blood lacquer stay
shared across hours.

Theme choice remains a per-session view preference — never written to `config.yml` (persistence still
deferred from 0008). The site uses the same four `data-theme` ids for brand parity.

## Why

- Brand parity with the site: one Sentinel myth, four comfortable pastel hours, owned sakura accent.
- Eye comfort: soft iron voids instead of harsh lacquer void / scarce heat.
- OSC detect before init avoids the stdin race that made auto-detect unreliable when mixed with the
  background key-reader thread (0008).
- Explicit override keeps the choice honest when the terminal lies or the user wants a middle hour
  (`yoi` / `asa`) that detect cannot pick.

## Considered options

- **Two hours only (dark / light)** — rejected: flattens the day-cycle brand and drops the middle
  hours users pick deliberately.
- **Name hours after upstream theme families** — rejected: flattens brand into someone else's
  ladder; Japanese day-cycle names carry the product voice.
- **Detect only, no flag** — rejected: OSC is imperfect across tmux/SSH; override is cheap.
- **Persist to config.yml** — still deferred: not project config (0007).
