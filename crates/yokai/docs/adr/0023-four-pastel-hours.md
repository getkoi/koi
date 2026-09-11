# 0023 — Four pastel hours (yoru / yoi / asa / hiru)

Status: superseded by [0052](0052-two-pastel-hours.md) (hour set is yoru / hiru;
yoi and asa alias to yoru). Historical: brand hours aligned with DESIGN.md's
owned mix. Amended by [0042](0042-terminal-theme.md): **terminal** inherits the
emulator and is the cockpit **default**. Hours still never inherit. `[t]` snaps
(0008). OSC light/dark detect is gone.

## Decision

The cockpit themes are **yoru**, **yoi**, **asa**, and **hiru** — Japanese day-cycle names on koi's
sakura / lacquer / iron mix (neutrals and accents remapped per hour; `hiru` is AA-first). Not
generic dark/light. Each paints its own `bg` so an hour cockpit never inherits the terminal ground
(0008 upheld). `[t]` / the mouse Theme chip cycles the registry.

**Initial theme** resolves as: `--theme` / `YOKAI_THEME`, else **terminal**. Hours are opt-in via
that flag or the `[t]` cycle (`terminal → yoru → yoi → asa → hiru`). The intro Kitsune follows the
active theme (void is `Reset` on terminal; hours paint their own bg); armor and blood lacquer stay
shared across hours.

Theme choice remains a per-session view preference — never written to `config.yml` (persistence still
deferred from 0008). The site uses the same four `data-theme` ids for brand parity.

## Why

- Brand parity with the site: one Sentinel myth, four comfortable pastel hours, owned sakura accent.
- Eye comfort: soft iron voids instead of harsh lacquer void / scarce heat.
- Defaulting to **terminal** lets the cockpit follow the emulator; hours remain a deliberate pick
  (`--theme` / `[t]`).
- Explicit override keeps the middle hours (`yoi` / `asa`) honest — detect could never pick them.

## Considered options

- **Two hours only (dark / light)** — rejected: flattens the day-cycle brand and drops the middle
  hours users pick deliberately.
- **Name hours after upstream theme families** — rejected: flattens brand into someone else's
  ladder; Japanese day-cycle names carry the product voice.
- **OSC detect as the default** (dark → yoru, light → hiru) — rejected: fights the terminal default
  and is imperfect across tmux/SSH.
- **Persist to config.yml** — still deferred: not project config (0007).
