# The Sentinel — asset pipeline

The samurai guardian is drawn **once** and rendered everywhere: the TUI intro card,
the site hero, the social card, and the design mood-anchor all come from the same two
sources. These scripts keep them in lockstep. No dependencies — just `node`.

## Sources of truth

| What | Where | Owns |
| --- | --- | --- |
| **Shape** | [`crates/yokai/src/sentinel.pixels`](../../crates/yokai/src/sentinel.pixels) | one role-char per pixel |
| **Colours** | palette consts in [`crates/yokai/src/mascot.rs`](../../crates/yokai/src/mascot.rs) | `Color::Rgb(..)` per role (TUI + OG night Ember) |
| **Artwork** | [`source.svg`](source.svg) | the original many-shade pixel art (import input) |

Roles: `.` outline · `:` dark armour · `=` mid armour · `#` bright steel ·
`r` dark lacquer · `R` blood · `e` heat / eyes · space = transparent.

## Consumers

- **TUI** — `mascot.rs` `include_str!`s `sentinel.pixels` and uses the palette consts
  directly (always night Ember).
- **Site & refs** — `generate.mjs` renders the same grid + palette to:
  - `site/public/ember-sentinel.svg` — hero SVG; eye pixels use `var(--heat)` /
    `var(--heat-core)` so the inlined hero follows Ember night / Iris day
  - `site/public/ember-sentinel.png` — the `og:image` social card (always night Ember)
  - `.impeccable/refs/ember-sentinel.png` — the design mood-anchor (always night Ember)

The landing hero **inlines** the SVG (Astro `?raw` import) so CSS custom properties
resolve; an external `<img>` cannot inherit page theme tokens.

## Commands

```bash
# Regenerate the site + ref assets from the grid and palette.
node scripts/sentinel/generate.mjs

# Fail if any asset is out of date (for CI / a pre-commit check).
node scripts/sentinel/generate.mjs --check

# Re-derive the grid from detailed artwork (quantize), then regenerate.
node scripts/sentinel/import-svg.mjs            # source.svg → sentinel.pixels
node scripts/sentinel/generate.mjs
```

## How to change the sentinel

- **Recolour (TUI / OG)** → edit the palette consts in `mascot.rs`, then `generate.mjs`.
- **Reshape (small tweaks)** → edit `sentinel.pixels` directly, then `generate.mjs`.
- **Redraw (from scratch)** → edit `source.svg` in a pixel editor, then `import-svg.mjs`,
  then `generate.mjs`.

The og:image torchlight bloom and the mood-anchor grid are compositional choices set in
`generate.mjs` (`GLOW`, `buildOg`, `buildRef`) — tweak sizes/positions there. Site hour
(Iris) only recolors heat via CSS; it does not change the OG card.
