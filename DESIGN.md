<!-- dotto — pixel design system for koi. Owned mix (sakura × lacquer × iron) across four hours. -->
---
name: dotto
description: >-
  Pixel design system for the koi product: four hours yoru / yoi / asa / hiru
  from an owned sakura / lacquer / iron mix, Geist Pixel Square display, Geist
  body, CSS-first open-box components on Base UI. Circling koi, The Sentinel,
  and The Kitsune are product marks that sit on this system.
seeds:
  sakura: "#d4a5e8"
  lacquer: "#e23d4f"
  iron: "#2a2f45"
  jade: "#7ecf8a"
  amber: "#e6c07b"
colors:
  # yoru (夜)
  yoru-void: "#131a2a"
  yoru-obsidian: "#0c1323"
  yoru-charcoal: "#212939"
  yoru-steel: "#404858"
  yoru-ash: "#565e6e"
  yoru-fog: "#aba6c6"
  yoru-bone: "#cbc5ec"
  yoru-accent: "#d2aaf7"
  yoru-accent-core: "#fbcbff"
  yoru-blood: "#df4a5d"
  yoru-jade: "#95d898"
  yoru-amber: "#f6d297"
  yoru-blossom: "#ffbbf5"
  yoru-blossom-soft: "#ffd2f5"
  yoru-plan: "#8cbaf7"
  yoru-tool: "#7ed4de"
  yoru-file: "#89cebb"
  yoru-judge: "#aabaf8"
  yoru-select: "#3b2b46"
  # yoi (宵)
  yoi-void: "#232839"
  yoi-obsidian: "#1b2132"
  yoi-charcoal: "#373d4d"
  yoi-steel: "#4c5263"
  yoi-ash: "#686e80"
  yoi-fog: "#aea5c4"
  yoi-bone: "#d5caf1"
  yoi-accent: "#d0a3e8"
  yoi-accent-core: "#f7c4f5"
  yoi-blood: "#ed5765"
  yoi-jade: "#8dd194"
  yoi-amber: "#eecc90"
  yoi-blossom: "#ffbbf5"
  yoi-blossom-soft: "#ffd2f5"
  yoi-plan: "#85b4f0"
  yoi-tool: "#7ed4de"
  yoi-file: "#89cebb"
  yoi-judge: "#b0b8f8"
  yoi-select: "#4b3b56"
  # asa (朝)
  asa-void: "#353648"
  asa-obsidian: "#2e2e40"
  asa-charcoal: "#4a4b5d"
  asa-steel: "#5b5c6d"
  asa-ash: "#717385"
  asa-fog: "#b4a3c1"
  asa-bone: "#d6c1e6"
  asa-accent: "#d39bd4"
  asa-accent-core: "#f8bce3"
  asa-blood: "#f55f62"
  asa-jade: "#83cb91"
  asa-amber: "#e6c689"
  asa-blossom: "#ffbbf5"
  asa-blossom-soft: "#ffd2f5"
  asa-plan: "#85ade7"
  asa-tool: "#7ed4de"
  asa-file: "#89cebb"
  asa-judge: "#bdb4f4"
  asa-select: "#5d4b63"
  # hiru (昼) — AA-first day courtyard
  hiru-void: "#e5edff"
  hiru-obsidian: "#dbe3f5"
  hiru-charcoal: "#c7cedf"
  hiru-steel: "#b4baca"
  hiru-ash: "#9298a6"
  hiru-fog: "#555768"
  hiru-bone: "#3a3c4c"
  hiru-accent: "#67437d"
  hiru-accent-core: "#8d5e8f"
  hiru-blood: "#ad1034"
  hiru-jade: "#21652d"
  hiru-amber: "#85652b"
  hiru-blossom: "#d88ec7"
  hiru-blossom-soft: "#dfabcd"
  hiru-plan: "#3c5aa1"
  hiru-tool: "#02717a"
  hiru-file: "#256b5b"
  hiru-judge: "#5c649c"
  hiru-select: "#ecdff3"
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
spacing: [4, 8, 12, 16, 24, 32, 48, 64]
radius: [0, 2, 4, 8, 12]
motion:
  ambient: "6s–12s loops"
  feedback: "120ms–180ms"
  theme: "≤200ms token swap"
