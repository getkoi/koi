# The Kitsune — asset pipeline

yokai's mark: a three-quarter kitsune mask, drawn **once** and rendered in the TUI
intro, the cockpit header glyph, and the `/yokai` site page. Twin of
[`scripts/sentinel/`](../sentinel/) — same craft, separate figure. No dependencies —
just `node`.

## Sources of truth

| What | Where | Owns |
| --- | --- | --- |
| **Shape** | [`crates/yokai/src/kitsune.pixels`](../../crates/yokai/src/kitsune.pixels) | one role-char per pixel |
| **Header glyph** | [`crates/yokai/src/kitsune-mark.pixels`](../../crates/yokai/src/kitsune-mark.pixels) | compact mark beside the wordmark |
| **Colours** | palette consts in [`crates/yokai/src/kitsune.rs`](../../crates/yokai/src/kitsune.rs) | `Color::Rgb(..)` per role |
| **Artwork** | [`source.svg`](source.svg) | pixel-art import input |

Roles: `.` outline · `:` face shade · `=` face mid · `#` face bright ·
`r` dark lacquer · `R` blood · space = transparent. No accent-eye role.

## Consumers

- **TUI splash** — `kitsune.rs` `KitsuneMascot` `include_str!`s `kitsune.pixels`.
- **TUI header** — `KitsuneMark` from `kitsune-mark.pixels` (one half-block row).
- **Site** — `generate.mjs` writes `site/public/yoru-kitsune.svg` (+ PNG for og:image).
  The `/yokai` hero inlines the SVG.

The Sentinel pipeline is unchanged — `/junji` keeps the samurai hero.

## Commands

```bash
node scripts/kitsune/generate.mjs            # write site assets
node scripts/kitsune/generate.mjs --check    # fail if stale

node scripts/kitsune/import-svg.mjs          # source.svg → kitsune.pixels
node scripts/kitsune/generate.mjs
```

## How to change The Kitsune

- **Recolour** → edit palette consts in `kitsune.rs`, then `generate.mjs`.
- **Reshape (small)** → edit `kitsune.pixels` / `kitsune-mark.pixels`, then `generate.mjs`.
- **Redraw** → edit `source.svg`, then `import-svg.mjs`, then `generate.mjs`.
