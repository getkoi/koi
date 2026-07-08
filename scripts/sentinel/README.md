# Ember Sentinel — asset pipeline

The samurai guardian is drawn **once** and rendered everywhere: the TUI intro card,
the site hero, the social card, and the design mood-anchor all come from the same two
sources. These scripts keep them in lockstep. No dependencies — just `node`.

## Sources of truth

| What | Where | Owns |
| --- | --- | --- |
| **Shape** | [`crates/junji/src/sentinel.pixels`](../../crates/junji/src/sentinel.pixels) | one role-char per pixel |
| **Colours** | palette consts in [`crates/junji/src/mascot.rs`](../../crates/junji/src/mascot.rs) | `Color::Rgb(..)` per role |
| **Artwork** | [`source.svg`](source.svg) | the original many-shade pixel art (import input) |

Roles: `.` outline · `:` dark armour · `=` mid armour · `#` bright steel ·
`r` dark lacquer · `R` blood · `e` ember (eyes) · space = transparent.

## Consumers

- **TUI** — `mascot.rs` `include_str!`s `sentinel.pixels` and uses the palette consts
  directly, so `cargo build` always reflects the current grid + colours.
- **Site & refs** — `generate.mjs` renders the same grid + palette to:
  - `site/public/ember-sentinel.svg` — the hero (scalable pixel art)
  - `site/public/ember-sentinel.png` — the `og:image` social card (1200×630)
  - `.impeccable/refs/ember-sentinel.png` — the design mood-anchor (1024×1024)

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

- **Recolour** → edit the palette consts in `mascot.rs`, then `generate.mjs`. The
  generator parses those constants by name, so the TUI and the assets stay identical.
- **Reshape (small tweaks)** → edit `sentinel.pixels` directly (it's just a character
  grid), then `generate.mjs`.
- **Redraw (from scratch)** → edit `source.svg` in a pixel editor (one `<rect>` per
  pixel), then `import-svg.mjs` to re-quantize, then `generate.mjs`.

The og:image torchlight bloom and the mood-anchor grid are compositional choices set in
`generate.mjs` (`GLOW`, `buildOg`, `buildRef`) — tweak sizes/positions there.
