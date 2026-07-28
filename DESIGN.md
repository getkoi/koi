<!-- SEED: direction locked from Catppuccin pastels + Tokyo Night cool darks + The Sentinel. -->
---
name: koi
description: A four-hour Japanese pixel-art world for a verification-obsessed engineering framework — circling koi, The Sentinel, The Kitsune, and The Tengu. Soft Catppuccin-inspired pastels (yoru / yoi / asa / hiru) with a sakura-mauve accent and cooler Tokyo-Night darks.
colors:
  accent: "#cba6f7"
  accent-core: "#f5c2e7"
  accent-hiru: "#8839ef"
  accent-hiru-core: "#ea76cb"
  blood-lacquer: "#e64553"
  yoru-void: "#1a1b26"
  yoru-obsidian: "#16161e"
  yoru-charcoal: "#24283b"
  yoru-steel: "#414868"
  yoru-ash: "#565f89"
  yoru-fog: "#a9b1d6"
  yoru-bone: "#c0caf5"
  yoi-void: "#24273a"
  yoi-obsidian: "#1e2030"
  yoi-charcoal: "#363a4f"
  yoi-steel: "#494d64"
  yoi-ash: "#6e738d"
  yoi-fog: "#a5adcb"
  yoi-bone: "#cad3f5"
  asa-void: "#303446"
  asa-obsidian: "#292c3c"
  asa-charcoal: "#414559"
  asa-steel: "#51576d"
  asa-ash: "#737994"
  asa-fog: "#a5adce"
  asa-bone: "#c6d0f5"
  hiru-void: "#eff1f5"
  hiru-obsidian: "#e6e9ef"
  hiru-charcoal: "#ccd0da"
  hiru-steel: "#bcc0cc"
  hiru-ash: "#9ca0b0"
  hiru-fog: "#6c6f85"
  hiru-bone: "#4c4f69"
  jade: "#a6e3a1"
  jade-hiru: "#40a02b"
  amber: "#f9e2af"
  amber-hiru: "#df8e1d"
typography:
  display:
    fontFamily: "'Geist Pixel Square', DotGothic16, monospace"
    fontSize: "clamp(2.2rem, 6vw, 4.5rem)"
    fontWeight: 400
    lineHeight: 1.05
    letterSpacing: "normal"
  headline:
    fontFamily: "'Geist Pixel Square', DotGothic16, monospace"
    fontSize: "clamp(1.75rem, 3.6vw, 2.6rem)"
    fontWeight: 400
    lineHeight: 1.15
    letterSpacing: "0"
  body:
    fontFamily: "Geist, ui-sans-serif, system-ui, sans-serif"
    fontSize: "1.0625rem"
    fontWeight: 400
    lineHeight: 1.7
    letterSpacing: "-0.01em"
  label:
    fontFamily: "'Geist Mono', ui-monospace, Menlo, Consolas, monospace"
    fontSize: "0.8125rem"
    fontWeight: 500
    lineHeight: 1.5
    letterSpacing: "0.02em"
---

# Design System: koi

## 1. Overview

**Creative North Star: a hand-built mythic instrument**

koi is rendered as a hand-crafted Japanese pixel-art world. Two koi circle as the product's
continuous system; a masked iron guardian watches the method's gate; Kitsune drives; Tengu judges.
Every mark has a job in the system rather than serving as mascot decoration. This is the visual
argument for the product's thesis — *never trust the self-report; verify on disk.*

The Sentinel has **four hours** of the same temple, on a Catppuccin-inspired pastel ladder with a
Japan-tilted twist (cooler Tokyo-Night neutrals on the dark hours, one sakura-mauve accent
everywhere):

| Hour | Sense | Flavor base |
|------|--------|-------------|
| **yoru** (夜) | deep night | Mocha + Tokyo Night cool void |
| **yoi** (宵) | evening | Macchiato |
| **asa** (朝) | morning | Frappé |
| **hiru** (昼) | day | Latte |

**Accent** is the sakura-mauve emissive role (`--accent`, `--accent-core`, …). Soft pastel glow is
welcome — atmosphere, eyes, CTAs, and ambient blooms may share the accent family. The hour remaps
neutrals and accent lightness; the accent *hue family* stays sakura-mauve.

The craft bar is a lovingly-made modern pixel game on a quieter, eye-comfortable pastel palette.
Every element is placed by hand, on a pixel grid, with intent. Density is deliberate and unhurried —
one idea per fold. Depth comes from *light and soft glow*, not hard drop-shadows: flat pixel planes
stacked by tone, with sakura-mauve blooms where focus lives. Motion is ambient (eye-flicker,
wind-blown cherry blossoms) with crisp interaction feedback. Social / OG art stays **yoru**. The TUI
follows the same four hours (cockpit + The Kitsune intro), with best-effort terminal detect
(dark → `yoru`, light → `hiru`) and an explicit `--theme` / `YOKAI_THEME` override. Circling
**koi** are koi's product mark; **The Sentinel** is junji's mark; **The Kitsune** is yokai's mark
(pale face + blood-lacquer markings); and the long-nosed lacquer **Tengu mask** is tengu's mark.
Site chrome is an icon rail (Koi, Sentinel, Kitsune, pixel `D`, Tengu) plus a rounded main stage
with a dimmed corner mark per surface.

