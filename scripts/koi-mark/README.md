# koi mark — asset pipeline

Product umbrella mark: two koi chasing head-to-tail in a near-circular silhouette —
bone/white kohaku (fish A, top arc) and lacquer/sakura (fish B, bottom arc). Site-only
pipeline. Twin of [`scripts/sentinel/`](../sentinel/) and [`scripts/kitsune/`](../kitsune/).
No dependencies — just `node`.

## Sources of truth

| What | Where | Owns |
| --- | --- | --- |
| **Fish A shape** | [`koi-a.pixels`](koi-a.pixels) | kohaku body roles |
| **Fish B shape** | [`koi-b.pixels`](koi-b.pixels) | lacquer body roles |
| **Colours** | [`palette.mjs`](palette.mjs) | RGB per role (+ CSS accent) |
| **Artwork** | [`source.svg`](source.svg) | flat grouped import input |

### Role palettes (yoru)

**Fish A** (`koi-a.pixels`)

| Char | Role | RGB |
| --- | --- | --- |
| `.` | OUTLINE | 65, 72, 104 |
| `#` | BONE | 192, 202, 245 |
| `=` | BONE_SHADE | 169, 177, 214 |
| `:` | BONE_DEEP | 122, 130, 160 |
| `p` | PATCH | 230, 69, 83 |

**Fish B** (`koi-b.pixels`)

| Char | Role | RGB |
| --- | --- | --- |
| `.` | OUTLINE | 65, 72, 104 |
| `r` | LACQUER_DARK | 128, 32, 48 |
| `R` | LACQUER | 204, 57, 71 |
| `e` | ACCENT | CSS `var(--accent)` / baked `#cba6f7` |

Grid: **62×58** occupied cells on a traced 64×64 canvas. Reads at **28px** icon-rail size; hero/OG scales with
integer `shape-rendering="crispEdges"` rects.

## SVG groups (animation)

Generated `yoru-koi.svg` wraps each fish in semantic groups for CSS animation:

- `class="koi koi--a"` — bone kohaku (upper arc)
- `class="koi koi--b"` — lacquer koi (lower arc)

## Commands

```bash
node scripts/koi-mark/generate.mjs            # write source + site assets
node scripts/koi-mark/generate.mjs --check    # fail if stale

node scripts/koi-mark/import-svg.mjs          # source.svg → koi-a/b.pixels
node scripts/koi-mark/generate.mjs

# Re-establish the silhouette from an approved reference (macOS):
sips -s format bmp reference.png --out /tmp/koi.bmp
node scripts/koi-mark/trace-reference.mjs /tmp/koi.bmp 64
node scripts/koi-mark/generate.mjs
```

## How to change the mark

- **Recolour** → edit `palette.mjs`, then `generate.mjs`.
- **Reshape (small)** → edit `koi-a.pixels` / `koi-b.pixels`, then `generate.mjs`.
- **Redraw** → edit `source.svg` (keep groups), then `import-svg.mjs`, then `generate.mjs`.
- **Retrace an approved reference** → run `trace-reference.mjs`; it separates the original red/white
  and gold fish into two role grids, while `palette.mjs` keeps final colour under koi's control.

OG composition is set in `buildOg` (`generate.mjs`).