---

# Design System: dotto

## 1. Overview

**dotto** is the pixel design system. **koi** is the product that wears it. Cast marks (circling koi, The Sentinel, The Kitsune, the closed book) sit on this system; they are not the name of it.

**Creative North Star: a hand-built mythic instrument**

koi is rendered as a hand-crafted Japanese pixel-art world. Two koi circle as the product's
continuous system; a masked iron guardian watches the method's gate; Kitsune drives.
Every mark has a job in the system rather than serving as mascot decoration. This is the visual
argument for the product's thesis — *never trust the self-report; verify on disk.*

The same temple is seen in **four hours**. Neutrals and accents are remapped by an owned mix of
three brand seeds — **sakura**, **lacquer**, and **iron** — plus semantic **jade** / **amber**.
No upstream theme names; every published hex is koi's.

| Hour | Sense | Temperature |
|------|--------|-------------|
| **yoru** (夜) | deep night | iron-cool void, sakura emission |
| **yoi** (宵) | evening | iron→neutral lift |
| **asa** (朝) | morning | slight sakura warmth |
| **hiru** (昼) | day | cool iron stone; AA-deepened accents |

Accent is the sakura emissive family (`--accent`, `--accent-core`, …). Soft pastel glow is welcome —
atmosphere, eyes, CTAs, and ambient blooms may share that family. Blossom tokens (`--blossom`) carry
petal atmosphere so interactive accent stays free. Depth comes from *light and soft glow*, not hard
drop-shadows. Motion is ambient (eye-flicker, wind-blown cherry blossoms) with crisp interaction
feedback. Social / OG art stays **yoru**.

The TUI defaults to **terminal** (emulator 16-color slots; The Kitsune drawing keeps its branded
RGB). The same four hours are available via `--theme` / `YOKAI_THEME` or the `[t]` cycle. Circling **koi**
are koi's product mark; **The Sentinel** is junji's mark; **The Kitsune** is yokai's mark (pale face
+ blood-lacquer markings). Site chrome is an
icon rail (Koi, Sentinel, Kitsune, closed book) plus a rounded main stage with a dimmed corner
mark per surface.

This system rejects generic SaaS templates, AI-generated slop, enterprise stock imagery, cream/sand
body backgrounds, and harsh high-contrast “hacker terminal” blacks. Within pixel art: no retro-8-bit
kitsch, NES clip-art, or crypto-NFT gloss.

**Key Characteristics:**
- One hand-built cast, four hours: yoru / yoi / asa / hiru; sakura accent from an owned mix.
- Soft emissive atmosphere — still no gray drop-shadow lift.
- Pixel display type (Geist Pixel Square) + fully legible Geist sans body.
- Mono labels lead with Geist Mono (TUI inherits the terminal face — prefer SF Mono / system mono).
- DotGothic16 remains only as the kanji / mythic-glyph fallback behind Geist Pixel Square.
- Ambient life (eye-flicker, cherry blossoms), snappy interaction, zero scroll-jacking.
- One idea per fold; nothing on the page that isn't doing work.

## 2. Foundations — seeds & mix

### Brand seeds (immutable)

| Seed | Hex | Role |
|------|-----|------|
| **sakura** | `#d4a5e8` | Emissive accent family |
| **lacquer** | `#e23d4f` | Structural crimson (armor, fail) |
| **iron** | `#2a2f45` | Cool void / steel undertone |
| **jade** | `#7ecf8a` | Verified / gate-green (semantic only) |
| **amber** | `#e6c07b` | Gated / caution (semantic only) |

### Mix formula (OKLCH)

Hours differ by **lightness ladder** and a small **iron↔sakura temperature** shift. Roles are mixed,
then clamped to sRGB; published hexes below are the binding artifact.

1. **Hour params** — void lightness; temperature lean in degrees (`yoru` cooler / iron, `asa` warmer /
   sakura); `hiru` inverts surface/ink and deepens interactive colors until WCAG AA on void.