This system rejects generic SaaS templates, AI-generated slop, enterprise stock imagery, cream/sand
body backgrounds, and harsh high-contrast “hacker terminal” blacks. Within pixel art: no retro-8-bit
kitsch, NES clip-art, or crypto-NFT gloss.

**Key Characteristics:**
- One hand-built cast, four hours: yoru / yoi / asa / hiru; sakura-mauve accent; soft pastel comfort.
- Soft emissive atmosphere (not scarce single-fire) — still no gray drop-shadow lift.
- Pixel display type (Geist Pixel Square) + a fully legible Geist sans body — atmosphere up top, WCAG-AA clarity in the prose.
- Mono labels lead with Geist Mono (TUI inherits the terminal face — prefer SF Mono / system mono).
- DotGothic16 remains only as the kanji / mythic-glyph fallback behind Geist Pixel Square.
- Ambient life (eye-flicker, cherry blossoms), snappy interaction, zero scroll-jacking.
- One idea per fold; nothing on the page that isn't doing work.

## 2. Colors

### Accent (primary — sakura mauve)

Theme-agnostic role tokens: `--accent`, `--accent-core`, `--accent-soft`, `--accent-line`.

- **Dark hours** (`yoru` / `yoi` / `asa`): accent `#cba6f7` (mauve) / core `#f5c2e7` (sakura pink).
- **Day hour** (`hiru`): accent `#8839ef` / core `#ea76cb` — same family, Latte lightness for AA on pale canvas.

### Secondary
- **Blood Lacquer** (`#e64553`): Armor lacing and structural crimson. Softened Catppuccin red — not
  emissive body text.

### Neutrals — per hour

Same token *names* remap under `[data-theme="yoru"|"yoi"|"asa"|"hiru"]`:

| Token | yoru | yoi | asa | hiru |
|-------|------|-----|-----|------|
| **Void** (page base) | `#1a1b26` | `#24273a` | `#303446` | `#eff1f5` |
| **Obsidian** (panels) | `#16161e` | `#1e2030` | `#292c3c` | `#e6e9ef` |
| **Charcoal** (raised) | `#24283b` | `#363a4f` | `#414559` | `#ccd0da` |
| **Steel** (borders) | `#414868` | `#494d64` | `#51576d` | `#bcc0cc` |
| **Ash** (disabled) | `#565f89` | `#6e738d` | `#737994` | `#9ca0b0` |
| **Fog** (secondary text) | `#a9b1d6` | `#a5adcb` | `#a5adce` | `#6c6f85` |
| **Bone** (primary ink) | `#c0caf5` | `#cad3f5` | `#c6d0f5` | `#4c4f69` |

**Ash** is never body copy. **Fog** must stay ≥4.5:1 on Void/Obsidian. **hiru** canvas stays cool
Catppuccin Latte — not cream/sand/parchment.

### Tertiary (semantic only)
- **Jade**: `#a6e3a1` (dark hours) / `#40a02b` (`hiru`) — verified / gate-green — mechanics only.
- **Amber**: `#f9e2af` (dark hours) / `#df8e1d` (`hiru`) — gated / caution — mechanics only.

### Named Rules
**The Soft Atmosphere Rule.** Sakura-mauve glow may bloom on eyes, CTAs, live chrome, and gentle
ambient atmosphere — comfortable pastels, not a single scarce torch. Still: no gray soft drop-shadows
to fake card lift.

**The Status-Only Rule.** `jade` and `amber` are forbidden as decorative or brand colors. They appear
*only* when the page literally represents junji's mechanics. Elsewhere, accent is `--accent` /
`blood-lacquer` and calm is neutral.

**The Cool-Day Rule.** `hiru` (and light reading preference) never uses a cream/sand/beige body
background. Canvas stays cool Latte stone; warmth is sakura accent, lacquer, and blossom.

**The Comfort Contrast Rule.** Every hour keeps WCAG 2.1 AA for body text on canvas. Dark hours use
soft Mocha/Macchiato/Frappé voids — never harsh pure black. Mute text stays usable.

## 3. Typography

**Display Font:** Geist Pixel Square (Latin pixel display; self-hosted WOFF2 at
`site/public/fonts/GeistPixel-Square.woff2` — Google Fonts currently serves only Pixel Regular via
the CSS API), with DotGothic16 as the fallback for Japanese kana / kanji (順次 and mythic glyphs).
**Body / Headline Font:** Geist (Google Fonts; `ui-sans-serif, system-ui` fallback).
**Label / Mono Font:** Geist Mono (Google Fonts; `ui-monospace, Menlo, Consolas, monospace` fallback).
The TUI cannot load a font — document that operators should prefer SF Mono or the system monospace
face in their terminal emulator.

