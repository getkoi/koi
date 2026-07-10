<!-- SEED: direction locked from a reference image + mugen's existing brand tokens. Re-run /impeccable document once the landing page has real CSS to capture the final tokens and generate the .impeccable/design.json sidecar (components, tonal ramps, motion tokens). -->
---
name: mugen
description: A dual-hour Japanese pixel-art world — The Sentinel — for a verification-obsessed engineering framework. Ember night and Iris day share one guardian; heat is the scarce light.
colors:
  heat-ember: "#FF5C46"
  heat-ember-core: "#FF9A7E"
  heat-iris: "#7B5CFF"
  heat-iris-core: "#A894FF"
  blood-lacquer: "#A6332A"
  void: "#0E0F12"
  obsidian: "#16181C"
  charcoal: "#26282D"
  steel: "#3D4046"
  ash: "#5A5D64"
  fog: "#A3A9B2"
  bone: "#ECEAE4"
  day-void: "#F4F3F8"
  day-obsidian: "#EBEAF1"
  day-charcoal: "#E0DEE8"
  day-steel: "#C4C1CE"
  day-ash: "#7A7785"
  day-fog: "#5C5968"
  day-bone: "#1A1820"
  jade: "#4FD6A6"
  amber: "#E9B44C"
typography:
  display:
    fontFamily: "DotGothic16, 'Silkscreen', monospace"
    fontSize: "clamp(2.2rem, 6vw, 4.5rem)"
    fontWeight: 400
    lineHeight: 1.05
    letterSpacing: "normal"
  headline:
    fontFamily: "Zen Kaku Gothic New, ui-sans-serif, system-ui, sans-serif"
    fontSize: "clamp(1.5rem, 3vw, 2.25rem)"
    fontWeight: 700
    lineHeight: 1.15
    letterSpacing: "-0.02em"
  body:
    fontFamily: "Zen Kaku Gothic New, ui-sans-serif, system-ui, sans-serif"
    fontSize: "1.0625rem"
    fontWeight: 400
    lineHeight: 1.7
    letterSpacing: "-0.01em"
  label:
    fontFamily: "'JetBrains Mono', ui-monospace, 'SF Mono', Menlo, monospace"
    fontSize: "0.8125rem"
    fontWeight: 500
    lineHeight: 1.5
    letterSpacing: "0.02em"
---

# Design System: mugen

## 1. Overview

**Creative North Star: "The Sentinel"**

mugen is rendered as a hand-crafted Japanese pixel-art world — the domain of a masked iron
guardian whose eyes never stop watching. The guardian is the gate: it verifies relentlessly and
trusts nothing it hasn't weighed itself. This is the visual argument for the product's thesis —
*never trust the self-report; verify on disk.*

The Sentinel has **two hours** of the same temple:

- **Ember (night)** — near-black lacquered armor, blood-red lacing, and a single warm ember as the
  one light. Menacing but disciplined; the stillness of a warrior standing watch.
- **Iris (day)** — the same courtyard under cool noon stone; the guardian's eyes shift to cool
  violet. Warmth lives in ink and craft details, not in a cream canvas. Exact same armor, different sky.

**Heat** is the scarce emissive role — the one thing permitted to glow. **Ember** and **iris** are
the two faces of heat (night orange / day violet). CSS tokens are theme-agnostic (`--heat`,
`--heat-core`, …); the hour maps the face.

The craft bar is a lovingly-made modern pixel game (Sea of Stars' painterly lighting on a quieter
palette). Every element is placed by hand, on a pixel grid, with intent — because a surface this
meticulous implies a tool built with the same discipline. Density is deliberate and unhurried —
one idea per fold. Depth comes from *light, not shadow*: flat pixel planes stacked by tone, with an
emissive heat glow where the eyes / torch / CTA live. Motion is ambient (eye-flicker, wind-blown
cherry blossoms) with crisp interaction feedback. Social / OG art stays night Ember; the dual theme
is a reading preference. The TUI follows the same Ember / Iris hours (cockpit + intro sentinel),
with best-effort terminal detect and an explicit `--theme` / `YOKAI_THEME` override.

This system rejects generic SaaS templates, AI-generated slop, enterprise stock imagery, cutesy
startup blobs, motion-for-its-own-sake, cream/sand body backgrounds, and purple-on-white SaaS
accents. Within pixel art: no retro-8-bit kitsch, NES clip-art, or crypto-NFT gloss.

**Key Characteristics:**
- One guardian, two hours: Ember night / Iris day; heat is the scarce light.
- Emissive depth, not drop-shadows: surfaces are flat; only heat glows.
- Pixel display type + a fully legible sans body — atmosphere up top, WCAG-AA clarity in the prose.
- Ambient life (eye-flicker, cherry blossoms), snappy interaction, zero scroll-jacking.
- One idea per fold; nothing on the page that isn't doing work.