2. **Neutrals** — iron-tinted OKLCH ramp: void → obsidian → charcoal → steel → ash → fog → bone.
   Fog/bone pick up a slight lavender-blue lean from iron+sakura so ink feels mythic, not gray.
3. **Accent / accent-core** — sakura seed × hour L/C + hue lean (`yoru` cooler, `asa` warmer). Core is
   a warmer pink sibling. On `hiru`, deepen until ≥4.5:1 (accent) on void.
4. **Blood** — lacquer × hour L; softened on dark hours, AA crimson on `hiru`.
5. **Jade / amber** — semantic seeds × hour L; `hiru` darkened for AA.
6. **Blossom / blossom-soft** — sakura-warmer, higher chroma than accent — atmosphere / petals only.
7. **Harness semantics** — plan (iron-cool blue), build (= amber), seal (= jade), tool (sky), file
   (teal), judge (cool lavender), fail (= blood), think (= ash).

Do not invent ad-hoc hexes in product surfaces — extend the mix, then publish.

## 3. Colors

### Neutrals — per hour

Same token *names* remap under `[data-theme="yoru"|"yoi"|"asa"|"hiru"]`:

| Token | yoru | yoi | asa | hiru |
|-------|------|-----|-----|------|
| **Void** (page base) | `#131a2a` | `#232839` | `#353648` | `#e5edff` |
| **Obsidian** (panels) | `#0c1323` | `#1b2132` | `#2e2e40` | `#dbe3f5` |
| **Charcoal** (raised) | `#212939` | `#373d4d` | `#4a4b5d` | `#c7cedf` |
| **Steel** (borders) | `#404858` | `#4c5263` | `#5b5c6d` | `#b4baca` |
| **Ash** (disabled) | `#565e6e` | `#686e80` | `#717385` | `#9298a6` |
| **Fog** (secondary text) | `#aba6c6` | `#aea5c4` | `#b4a3c1` | `#555768` |
| **Bone** (primary ink) | `#cbc5ec` | `#d5caf1` | `#d6c1e6` | `#3a3c4c` |

**Ash** is never body copy. **Fog** must stay ≥4.5:1 on Void/Obsidian. **hiru** canvas stays cool
iron stone — not cream/sand/parchment.

### Accent (sakura family — remaps every hour)

Theme role tokens: `--accent`, `--accent-core`, `--accent-soft`, `--accent-line`.

| Hour | accent | accent-core |
|------|--------|-------------|
| yoru | `#d2aaf7` | `#fbcbff` |
| yoi | `#d0a3e8` | `#f7c4f5` |
| asa | `#d39bd4` | `#f8bce3` |
| hiru | `#67437d` | `#8d5e8f` |

### Blood lacquer

| Hour | blood |
|------|-------|
| yoru | `#df4a5d` |
| yoi | `#ed5765` |
| asa | `#f55f62` |
| hiru | `#ad1034` |

Armor lacing and structural crimson — not emissive body text.

### Blossom (atmosphere)

| Hour | blossom | blossom-soft |
|------|---------|--------------|
| yoru / yoi / asa | `#ffbbf5` | `#ffd2f5` |
| hiru | `#d88ec7` | `#dfabcd` |

Petals and ambient sakura use blossom — not `--accent`.

### Semantic (mechanics only)

| Hour | jade | amber |
|------|------|-------|
| yoru | `#95d898` | `#f6d297` |
| yoi | `#8dd194` | `#eecc90` |
| asa | `#83cb91` | `#e6c689` |
| hiru | `#21652d` | `#85652b` |

### Named rules

**The Soft Atmosphere Rule.** Sakura glow may bloom on eyes, CTAs, live chrome, and gentle ambient
atmosphere — comfortable pastels, not a single scarce torch. Still: no gray soft drop-shadows to
fake card lift.

**The Status-Only Rule.** `jade` and `amber` are forbidden as decorative or brand colors. They appear
*only* when the page literally represents junji's mechanics. Elsewhere, accent is `--accent` /
blood-lacquer and calm is neutral.

