# 0052 — Two pastel hours (yoru / hiru)

Status: accepted — supersedes [0023](0023-four-pastel-hours.md) for the hour
set. [0042](0042-terminal-theme.md) still stands: **terminal** is the cockpit
default and is not an hour.

## Decision

The brand hour set is **yoru** (夜, night) and **hiru** (昼, day). **yoi** and
**asa** are not first-class hours. CLI `--theme yoi|asa` and stored `yoi`/`asa`
ids alias to **yoru**.

**yoru** remixes the three retired dark hours: void/obsidian and accent from
the old yoru (`#131a2a` / `#0c1323` / `#d2aaf7`); bone and blood from yoi
(`#d5caf1` / `#ed5765`); accent-core from asa (`#f8bce3`); charcoal / steel /
ash / fog nudged toward yoi (`#2c3343` / `#464d5e` / `#5f6677` / `#aea5c4`).
**hiru** is unchanged (AA courtyard).

The `[t]` cycle is `terminal → yoru → hiru`. Hours still paint their own
background; `terminal` still inherits the emulator. Theme choice remains a
per-session view preference — never written to `config.yml`.

On the site, product hours live on `html[data-hour]`. Astryx owns
`html[data-theme]` as `light` | `dark` (hiru / yoru). Copy still never says
dark/light as hour names.

## Why

Four hours fought Astryx's light/dark `mode` and split the identity across
three dark ramps nobody could tell apart in motion. Two hours keep the day
cycle and the pixel mix without a parallel kit. Aliases keep old flags and
localStorage from 404ing.

## Considered options

- **Keep four hours as Astryx `appearance` ids** — rejected: Astryx Theme
  writes `data-theme` to `light`/`dark`, so hour ids cannot live there.
- **Site two hours, TUI four** — rejected: one identity across site and
  cockpit.
- **Drop terminal** — rejected: 0042 still holds; hours stay opt-in.