## 2. Colors

### Heat (primary — the one light)

Theme-agnostic role tokens: `--heat`, `--heat-core`, `--heat-soft`, `--heat-line`. Only heat glows.

- **Ember** (`#FF5C46`) / **Ember Core** (`#FF9A7E`): Night face — guardian eyes, torchlight, CTA.
  Scarcity is the point (≤8% of any fold).
- **Iris** (`#7B5CFF`, ~OKLCH hue 295) / **Iris Core** (`#A894FF`): Day face — same role, cool violet.
  Not generic startup purple; mythic day-fire.

### Secondary
- **Blood Lacquer** (`#A6332A`): Armor lacing and structural crimson. Same in both hours — not
  emissive. Never body text.

### Neutrals — night (Ember hour)
- **Void** (`#0E0F12`): Page base.
- **Obsidian** (`#16181C`): Large panels.
- **Charcoal** (`#26282D`): Raised surfaces / scene field.
- **Steel** (`#3D4046`): Borders, inactive strokes.
- **Ash** (`#5A5D64`): Disabled / decorative-only. **Never** body copy.
- **Fog** (`#A3A9B2`): Secondary text (≥4.5:1 on Void/Obsidian).
- **Bone** (`#ECEAE4`): Primary ink on dark.

### Neutrals — day (Iris hour)

Cool stone courtyard — near-white tinted slightly toward iris (or true neutral). **Not** cream/sand/
parchment. Warmth lives in ink and craft, not the body bg. Same token *names* remap under
`[data-theme="light"]`:

- **Void** → cool near-white page base (`#F4F3F8`)
- **Obsidian** → pale stone panels (`#EBEAF1`)
- **Charcoal** → raised day surfaces (`#E0DEE8`)
- **Steel** → day borders (`#C4C1CE`)
- **Ash** → muted labels (`#7A7785`)
- **Fog** → secondary text on light (`#5C5968`, ≥4.5:1)
- **Bone** → warm-leaning near-black ink (`#1A1820`)

### Tertiary (semantic only)
- **Jade** (`#4FD6A6`): Verified / gate-green — mechanics only.
- **Amber** (`#E9B44C`): Gated / caution — mechanics only.

### Named Rules
**The One Fire Rule.** Only *heat* glows, and heat is rare. `--heat` (with `--heat-core` center)
should cover ≤8% of any fold. Everything else is flat and matte. If more than one thing glows, the
fire has stopped meaning anything.

**The Status-Only Rule.** `jade` and `amber` are forbidden as decorative or brand colors. They appear
*only* when the page literally represents junji's mechanics. Elsewhere, heat is `--heat` /
`blood-lacquer` and calm is neutral.

**The Cool-Day Rule.** Iris hour never uses a cream/sand/beige body background. Canvas stays cool
stone; warmth is ink, lacquer, and blossom — not parchment SaaS.

## 3. Typography

**Display Font:** DotGothic16 (Japanese bitmap/pixel face; renders kana + kanji like 順次 natively),
fallback Silkscreen → monospace.
**Body / Headline Font:** Zen Kaku Gothic New (Japanese humanist gothic — legible, warm, distinctive;
with `ui-sans-serif, system-ui` fallback).
**Label / Mono Font:** JetBrains Mono (with `ui-monospace, 'SF Mono', Menlo` fallback).

**Character:** A pixel display face carries the game-world identity and the Japanese lineage up top;
a Japanese humanist gothic carries the argument in the body — legible enough to be invisible, but
Japanese-rooted so the identity holds even in running prose; monospace marks the genuine technical
texture (commands, file names, the `.junji/` folder) — legitimate here because this really is a
developer tool, never mono-as-costume. The contrast between the hard, blocky pixel display and the
soft humanist body *is* the pairing; all three families are Japanese-rooted, and none are the
overused Inter/Geist/Grotesk defaults. Do not add a fourth family.

### Hierarchy
- **Display** (DotGothic16 400, `clamp(2.2rem, 6vw, 4.5rem)`, line-height 1.05): Hero headline, the
  wordmark `mugen` (順次 is method-only, for junji), section-opening statements. Pixel-native — keep letter-spacing at `normal`
  or positive; never tighten (pixel glyphs touch and smear when tracked in).