**The Cool-Day Rule.** `hiru` (and light reading preference) never uses a cream/sand/beige body
background. Canvas stays cool iron stone; warmth is sakura accent, lacquer, and blossom.

**The Comfort Contrast Rule.** Every hour keeps WCAG 2.1 AA for body text on canvas. Dark hours use
soft iron voids — never harsh pure black. Mute text stays usable. **hiru** is AA-first: interactive
and semantic colors deepen until they clear 4.5:1 on void.

## 4. Typography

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

### Named rules

**The Legible-Body Rule.** Pixel type is display-only. Body copy is *always* Geist at ≥16px.

**The Kanji-as-Signature Rule.** Product wordmark is `koi`. 順次 and mythic glyphs are sparingly
rendered via the display stack — Geist Pixel Square for Latin, DotGothic16 for Japanese.

## 5. Elevation

Depth is **light and soft glow, not shadow.** Surfaces stack by tone (Void → Obsidian → Charcoal →
Steel). Traditional soft gray drop-shadows are avoided. Focus comes from sakura emission and tonal
lift.

### Glow vocabulary

- **Accent Bloom** (`--glow-accent`): Around the guardian's eyes, CTAs on hover, live elements, and
  gentle ambient atmosphere. Derives from the current hour's `--accent`.
- **Tonal Lift** (no shadow — a one-step-lighter background): Raised surfaces separate by value and a
  1px `steel` border.

### Named rules

**The No-Soft-Shadow Rule.** Flat by default. Forbidden: diffuse gray drop-shadows under cards.
Surfaces separate by tone and a 1px `steel` border. Glow is light (accent), not shade.

## 6. Spacing & radius

**Base unit: 4px.** Scale: `4 / 8 / 12 / 16 / 24 / 32 / 48 / 64`.

**Radius:** `0 | 2 | 4 | 8 | 12`. Interactive chrome (buttons, chips, fields, badges, panels) uses a **4px** single-step clip (`--notch`; 2px on `sm`) and a 2px `--btn-line` — one L-cut per corner, not a staircase cartridge. 8 / 12 stay available for the stage shell. Do not use radius on pixel sprites.
Sprites stay on an integer pixel grid and scale by integer factors with `image-rendering: pixelate`.

## 7. Motion

| Token | Duration | Use |
|-------|----------|-----|
| **ambient** | ~6–12s loops | Eye flicker, blossom fall, gentle atmosphere |
| **feedback** | 120–180ms | Hover, press, focus chrome |
| **theme** | ≤200ms | Hour token swap — no page-wide fade spectacle |

**`prefers-reduced-motion: reduce`:** ambient off; feedback instant (or ≤50ms opacity only); no
theme cross-fade spectacle. Never scroll-jack; never parallax spectacle.

## 8. Iconography & marks

| Mark | Owns | Notes |
|------|------|-------|
| Circling **koi** | Product `/` | Continuous system — not another cast character |
| **The Sentinel** | junji `/junji` | Armored guardian; emissive eyes follow `--accent` |
| **The Kitsune** | yokai | Pale face + blood-lacquer markings |
| Closed **book** | docs | Reading-room mark |

OG / social art stays **yoru**. Inlined role SVGs should use `var(--accent, <yoru-accent>)` so live
hours remount correctly; baked PNGs may lag one regen pass.

## 9. Components

Implementation lives in [`packages/dotto/`](packages/dotto/) (`@getkoi/dotto`: tokens + CSS). Site React wrappers live in [`site/src/dotto/`](site/src/dotto/). Orihon stamps the same slots from its own React primitives. Open-box: parts stamp `data-slot`, `data-variant`, `data-size`, `data-surface`, `data-status`. CSS targets those attributes with Tailwind tokens. React wrappers add Base UI behavior (`data-open`, `data-pressed`, `data-highlighted`). Astro stamps the same slots with no island. Hours remap via `html[data-theme]`.

### Axes

