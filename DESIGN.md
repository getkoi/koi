<!-- SEED: direction locked from a reference image + junji's existing brand tokens. Re-run /impeccable document once the landing page has real CSS to capture the final tokens and generate the .impeccable/design.json sidecar (components, tonal ramps, motion tokens). -->
---
name: junji
description: A dark, hand-crafted Japanese pixel-art world for a verification-obsessed engineering framework.
colors:
  ember: "#FF5C46"
  ember-core: "#FF9A7E"
  blood-lacquer: "#A6332A"
  void: "#0E0F12"
  obsidian: "#16181C"
  charcoal: "#26282D"
  steel: "#3D4046"
  ash: "#5A5D64"
  fog: "#A3A9B2"
  bone: "#ECEAE4"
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

# Design System: junji

## 1. Overview

**Creative North Star: "The Ember Sentinel"**

junji is rendered as a dark, hand-crafted Japanese pixel-art world — the domain of a masked iron
guardian whose ember eyes never stop watching. It is night in a stone temple: near-black lacquered
armor, blood-red lacing, and a single source of heat — the ember glow of a sentinel that verifies
relentlessly and trusts nothing it hasn't weighed itself. The mood is menacing but disciplined:
not a game *about* combat, but the stillness of a warrior standing watch. This is the visual argument
for the product's thesis — *never trust the self-report; verify on disk.* The guardian is the gate.

The craft bar is a lovingly-made modern pixel game (Sea of Stars' painterly lighting on a darker,
quieter palette). Every element is placed by hand, on a pixel grid, with intent — because a surface
this meticulous implies a tool built with the same discipline. The medium is the message: this is the
opposite of a templated SaaS page. Density is deliberate and unhurried — one idea per fold, a long
composed scroll, the way junji runs one phase to completion and then stops. Depth comes from *light,
not shadow*: flat pixel planes stacked by tone, with an emissive ember glow where heat lives (the
eyes, a torch, a gate going green). Motion is ambient and alive but never flashy — the guardian's eyes
flickering while pixel cherry blossoms drift past on the wind (transience passing an enduring sentinel:
the disposable window, the forever folder) — with crisp, near-instant feedback on interaction.

This system explicitly rejects the generic SaaS template (gradient hero, three feature cards, big
metric numbers), AI-generated slop, enterprise-corporate stock imagery, cutesy startup blobs and
mascots, and motion-for-its-own-sake. Within pixel art, it rejects retro-8-bit kitsch, NES clip-art,
and crypto-"pixel"-NFT gloss. This is atmospheric, crafted pixel art in service of engineering rigor.

**Key Characteristics:**
- A masked-guardian pixel world: near-black lacquered steel, blood-red lacquer, one ember light source.
- Emissive depth, not drop-shadows: surfaces are flat; only heat (ember/torch) glows.
- Pixel display type + a fully legible sans body — atmosphere up top, WCAG-AA clarity in the prose.
- Ambient life (eye-flicker, wind-blown cherry blossoms), snappy interaction, zero scroll-jacking.
- One idea per fold; nothing on the page that isn't doing work.

## 2. Colors

A near-black nocturne carried almost entirely by lacquered-steel neutrals, with a single warm ember
as the only true light and a deep blood-red for structural heat. Cool jade and amber appear *only* as
literal status signals when the page depicts junji's own mechanics (a gate going green, a gated phase).

### Primary
- **Ember** (`#FF5C46`): The one light source — the guardian's glowing eyes, torchlight, hover/active
  heat, the primary call-to-action. It is the only element permitted to *glow* (see Elevation). Rare
  by design; its scarcity is what makes it read as fire. This is junji's existing brand accent, carried
  forward unchanged.
- **Ember Core** (`#FF9A7E`): The hot center of a glow — used only inside a bloom (the brightest 1–2px
  of an eye or torch, the top edge of an ember button on hover). Never a fill color on its own.

### Secondary
- **Blood Lacquer** (`#A6332A`): Deep crimson of the armor's lacing and chest stripes. Structural, not
  emissive — used for danger/heat accents, decorative pixel detailing, and secondary emphasis that
  should feel hot but not *lit*. Never used for body text.

### Neutral
- **Void** (`#0E0F12`): The deepest background — the night behind everything. Page base.
- **Obsidian** (`#16181C`): Base surface one step off the void; large panels and sections.
- **Charcoal** (`#26282D`): Raised surfaces, the pixel "scene field" / grid ground, card interiors.
- **Steel** (`#3D4046`): Borders, dividers, armor mid-tone, inactive strokes.
- **Ash** (`#5A5D64`): Disabled text, faint edges, decorative-only labels. **Never** body copy.
- **Fog** (`#A3A9B2`): Secondary and supporting text on dark surfaces (≥4.5:1 on Void/Obsidian).
- **Bone** (`#ECEAE4`): Primary text / ink — a warm off-white. Headlines and body on dark surfaces.

### Tertiary (semantic only)
- **Jade** (`#4FD6A6`): Verified / gate-green — used *only* to depict a passing gate or a done phase.
- **Amber** (`#E9B44C`): Gated / caution — used *only* to depict a 🔒 gated phase or a warning state.