- **Headline** (Zen Kaku Gothic New 700, `clamp(1.5rem, 3vw, 2.25rem)`, 1.15, -0.02em): Section headings below the hero.
- **Title** (Zen Kaku Gothic New 700, ~1.125rem, 1.3): Card titles, sub-section labels, feature names.
- **Body** (Zen Kaku Gothic New 400, 1.0625rem / 17px, 1.7, -0.01em): All prose. Cap measure at 65–75ch.
- **Label** (JetBrains Mono 500, 0.8125rem, 1.5, +0.02em): Kickers, command snippets, file names,
  verb names (`begin`, `plan`, `next`), pipeline metadata.

### Named Rules
**The Legible-Body Rule.** Pixel type is display-only. Body copy is *always* the humanist sans (Zen
Kaku Gothic New) at ≥16px — never a bitmap face at reading size, no matter how on-theme. Atmosphere
lives in the pixel display; clarity lives in the paragraph.

**The Kanji-as-Signature Rule.** Product wordmark is `mugen`. 順次 (junji, the method) and mythic glyphs (天 for tengu) are rendered in the pixel
display face as brand punctuation — sparingly, as a mark, never as decoration sprinkled through a section.

## 4. Elevation

Depth is **light, not shadow.** This is a flat pixel world: surfaces stack by tone (Void → Obsidian →
Charcoal → Steel), the way a sprite scene reads by color plane rather than by cast shadow. Traditional
soft drop-shadows are avoided — they break the pixel illusion and read as generic-web. Instead, the
sense of depth and focus comes from *emission*: the heat glow blooms outward from heat sources, and
the eye follows the light.

### Glow Vocabulary
- **Heat Bloom** (`--glow-heat`): The signature. Around the guardian's eyes, a lit torch, the primary
  CTA on hover, a "live" element. The only glow permitted, and only on heat elements. Derives from
  the current hour's `--heat` so Ember and Iris both bloom correctly.
- **Tonal Lift** (no shadow — a one-step-lighter background): How raised surfaces (cards, the sticky
  header) separate from the page. Charcoal on Obsidian, Steel border. Depth by value, not by blur.

### Named Rules
**The No-Soft-Shadow Rule.** Flat by default. Forbidden: diffuse gray drop-shadows under cards to fake
lift. Surfaces separate by tone and a 1px `steel` border. The *only* shadow-like effect in the system
is the Heat Bloom, and it is light, not shade.

## 5. Components

Canonical primitives: heat-glow primary buttons (`.btn-heat`), flat charcoal cards with 1px steel
borders, monospace verb chips, pixel-scene hero with The Sentinel (inlined SVG so eyes follow
`--heat`), theme toggle in the header, ambient flicker. Docs and tengu share the same tokens.

## 6. Do's and Don'ts

### Do:
- **Do** treat **heat** as the only glow (The One Fire Rule, ≤8% of a fold) — ember at night, iris by day.
- **Do** keep Iris hour on a cool near-white canvas; put warmth in ink and craft, never cream body bg.
- **Do** render display type and the product wordmark `mugen` in the pixel face (DotGothic16); reserve 順次 for method contexts; keep **all body
  copy in Zen Kaku Gothic New at ≥16px** with ≥4.5:1 contrast in both hours.
- **Do** convey depth with tonal layering + the Heat Bloom, never with soft gray drop-shadows.
- **Do** align art to a consistent pixel grid; scale sprites by integer factors with
  `image-rendering: pixelate`.
- **Do** keep motion ambient and characterful with a `prefers-reduced-motion: reduce` fallback.
- **Do** reserve **jade**/**amber** exclusively for depicting the method's real mechanics.
- **Do** demonstrate the mechanics instead of headlining the word "trustworthy."
- **Do** respect `prefers-color-scheme`, persist an explicit toggle, and avoid FOUC.

### Don't:
- **Don't** build a generic SaaS landing page — no gradient hero, no three identical feature cards, no
  big hero-metric numbers, no tiny tracked uppercase eyebrow above every section.
- **Don't** ship AI-generated slop, enterprise-corporate stock photos, "trusted by" logo rows, or
  cutesy startup blobs/mascots/emoji.
- **Don't** use cream/sand/beige as the light body background, or generic purple-on-white SaaS accents.
- **Don't** over-animate: no scroll-jacking, no parallax spectacle, no single fade-in reflex on every
  section.
- **Don't** use retro-8-bit kitsch, NES clip-art, or crypto-"pixel"-NFT gloss.
- **Don't** set body text in a pixel/bitmap face, tighten letter-spacing on pixel glyphs, or upscale
  pixel art by non-integer factors.
- **Don't** add soft gray drop-shadows, glassmorphism, gradient text, or colored side-stripes.
- **Don't** let more than one element glow at once, or use heat as a large fill — its rarity is the point.