| Axis | Values | Where |
|------|--------|--------|
| **variant** | `default` \| `accent` \| `ghost` \| `outline` \| `destructive` | actions (Button, IconButton, Link-as-button) |
| **status** | `neutral` \| `accent` \| `jade` \| `amber` \| `blood` plus harness `plan` / `tool` / `file` / `judge` | Badge, Alert, Progress only |
| **surface** | `frame` (docs default: single-step pixel corner, 2px `--btn-line`, hard offset) \| `notch` (marketing CTA: same corner + dither + offset) | Button |
| **size** | `sm` \| `md` \| `lg` | controls; `md`/`lg` min hit 44px |

Jade and amber are status-only — never a `tone="green"` on Button. Destructive is blood, for halt/delete only. Links that look like buttons are styled `<a data-slot="button">`, not Base UI Button (that component enforces button semantics).

Slot names are unprefixed (`button`, `combobox-popup`, …) so a later package extraction stays stable. Anatomy: [`packages/dotto/ANATOMY.md`](packages/dotto/ANATOMY.md).

Mermaid uses `theme: "base"` and a per-hour `themeVariables` map from the same tokens (node fill charcoal, labels bone, edges steel/fog). No `handDrawn` look — it fails body-text contrast. Diagrams re-render on `koi:theme-change`. Do not bake `classDef` hexes into docs MDX.

Product chrome that is not a primitive: pixel-scene heroes with inlined role SVG marks, four-hour cycle in the icon rail, ambient blossom + flicker. TUI chrome follows the same hours, mouse-first.

## 10. Act semantics

Driver chrome uses the same hour remaps. Binding map:

| Role | Meaning | yoru | yoi | asa | hiru |
|------|---------|------|-----|-----|------|
| **plan** | Plan act | `#8cbaf7` | `#85b4f0` | `#85ade7` | `#3c5aa1` |
| **build** | Build act (= amber) | `#f6d297` | `#eecc90` | `#e6c689` | `#85652b` |
| **seal** | Seal act (= jade) | `#95d898` | `#8dd194` | `#83cb91` | `#21652d` |
| **turn** | Driver accent (= accent) | `#d2aaf7` | `#d0a3e8` | `#d39bd4` | `#67437d` |
| **tool** | Tool calls | `#7ed4de` | `#7ed4de` | `#7ed4de` | `#02717a` |
| **file** | File edits | `#89cebb` | `#89cebb` | `#89cebb` | `#256b5b` |
| **judge** | Judge instrumentation | `#aabaf8` | `#b0b8f8` | `#bdb4f4` | `#5c649c` |
| **fail** | Halt / fail (= blood) | `#df4a5d` | `#ed5765` | `#f55f62` | `#ad1034` |
| **think** | Reasoning (= ash) | `#565e6e` | `#686e80` | `#717385` | `#9298a6` |
| **select** | Selection wash | `#3b2b46` | `#4b3b56` | `#5d4b63` | `#ecdff3` |

Gauge degrade: jade → amber → blood as context fills.

## 11. Do's and Don'ts

### Do

- **Do** derive new colors from the sakura / lacquer / iron mix, then publish hexes.
- **Do** remap `--accent` every hour; keep `hiru` AA-first on void.
- **Do** keep `hiru` on a cool iron-stone canvas; put warmth in accent, lacquer, and blossom.
- **Do** render **all headings** and the junji hero wordmark in Geist Pixel Square (DotGothic16 for
  Japanese glyphs); keep **all body copy in Geist at ≥16px** with ≥4.5:1 contrast in every hour.
- **Do** convey depth with tonal layering + Accent Bloom, never with soft gray drop-shadows.
- **Do** align art to a consistent pixel grid; scale sprites by integer factors.
- **Do** keep motion ambient with a `prefers-reduced-motion: reduce` fallback.
- **Do** reserve **jade** / **amber** exclusively for depicting the method's real mechanics.
- **Do** use `--blossom` for petals and ambient sakura, not `--accent`.
- **Do** respect ambient preference on first visit (dark → `yoru`, light → `hiru`), persist an
  explicit hour choice, and avoid FOUC.

### Don't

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
- **Don't** paste third-party theme hexes into product surfaces.

## 12. Export appendix (tooling)

