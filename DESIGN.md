# Design

The canonical design system for Koi's web surfaces lives with the site:
**[`site/DESIGN.md`](site/DESIGN.md)**. Read it before
changing anything visual on the site or drawing a diagram for the docs. This file is a summary
for people working in this repository, plus the terminal palette that the `yokai` binary owns.

The earlier pixel design system (Geist Pixel display type, the site's two pastel hours, a sakura accent,
glow, and an Astryx theme inside the site) is retired. Do not bring back its tokens, names or rules.

## The site theme in brief

- **A printed handbook.** Paper and ink, no hue. Hierarchy comes from size, weight, the switch
  between a serif for reading and a sans for interface, and one inverse block (`--solid`).
- **Tokens.** Ten greys on `:root`, each written with `light-dark()`, so the operating system's
  colour scheme picks light or dark. Page `#fafafa` / `#181818`, ink `#1b1b1b` / `#eeeeec`,
  secondary text `#545454` / `#c3c3c3`. Text tokens pass WCAG AA in both schemes; control edges use
  `--control`, which clears 3:1.
- **Type.** Work Sans for interface and headings, Spectral for reading, Source Code Pro for code
  and labels. Geist Pixel Square appears only in the `koi` wordmark and the landing's `.koi/`
  heading.
- **Shape.** Square surfaces, 1px rules, one radius (`--corner: 0.3rem`) for popups and figure
  boxes. No shadows, glows or gradients.
- **Imagery.** Monochrome Japanese ink prints (the koi, the verb cards, the story plates). Photos
  are greyscaled. Short grey terminal recordings of real runs show the tools at work; they loop
  only in view, beside a Pause button (`site/DESIGN.md` › Media).
- **Motion.** Feedback in 120 to 180 ms with one easing curve. The landing's koi pond is the only
  ambient motion; it stops under `prefers-reduced-motion` or Save-Data. It has no controls and ignores clicks and touches.
- **Diagrams.** Hand-written inline SVG in the docs Markdown, styled by the site's `.diagram` and
  `.dg-*` classes so they follow the theme. One copy per language, with `role="img"`, a `title`,
  a `desc` and a visible `figcaption`. The site's content check enforces the rules.

Accessibility bar for every surface: WCAG 2.1 AA, full keyboard use with a visible focus ring, and
a `prefers-reduced-motion` fallback for every animation.

## Terminal (yokai TUI)

The cockpit cannot load fonts or read CSS, so it keeps its own palette in
[`crates/yokai/src/tui.rs`](crates/yokai/src/tui.rs) (`Theme`, `THEMES`).

- **`terminal`** is the default. It uses the emulator's 16 ANSI slots, so the cockpit matches the
  user's terminal theme. The Kitsune drawing keeps its own RGB.
- **`yoru`** (dark) and **`hiru`** (light) are optional RGB palettes, chosen with `--theme`,
  `YOKAI_THEME`, or the `[t]` key (`terminal → yoru → hiru`). `yoi` and `asa` are aliases for
  `yoru`. The choice is a launch preference and is never written to `yokai.yml`.
- Role colours (plan, build, seal, turn, tool, file, judge) and states (pass, fail, run, halt)
  must stay distinct by more than colour: every state also has a word or a glyph.
- Marks: **The Sentinel** ([`mascot.rs`](crates/yokai/src/mascot.rs)) and **The Kitsune**
  ([`kitsune.rs`](crates/yokai/src/kitsune.rs)) are half-block pixel drawings transcribed from the
  SVGs in the site's `public/` folder. Their palette constants are the source of truth for those
  drawings.

`koi setup`, `koi update` and the bare `koi` status panel draw with the look in [`crates/koi/src/ui.rs`](crates/koi/src/ui.rs)
(framework ADR-0016/0017/0018): ANSI slots only, the two koi of the site's pond in braille dots, `NO_COLOR`
for no colour and `KOI_REDUCED_MOTION` for no animation.

Decisions about the terminal palette are ADRs in [`crates/yokai/docs/adr/`](crates/yokai/docs/adr/)
(see 0042 and 0052). Decisions about the site theme belong in `site/`.