### Named Rules
**The One Fire Rule.** Only *heat* glows, and heat is rare. `ember` (with an `ember-core` center) is the
single emissive color and should cover ≤8% of any fold. Everything else — armor, stone, night — is flat
and matte. If more than one thing on screen is glowing, the fire has stopped meaning anything.

**The Status-Only Rule.** `jade` and `amber` are forbidden as decorative or brand colors. They appear
*only* when the page literally represents junji's mechanics (a green gate, a gated phase). Elsewhere,
heat is `ember`/`blood-lacquer` and calm is neutral. Never a jade button, never an amber heading.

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
  wordmark `junji` / 順次, section-opening statements. Pixel-native — keep letter-spacing at `normal`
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

**The Kanji-as-Signature Rule.** 順次 (junji) and mythic glyphs (☥ for anubis) are rendered in the pixel
display face as brand punctuation — sparingly, as a mark, never as decoration sprinkled through a section.

## 4. Elevation

Depth is **light, not shadow.** This is a flat pixel world: surfaces stack by tone (Void → Obsidian →
Charcoal → Steel), the way a sprite scene reads by color plane rather than by cast shadow. Traditional
soft drop-shadows are avoided — they break the pixel illusion and read as generic-web. Instead, the
sense of depth and focus comes from *emission*: the ember glow blooms outward from heat sources, and
the eye follows the light.

### Glow Vocabulary
- **Ember Bloom** (`box-shadow: 0 0 0 1px rgba(255,92,70,.35), 0 0 34px -6px rgba(255,92,70,.55)`):
  The signature. Around the guardian's eyes, a lit torch, the primary CTA on hover, a "live" element.
  This is the only glow permitted, and only on `ember` elements. (Carried from junji's existing `--glow`.)
- **Tonal Lift** (no shadow — a one-step-lighter background): How raised surfaces (cards, the sticky
  header) separate from the page. Charcoal on Obsidian, Steel border. Depth by value, not by blur.

### Named Rules
**The No-Soft-Shadow Rule.** Flat by default. Forbidden: diffuse gray drop-shadows under cards to fake
lift. Surfaces separate by tone and a 1px `steel` border. The *only* shadow-like effect in the system
is the Ember Bloom, and it is light, not shade.

## 5. Components

*Seed — no components are built yet. Canonical primitives (hero CTA, verb/pipeline chips, the phase-tree
"working-folder" panel, cards, the pixel-scene hero) will be defined and their real tokens + drop-in
HTML/CSS captured on the scan-mode re-run once the landing page exists. Until then, synthesize from the
tokens and rules above: ember-glow primary buttons, flat charcoal cards with 1px steel borders, monospace
verb chips, pixel-scene hero with the Ember Sentinel and ambient flicker.*

## 6. Do's and Don'ts

### Do:
- **Do** keep the world near-black and matte; let a single **ember** (`#FF5C46`) be the only thing that
  glows (The One Fire Rule, ≤8% of a fold).
- **Do** render display type and the wordmark 順次 in the pixel face (DotGothic16), and keep **all body
  copy in Zen Kaku Gothic New at ≥16px** with ≥4.5:1 contrast (Bone/Fog on Void/Obsidian).
- **Do** convey depth with tonal layering + the Ember Bloom, never with soft gray drop-shadows.
- **Do** align art to a consistent pixel grid; scale sprites by integer factors (2×, 3×, 4×) with
  `image-rendering: pixelate` so pixels stay crisp, never blurred.
- **Do** keep motion ambient and characterful (eye-flicker, wind-blown pixel cherry blossoms) with snappy,
  near-instant interaction feedback — and ship a `prefers-reduced-motion: reduce` fallback that hides or
  freezes ambient loops to a steady state.
- **Do** reserve **jade**/**amber** exclusively for depicting junji's real mechanics (gate green / gated).
- **Do** demonstrate the mechanics (the `.junji/` folder filling, a gate turning green) instead of
  headlining the word "trustworthy."

### Don't:
- **Don't** build a generic SaaS landing page — no gradient hero, no three identical feature cards, no
  big hero-metric numbers, no tiny tracked uppercase eyebrow above every section.
- **Don't** ship AI-generated slop, enterprise-corporate stock photos of people, buzzword walls or
  "trusted by" logo rows, or cutesy startup blobs/mascots/emoji.
- **Don't** over-animate: no scroll-jacking, no parallax spectacle, no single fade-in reflex on every
  section. Motion serves atmosphere, not attention-grabbing.
- **Don't** use retro-8-bit kitsch, NES clip-art, or crypto-"pixel"-NFT gloss — the bar is crafted,
  atmospheric modern pixel art.
- **Don't** set body text in a pixel/bitmap face, tighten letter-spacing on pixel glyphs, or upscale
  pixel art by non-integer factors (it smears).
- **Don't** add soft gray drop-shadows, glassmorphism, gradient text, or `border-left`/`border-right`
  colored side-stripes.
- **Don't** let more than one element glow at once, or use **ember** as a large fill — its rarity is the point.
