# The Tengu — asset pipeline

tengu's mark: a three-quarter lacquer-red mask with a long nose, black/steel
scroll brows and moustache, eye slit, and pointed beard — same visual family as
The Kitsune. Site-only pipeline. Twin of [`scripts/kitsune/`](../kitsune/).
No dependencies — just `node`.

## Sources of truth

| What | Where | Owns |
| --- | --- | --- |
| **Shape** | [`tengu.pixels`](tengu.pixels) | one role-char per pixel |
| **Colours** | [`palette.mjs`](palette.mjs) | RGB per role (+ CSS accent) |
| **Artwork** | [`source.svg`](source.svg) | flat import input (regenerated) |

### Role palette (yoru)

| Char | Role | RGB |
| --- | --- | --- |
| `.` | OUTLINE | 65, 72, 104 |
| `:` | LACQUER_DARK | 96, 24, 36 |
| `=` | LACQUER_MID | 160, 40, 52 |
| `#` | LACQUER_BRIGHT | 204, 57, 71 |
| `r` | LACQUER_DEEP | 128, 32, 48 |
| `b` | INK | 22, 22, 30 |
| `s` | STEEL | 86, 95, 137 |
| `w` | BONE | 192, 202, 245 |
| `e` | ACCENT | CSS `var(--accent-core)` / baked `#d2aaf7` |
| space | transparent | — |

Grid: **66×68** occupied cells on a traced 72×72 canvas. Reads at **28px**; hero/OG
uses crisp rects on yoru void.

## Consumers

- **Site** — `generate.mjs` writes `site/public/yoru-tengu.svg` (+ PNG for
  og:image). Nose-tip accent pixel uses `var(--accent-core)` with yoru fallback.

## Commands

```bash
node scripts/tengu/generate.mjs            # write source + site assets
node scripts/tengu/generate.mjs --check    # fail if stale

node scripts/tengu/import-svg.mjs          # source.svg → tengu.pixels
node scripts/tengu/generate.mjs

# Re-establish the silhouette from an approved reference (macOS):
sips -s format bmp reference.png --out /tmp/koi-tengu.bmp
node scripts/tengu/trace-reference.mjs /tmp/koi-tengu.bmp 72
node scripts/tengu/generate.mjs
```

## How to change The Tengu

- **Recolour** → edit `palette.mjs`, then `generate.mjs`.
- **Reshape (small)** → edit `tengu.pixels`, then `generate.mjs`.
- **Redraw** → edit `source.svg`, then `import-svg.mjs`, then `generate.mjs`.
- **Retrace an approved reference** → run `trace-reference.mjs`; it preserves the mask silhouette
  while reducing the source colours to semantic lacquer, ink, steel, bone, and accent roles.

OG bloom is compositional (`buildOg` in `generate.mjs`).