**Character:** A pixel display face carries the game-world identity up top; Geist carries the
argument in the body; monospace marks the genuine technical texture. DotGothic16 is not a fourth
voice — it is a kanji fallback only.

### Hierarchy
- **Display** (Geist Pixel Square 400, `clamp(2.2rem, 6vw, 4.5rem)`, line-height 1.05): Hero
  wordmarks and mythic accents. Pixel-native — keep letter-spacing at `normal` or positive; never
  tighten. Japanese display glyphs fall through to DotGothic16.
- **Headline** (Geist Pixel Square 400, `clamp(1.75rem, 3.6vw, 2.6rem)`, 1.15, tracking 0): Section
  headings (`.sec-h`, docs `h2`, page titles).
- **Title** (Geist Pixel Square 400, ~1.25–1.55rem, 1.3): Card titles, docs `h3`/`h4`, sub-section
  labels.
- **Body** (Geist 400, 1.0625rem / 17px, 1.7, -0.01em): All prose. Cap measure at 65–75ch.
- **Label** (Geist Mono 500, 0.8125rem, 1.5, +0.02em): Kickers, commands, file names, verb names.

### Named Rules
**The Legible-Body Rule.** Pixel type is display-only. Body copy is *always* Geist at ≥16px.

**The Kanji-as-Signature Rule.** Product wordmark is `koi`. 順次 and mythic glyphs are sparingly
rendered via the display stack — Geist Pixel Square for Latin, DotGothic16 for Japanese.

## 4. Elevation

Depth is **light and soft glow, not shadow.** Surfaces stack by tone (Void → Obsidian → Charcoal →
Steel). Traditional soft gray drop-shadows are avoided. Focus comes from sakura-mauve emission and
tonal lift.

### Glow Vocabulary
- **Accent Bloom** (`--glow-accent`): Around the guardian's eyes, CTAs on hover, live elements, and
  gentle ambient atmosphere. Derives from the current hour's `--accent`.
- **Tonal Lift** (no shadow — a one-step-lighter background): Raised surfaces separate by value and a
  1px `steel` border.

### Named Rules
**The No-Soft-Shadow Rule.** Flat by default. Forbidden: diffuse gray drop-shadows under cards.
Surfaces separate by tone and a 1px `steel` border. Glow is light (accent), not shade.

## 5. Components

Canonical primitives: accent-glow primary buttons (`.btn-accent`), flat charcoal cards with 1px steel
borders, monospace verb chips, pixel-scene heroes with inlined role-based SVG marks (so emissive
details can follow `--accent`), four-hour theme cycle in the icon rail, ambient flicker. Docs and tengu share the same
tokens. TUI chrome is mouse-first (labeled hit chips) with keyboard chords as dim secondary hints;
prefer generous spacing and clear hit targets.

## 6. Do's and Don'ts

### Do:
- **Do** use sakura-mauve `--accent` as the emissive family across all four hours.
- **Do** keep `hiru` on a cool Latte canvas; put warmth in accent and craft, never cream body bg.
- **Do** render **all headings** and the junji hero wordmark in Geist Pixel Square (DotGothic16
  for Japanese glyphs); keep **all body copy in Geist at ≥16px** with ≥4.5:1 contrast in every hour.
- **Do** convey depth with tonal layering + Accent Bloom, never with soft gray drop-shadows.
- **Do** align art to a consistent pixel grid; scale sprites by integer factors with
  `image-rendering: pixelate`.
- **Do** keep motion ambient with a `prefers-reduced-motion: reduce` fallback.
- **Do** reserve **jade**/**amber** exclusively for depicting the method's real mechanics.
- **Do** respect ambient preference on first visit (dark → `yoru`, light → `hiru`), persist an
  explicit hour choice, and avoid FOUC.

### Don't:
- **Don't** build a generic SaaS landing page — no gradient hero, no three identical feature cards, no
  big hero-metric numbers, no tiny tracked uppercase eyebrow above every section.
- **Don't** ship AI-generated slop, enterprise-corporate stock photos, or "trusted by" logo rows.
- **Don't** use cream/sand/beige as the light body background, or harsh pure-black voids.
- **Don't** over-animate: no scroll-jacking, no parallax spectacle.
- **Don't** use retro-8-bit kitsch, NES clip-art, or crypto-"pixel"-NFT gloss.
- **Don't** set body text in a pixel/bitmap face, tighten letter-spacing on pixel glyphs, or upscale
  pixel art by non-integer factors.
- **Don't** add soft gray drop-shadows, glassmorphism, or gradient text as decoration.
- **Don't** name hours dark/light — say yoru / yoi / asa / hiru.