Paste-ready mirror of the binding tokens for Claude Design / Figma / other tooling. YAML frontmatter
above is canonical; JSON below must stay in lockstep.

```json
{
  "name": "dotto",
  "seeds": {
    "sakura": "#d4a5e8",
    "lacquer": "#e23d4f",
    "iron": "#2a2f45",
    "jade": "#7ecf8a",
    "amber": "#e6c07b"
  },
  "hours": {
    "yoru": {
      "void": "#131a2a",
      "obsidian": "#0c1323",
      "charcoal": "#212939",
      "steel": "#404858",
      "ash": "#565e6e",
      "fog": "#aba6c6",
      "bone": "#cbc5ec",
      "accent": "#d2aaf7",
      "accent-core": "#fbcbff",
      "blood": "#df4a5d",
      "jade": "#95d898",
      "amber": "#f6d297",
      "blossom": "#ffbbf5",
      "blossom-soft": "#ffd2f5",
      "plan": "#8cbaf7",
      "build": "#f6d297",
      "seal": "#95d898",
      "tool": "#7ed4de",
      "file": "#89cebb",
      "judge": "#aabaf8",
      "fail": "#df4a5d",
      "think": "#565e6e",
      "select": "#3b2b46"
    },
    "yoi": {
      "void": "#232839",
      "obsidian": "#1b2132",
      "charcoal": "#373d4d",
      "steel": "#4c5263",
      "ash": "#686e80",
      "fog": "#aea5c4",
      "bone": "#d5caf1",
      "accent": "#d0a3e8",
      "accent-core": "#f7c4f5",
      "blood": "#ed5765",
      "jade": "#8dd194",
      "amber": "#eecc90",
      "blossom": "#ffbbf5",
      "blossom-soft": "#ffd2f5",
      "plan": "#85b4f0",
      "build": "#eecc90",
      "seal": "#8dd194",
      "tool": "#7ed4de",
      "file": "#89cebb",
      "judge": "#b0b8f8",
      "fail": "#ed5765",
      "think": "#686e80",
      "select": "#4b3b56"
    },
    "asa": {
      "void": "#353648",
      "obsidian": "#2e2e40",
      "charcoal": "#4a4b5d",
      "steel": "#5b5c6d",
      "ash": "#717385",
      "fog": "#b4a3c1",
      "bone": "#d6c1e6",
      "accent": "#d39bd4",
      "accent-core": "#f8bce3",
      "blood": "#f55f62",
      "jade": "#83cb91",
      "amber": "#e6c689",
      "blossom": "#ffbbf5",
      "blossom-soft": "#ffd2f5",
      "plan": "#85ade7",
      "build": "#e6c689",
      "seal": "#83cb91",
      "tool": "#7ed4de",
      "file": "#89cebb",
      "judge": "#bdb4f4",
      "fail": "#f55f62",
      "think": "#717385",
      "select": "#5d4b63"
    },
    "hiru": {
      "void": "#e5edff",
      "obsidian": "#dbe3f5",
      "charcoal": "#c7cedf",
      "steel": "#b4baca",
      "ash": "#9298a6",
      "fog": "#555768",
      "bone": "#3a3c4c",
      "accent": "#67437d",
      "accent-core": "#8d5e8f",
      "blood": "#ad1034",
      "jade": "#21652d",
      "amber": "#85652b",
      "blossom": "#d88ec7",
      "blossom-soft": "#dfabcd",
      "plan": "#3c5aa1",
      "build": "#85652b",
      "seal": "#21652d",
      "tool": "#02717a",
      "file": "#256b5b",
      "judge": "#5c649c",
      "fail": "#ad1034",
      "think": "#9298a6",
      "select": "#ecdff3"
    }
  },
  "spacing": [4, 8, 12, 16, 24, 32, 48, 64],
  "radius": [0, 2, 4, 8, 12],
  "typography": {
    "display": "Geist Pixel Square",
    "body": "Geist",
    "label": "Geist Mono",
    "kanjiFallback": "DotGothic16"
  },
  "motion": {
    "ambient": "6s-12s",
    "feedback": "120ms-180ms",
    "theme": "<=200ms"
  }
}
```
