# Design

This is the design system of the Koi site. It describes what `src/site.css`, `src/ui/pond.css`
and the page templates implement today. When this file and the code disagree, fix one of them in
the same change. It replaces the earlier pixel system (pastel hours, a sakura accent, glow),
which no longer exists anywhere in the site.

Read [PRODUCT.md](PRODUCT.md) first for who the site is for. This file covers how it looks.

## 1. The idea

A printed engineering handbook that happens to be a website. Paper and ink, no hue. Square
edges, hairline rules, one weight of border, and type doing the work that colour usually does.
The only images are monochrome Japanese ink prints (the koi, the verb cards, the story plates)
and monochrome usage recordings of the real terminal (section 10).
The page must read as a serious tool's manual: the reader came to learn how to carry a change
across agent sessions, and every element either helps that or leaves.

Three rules decide most questions:

1. **Monochrome.** Every colour is a grey from the token list below. Hierarchy comes from size,
   weight, the serif/sans switch and the `--solid` inverse block, never from an accent hue.
2. **Lines, not shadows.** Separation is a 1px rule (`--line`, `--frame`) or a `--wash` panel.
   There are no drop shadows, glows or gradients in the chrome.
3. **Still by default.** Motion is feedback (120 to 180 ms) and one ambient scene on the landing
   (the koi pond), which stops under reduced motion or Save-Data.

## 2. Colour tokens

All colours are CSS custom properties on `:root`, each written with `light-dark()` so one
declaration covers both schemes. `color-scheme: light dark` lets the operating system choose;
there is no manual toggle. Never write a raw hex in a component. The only exceptions in the code
are the verb cards' paper (`#f4f0e7` ink `#312d28`, a physical card that stays the same in both
schemes) and the dev-only stress fixture.

| Token | Light | Dark | Use | Contrast on `--page` (L / D) |
|---|---|---|---|---|
| `--page` | `#fafafa` | `#181818` | Page ground, boxes inside panels | n/a |
| `--wash` | `#f0f0f0` | `#232323` | Panels: code blocks, figures, notes, table heads | n/a |
| `--soft` | `#e5e5e5` | `#353535` | Quiet fills (pressed rows, tracks) | n/a |
| `--ink` | `#1b1b1b` | `#eeeeec` | Body text, headings, focus ring | 16.5 / 15.3 |
| `--secondary` | `#545454` | `#c3c3c3` | Leads, descriptions, notes | 7.3 / 10.1 |
| `--control` | `#80807c` | `#84847f` | Borders of inputs and outline buttons, diagram lines | 3.8 / 4.7 |
| `--frame` | `#a3a39f` | `#4a4a47` | Section rules, panel borders, box outlines | 2.4 / 2.0 |
| `--line` | `#c8c8c6` | `#41413f` | Hairlines between list rows, table cells | 1.6 / 1.7 |
| `--solid` | `#202020` | `#e8e8e8` | Inverse blocks: primary button, active tab, code bar, seal | 15.6 / 14.5 |
| `--reverse` | `#ffffff` | `#181818` | Text on `--solid` | 16.3 / 14.5 on `--solid` |

Rules:

- Text uses `--ink` or `--secondary` only. Both pass AA on `--page` and `--wash` in both schemes.
- Anything a reader must see to operate (an input edge, an outline button, an arrow in a diagram)
  uses `--control`, which clears the 3:1 non-text bar. `--frame` and `--line` are decoration.
- Translucent chrome (the top bar's blur, the pond's reading veil) falls back to an opaque
  `--page` under `prefers-reduced-transparency`, `prefers-contrast: more` and forced colours.
- Nothing over the pond uses `backdrop-filter`: the panes are a flat 90% veil and the top bar
  is opaque on the landing. A blurred backdrop is rendered again on every frame a koi moves
  behind it, and the koi swim under every pane; it cost the pond its frame rate. For the same
  reason the dark scheme dims the drawn koi in its shader, not with a CSS filter.
- Images are grey in their files, not through a CSS filter (WebKit re-applies a filter every
  time the image repaints, which slows scrolling). The story plates in `public/blog/` are baked
  with the old `grayscale(1) contrast(0.89)`; the yoru pixel art keeps its colour sources for
  the TUI and README, and the page shows the `*-grey.svg` copies from `scripts/grey-svg.ts`.
  The ink prints (koi, verb cards) are shown as drawn. Add a new raster grey, or it shows in
  colour. The author photo is the one filtered image (`saturate(0.36)`); third-party logos
  (`.vtex`) keep their own ink.
- Raster art ships in sized copies with a blurred placeholder behind it, never a skeleton or a
  shimmer: the verb cards at 160, 320 and 640 px and the story plates at 480 px, with
  `srcset`/`sizes` from `src/lib/images.ts`. After changing a card or a story image, run
  `npm i --no-save sharp@0.35.4` and `pnpm tsx scripts/image-variants.ts`; `scripts/images.test.ts`
  fails while a copy or placeholder is missing.
- Usage recordings are encoded grey and take no filter in light mode; in dark mode they are
  inverted (section 10).

## 3. Type

| Role | Family | Where |
|---|---|---|
| Interface and headings | Work Sans (variable, `--sans`) | Nav, buttons, headings, lists, figures |
| Reading | Spectral 400/600 + 400 italic (`--serif`) | `.prose` paragraphs, list items, quotes |
| Code and labels | Source Code Pro (variable, `--mono`) | Code, file names, step numbers, `.topic-group` |
| Display | Geist Pixel Square | The `koi` wordmark and the landing's `.koi/` heading only |
| Seal | Hiragino Mincho / Yu Mincho | The 鯉 seal beside the wordmark |

Sizes are fluid tokens: `--reading-size` (18 to 21px) for prose, `--index-size` (15 to 17px) for
lists, tables and figures, `--code-size` (14.4 to 16.3px) for code. Headings use weight 580,
`line-height: 1.12` and tight tracking (`-0.046em`, `-0.052em` on h2). The base line height is
1.55; prose is 1.6. The landing's section titles are display size (`clamp(2.1rem, 4.6vw, 4rem)`,
`line-height: 1.04`, balanced wrapping). `overflow-wrap: anywhere` is on headings, paragraphs and code so long paths
and Portuguese compounds never push the layout sideways.

Do not set body copy in Geist Pixel or in mono. Do not add a fifth family.

## 4. Space and layout

- **Shell.** `--shell-width: 96rem` for the top bar and the handbook grid; `.wrap` is 77rem for
  landing sections; `.reader` uses `--measure` (43 to 51rem) for reading.
- **Gutter.** `--gutter: clamp(16px, 4.8vw, 72px)` on both sides. Left and right edges are always
  equal.
- **Handbook.** A left rail (`--rail-width`, 13 to 16rem), the article, and on wide screens
  (74rem and up) an on-page contents column. Under 55rem the rail collapses into a disclosure.
- **Top bar.** One sticky bar, `--topbar-height: 4.2rem`, with `scroll-padding` so anchors land
  below it.
- **Breakpoints in use:** 23, 39, 40, 42, 49, 55 and 74rem. Prefer intrinsic layouts (`flex-wrap`
  with `flex-basis`, `minmax(0, 1fr)`) over adding a new breakpoint.
- **Vertical rhythm.** Sections use `clamp()` padding (for example `clamp(2.6rem, 5vw, 4.6rem)`).
  Prose blocks share one bottom margin, `1.05rem`; figures take `1.6em` above and below.

## 5. Shape

`--corner: 0.3rem` is the one radius, used on popups, figure boxes and diagram boxes. Most
surfaces (buttons, panels, code blocks, tabs) are square. Borders are always 1px. The verb cards
keep their own printed-card radius (`6% / 4.3%`).

## 6. Components

- **Buttons** (`.action`): 1px border, 2.5rem tall, sans 550. `.primary` is `--solid` with
  `--reverse` text; `.outline` is transparent with a `--control` border. Press scales to 0.98.
  At most two side by side.
- **Text links**: underlined, 1px, offset `0.22em`; hover thickens to 2px. Navigation links show
  the underline only on hover or `aria-current`.
- **Code** (`.copy-box`, `.prose pre`): `--wash` panel, `--frame` border, a `--solid` code bar
  with a Copy button. Inline code takes a `--wash` chip.
- **Notes and quotes**: a 2px `--frame` rule on the inline start over `--wash`.
- **Tables**: wrapped in a focusable `.table-scroll`; cells use `--line`, heads `--wash`.
- **Lists of pages** (`.doc-list`, `.tool-entry`): rows split by `--line` hairlines, no cards.
- **Tabs** (`.tabs`): square segments; the active one inverts to `--solid`.
- **Menus** (Base UI popups): `--page` with a `--frame` border; the highlighted row inverts.
- **Phone menu** (Base UI drawer, `src/ui/NavDrawer.tsx`): below 42rem the top bar's menu is a
  sheet of `--page` that rises from the bottom edge under a `--frame` rule and a small handle,
  over a dimmed page. Rows are at least 3.25rem tall and divided by `--frame` lines. It closes
  on a swipe down, a tap outside, Escape or a link. The language menu stays a popup.
- **Figures** (`.harvest-figure`, `.architecture-map`): a `--wash` band between two `--line`
  rules, a bold `figcaption` title on top, then steps or boxes. Hand-drawn SVG figures use the
  `.diagram` primitives in section 9. `.harvest-budget` draws relative weights as bars;
  `.harvest-split` pairs two bars per stage (filled for the reader's time, outlined for the
  machine's), each named in text so the fill is never the only cue.
- **Verb cards**: printed cards that flip (440 ms) to show the verb's summary.

## 7. Motion

- Easing tokens: `--ease: cubic-bezier(0.23, 1, 0.32, 1)` for movement, `--ease-fade:
  cubic-bezier(0.4, 0, 0.2, 1)` for fades of ink, light and glass.
- Feedback: popups 150 ms (fade plus a 3px rise), buttons 120 ms, disclosure chevrons 160 ms,
  page entry 180 ms (`reading-enter`, first load only; client navigation swaps in place). The card
  flip is the slowest feedback at 440 ms.
- The cover opening (landing, once per document load, off without scripting or under reduced
  motion): a sheet of `--page` covers everything below the top bar. On it the `.koi/` path is
  typed one character every 90 ms behind a thin block caret, and the headline settles under
  it. Under the sheet the koi start swimming in place, so their start is never seen. Once the
  headline is in (1.9 s at the earliest) and the koi have swum for 1.6 s, the cover opens.
  The ground under the title is a board of large squares (`src/ui/CoverWipe.tsx`), alternately
  `--page` and its opposite, `--ink`; the squares under the title and its lead stay `--page`.
  The dark squares grow in from the title outward (700 ms, 45 ms per cell of distance) and
  keep breathing, each to its own depth and beat, so no two are the same size. To open, every
  square shrinks to nothing over the pond (620 ms, 75 ms later per cell of distance).
  Meanwhile the introduction, the actions, the specimen and the credit settle in about 140 ms
  apart (900 ms each, a 12px rise). If the script never reports, the cover opens by itself at
  6 s. The sheet, the typing and the settling are CSS, so they run while the page hydrates.
  The board and the scroll entrances are the two places the site uses Motion (transform and
  opacity only), loaded on their own; if the board is not there in time, the sheet dissolves
  in square pixels by itself (a stepped CSS mask). The caret stays after the slash and blinks
  every 1.1 s. Arriving again by a link inside the site shows no sheet: the koi swim in from
  outside the screen.
- The koi are a skinned mesh drawn in a worker. Where the browser has WebGPU the worker draws
  through vgpu (`src/ui/koi-skin-gpu.ts`, `koi-mesh.wgsl`; both koi share one device); everywhere
  else it draws the same mesh with WebGL, and where neither works the koi is its illustrated
  film. The engine in use is on the canvas as `data-engine`. vgpu is loaded only inside the
  worker and only where WebGPU exists. The mesh, its pose, the routes and the travel are the
  same on either engine: vgpu replaces only how the mesh is drawn.
- The koi keep to the cove at the top of the landing, from the top bar down to the credit under
  the cover. Their routes alternate meanders through the cove with wide rounds of its shore and
  never mark water below the credit. There the pond ends: `.pond-shore` fades the water into the
  page from about 9rem above the credit and stays `--page` for as far as a turning koi reaches.
- Under the page lies one ink landscape, far fainter than the print and never in its way. The
  cove has its own water (`.pond-bed`: a few ripples and petals under the koi). Below the shore
  come three bands as wide as the screen (`.scene`): the sky and its dragons, the castle with
  the lake and bridge behind the tools, and the cherry trees growing from the footer. The
  drawings live in `public/art/scene/source`; `scripts/scene-ink.ts` turns each into ink with
  alpha, black for the light page and white for the dark one. They replace the old contour
  lines. The engraved water print (`water-ink.webp`, `water-dark.webp`, from the 1320px
  drawing) stays at three pools only, the spring, the ford and the mouth, to tie the page
  together.
- The pointer stirs ink into the cove's water (`src/ui/pond-ink.ts`, `src/ui/ink/*.wgsl`): a
  small fluid solver after the vgpu "Interactive Fluid" example, run in the koi's worker on the
  same WebGPU device. One channel of ink in the page's opposite tone at no more than 30%
  opacity, thinning out in about four seconds. A moving pointer lays it, more the faster it
  moves; each koi's tail leaves a thinner thread and drags the water after it (its place is
  reported every 80 ms while the pond is running and on screen). The solver stops 5.5 s after
  the last stroke, so a pond that is off screen or paused costs nothing. The canvas sits under
  the koi and the print. Browsers without WebGPU get no ink. The koi themselves do not react
  to the pointer and nothing is clickable.
- The landing pond swims only when `prefers-reduced-motion` is not set and Save-Data is off; it
  has no controls. It starts after load and an idle period. The koi stay out of
  sight until they are swimming. Behind the cover opening they start in place; without it they
  swim in from outside the screen, each from the point of its own course where it is still
  beyond the edge: a still that sat on the page and then
  started to move showed the hand-over as a hitch. When a course gives no such entrance (a
  screen taller than the pond), the koi surface in motion over 900 ms instead. The printed stills show at
  once only where the koi will not swim (no scripting, reduced motion, Save-Data). The pond
  rests while it is off screen.
  Inside the pond everything composites normally: the drawings under it are ink with alpha
  (alpha = 1 − grey), which looks like a multiply or screen blend without a blend mode or a
  filter. A phone draws its koi at the screen's own density, up to 3x; a desktop stops at 1.5x,
  where the 960px drawing runs out. The landscape is three short bands rather than one layer as tall as the landing,
  which WebKit would tile several screens deep.
- Usage recordings loop only while in view, always beside a Pause button, and stay on their
  poster under reduced motion or Save-Data (section 10).
- The background never flashes: glass, light and blur change only through opacity over 600 to
  900 ms; paused wakes and rings dissolve in about 600 ms.
- Scroll entrances on the landing only (`src/ui/reveal.ts`, Motion): a block below the fold rises
  28 px and fades in over 900 ms with the strong ease-out when its top edge is 8% into the
  screen; blocks that arrive together enter 80 ms apart, in reading order. Only blocks still off
  screen when the script loads are hidden, so nothing visible blinks; the inline styles are
  removed at the end. A section title inside such a block enters word by word (800 ms each,
  55 ms apart, a 0.45em rise); its words are wrapped only while it waits and plays, with the
  full text as its accessible name. Opacity and transform only. Without script, or under reduced motion, the
  page is simply all there.
- Under `prefers-reduced-motion: reduce`: no page entry, no flip transition, no chevron rotation,
  popups crossfade in 80 ms, and press states stop scaling. Nothing
  stays hidden.

## 8. Accessibility

Target WCAG 2.1 AA.

- Focus: `:focus-visible` draws a 2px dashed `--ink` outline offset 4px. Do not remove it; inside
  `--solid` bars it switches to `currentColor`.
- A skip link is the first tab stop. `main` takes focus after navigation without a ring.
- Every control is at least 44px tall in the top bar; icons are `aria-hidden` next to a text label
  or an `aria-label`.
- Both languages share a stable topic ID, and `<html lang>` is `pt-BR` or `en`.
- Horizontal scroll is only allowed inside a focusable region (`.table-scroll`,
  `.diagram-frame`), never on the page.

## 9. Diagrams

Docs diagrams are hand-written inline SVG inside the Markdown source. There is no diagram
library and no image export: the SVG is text, it uses the same tokens as the page, and it switches
with the colour scheme on its own. A diagram earns its place when the point is how parts connect
(who talks to whom, what reads and what writes, a loop that returns). Steps in a straight line
are better as the `.harvest-path` list figure; a screen is better as a screenshot.

### 9.1 Markup

Content is rendered by `marked`, so a diagram is one raw HTML block. **It must not contain a blank
line**, or Markdown ends the block halfway through. `pnpm run check` enforces this and the rest of
this list (`checkDiagrams` in `scripts/content.ts`).

```html
<figure class="diagram" aria-labelledby="dg-run-caption">
<figcaption id="dg-run-caption">The repository is shared ground</figcaption>
<div class="diagram-frame" tabindex="0" role="region" aria-labelledby="dg-run-caption">
<svg viewBox="0 0 560 240" width="560" height="240" role="img" aria-labelledby="dg-run-title dg-run-desc">
<title id="dg-run-title">Yokai and the coding agent meet in the repository</title>
<desc id="dg-run-desc">One or two sentences that say what the picture shows.</desc>
<defs><marker id="dg-run-head" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path class="dg-head" d="M0 0 8 4 0 8z"/></marker></defs>
<rect class="dg-box" x="0" y="24" width="160" height="48" rx="4"/>
<text class="dg-label" x="80" y="48">Yokai supervisor</text>
<path class="dg-line" d="M164 48h32" marker-end="url(#dg-run-head)"/>
...
</svg>
</div>
</figure>
```

Give each diagram a short slug and prefix every `id` with `dg-<slug>-` so two diagrams on one page
never share an id. The marker is defined once per diagram.

### 9.2 Primitives

| Class | Element | Draws |
|---|---|---|
| `.diagram` | `figure` | The `--wash` band with `--line` rules, like the other figures |
| `.diagram-frame` | `div` | The scroll container for narrow screens |
| `.dg-box` | `rect` | A part: `--page` fill, `--frame` hairline |
| `.dg-box.is-solid` | `rect` | The one thing everything meets at (a repository, a gate): `--solid` fill |
| `.dg-box.is-group` | `rect` | A boundary around parts (a sandbox, a process): dashed `--line`, no fill |
| `.dg-line` | `path` | A connection: `--control`, 1.25 units, round caps and joins |
| `.dg-line.is-dashed` | `path` | An optional or returning path (retry, recovery) |
| `.dg-head` | marker `path` | The arrowhead, filled `--control` |
| `.dg-label` | `text` | A part's name: sans 14, weight 530, `--ink` |
| `.dg-label.is-reverse` | `text` | A label on an `.is-solid` box: `--reverse` |
| `.dg-note` | `text` | What travels on a line: mono 12, `--secondary` |
| `.is-start`, `.is-end` | `text` | Left or right anchored text (labels are centred by default) |

All colour comes from these classes, which read the theme tokens, so the same SVG is correct in
light, dark and forced-colours mode. Never put `fill="#..."` or `stroke="#..."` in a diagram. If a
shape needs a colour no class gives, the diagram is doing too much.

### 9.3 Grid and geometry

- **Canvas.** `viewBox` width is **560** units. Height is a multiple of 8. Set `width` and
  `height` to the same numbers so the box reserves its space before CSS loads.
- **Scale.** The SVG fills the frame (about 500 to 700px in the reader) and never draws narrower
  than `--dg-min` (30rem). Below that the frame scrolls sideways, so labels never shrink under
  12px. A wider diagram may set `style="--dg-min: 36rem"` on the `svg`, but try to redraw it
  narrower first.
- **Unit.** Everything sits on an 8-unit grid: coordinates, widths, gaps.
- **Boxes.** 48 tall, `rx="4"` (the site's `--corner`), at least 32 between neighbours. Size a box
  to the **longer** of its English and Portuguese labels: allow about 8 units per character at
  14px, plus 16 of padding.
- **Lines.** Orthogonal only: horizontal and vertical segments. Start and end lines 4 units off a box edge so the arrowhead does not touch the stroke. Strokes use
  `vector-effect: non-scaling-stroke` through the class, so a hairline stays a hairline at any
  size.
- **Arrows.** One marker, an 8 by 8 filled triangle, `orient="auto-start-reverse"` so the same
  marker serves `marker-start` and `marker-end`. A two-way exchange gets both. Arrows show
  direction of data or control, not decoration: if a line has no direction, leave the heads off.
- **Density.** Up to 8 boxes. More than that is a table or a list.

### 9.4 Labels

- A part is named the way the docs name it (`Yokai supervisor`, `Tori · ACP`), one to three
  words. A note on a line says what moves: `reads files, Git, tests`.
- Labels are centred on their box (`x` at the box centre, `y` at its middle; the class sets
  `dominant-baseline: central`). Notes beside vertical lines are anchored away from the line with
  `.is-start` or `.is-end` and 16 units of space.
- Sentence case, no full stop, no title case. Code names stay in their own case (`.koi/run/`).

### 9.5 Translation

Each language has its own copy of the SVG: the English one in `src/content/docs/**/*.mdx`, the
Portuguese one in the matching `src/content/pt/docs/**/*.md`. Keep the geometry identical and
translate only `figcaption`, `title`, `desc` and the text nodes. Draw the boxes for Portuguese,
which runs about 20 to 30 percent longer; if a Portuguese label still does not fit, shorten both
languages rather than shrinking the type. The check fails when a page has a different number of
diagrams in the two languages.

### 9.6 Accessibility

- The `svg` has `role="img"` and `aria-labelledby` pointing at its `title` and `desc`. The `desc`
  says in words everything the picture says, so a screen-reader user loses nothing.
- The `figcaption` is the diagram's visible title, placed first, like the other figures. It names
  the idea; it does not describe the drawing.
- The frame is focusable (`tabindex="0"`, `role="region"`, labelled by the caption) so keyboard
  users can scroll it when it overflows.
- Meaning never rests on line style alone: a dashed line also gets a note.
- Forced-colours mode maps every primitive to `Canvas` and `CanvasText`.

### 9.7 Motion

Diagrams are still. No pulses, no draw-on animation, no hover effects. If a process needs time to
be understood, draw its steps.

### 9.8 Do and don't

Do:

- Draw the mechanism the paragraph above it explains, and place the figure right after that
  paragraph.
- Use one `.is-solid` box at most, for the thing the parts share.
- Check the page in light, dark, English, Portuguese and at 390px before you commit.

Don't:

- Paste an exported SVG from a drawing tool (hard-coded colours, transforms, fonts).
- Use colour, gradients, shadows, icons or emoji inside a diagram.
- Put a paragraph inside a box. A box gets a name; the prose gets the explanation.
- Draw diagonal or curved connectors.
- Add a caption under the figure that repeats the `figcaption`.

The working example is "The repository is shared ground" in
`src/content/docs/yokai/architecture.mdx` and its Portuguese twin.

## 10. Media

Short terminal recordings show koi, Junji and Yokai at work where a code block cannot: a wizard
stepping through, the cockpit opening on a phase. They are the one exception to "only ink prints",
and they follow the same rules as the rest of the page.

### 10.1 What a recording is

- **A real run.** Every recording comes from a [VHS](https://github.com/charmbracelet/vhs) tape in
  `examples/videos/`, run by `scripts/record-videos.sh` against the demo repository in
  `examples/demo-orders-export/`, under a throwaway `HOME`. Nothing is typed into the output by
  hand. Cut dead time in the tape (`Hide`, `Sleep`) or with a uniform speed-up (`# speed:`), never
  by editing frames. If a step needs a coding agent and none is available, leave the recording
  out rather than staging it.
- **Ink on paper.** The terminal is `#fafafa` with `#1b1b1b` ink and grey ANSI slots
  (`examples/videos/settings.tape`); the cockpit records with its light `hiru` palette, and the
  encoder desaturates every frame. Font: Source Code Pro when installed, else SF Mono or Menlo.
- **Short and small.** 15 to 60 seconds, 1280 × 800 at 24 fps, an H.264 MP4 (listed first:
  hardware-decoded everywhere, Safari included) plus a VP9 WebM and a WebP poster, each file under 1.5 MB. Files live in `public/media/<name>.*`.
- **English, shared.** Commands and output are English in both languages; the caption and the
  description are translated in `src/lib/clips.ts`.

### 10.2 The player

One component, two entry points: `<Clip name="…" />` on its own line in Markdown (replaced by
`scripts/content.ts`) and `<Clip name lang />` from `src/ui/Clip.tsx` in a page. Both render
`clipHtml` from `src/lib/clips.ts`, and `src/ui/clip-player.ts` adds the behaviour.

- `<video muted playsinline loop preload="none" poster>` with MP4 then WebM sources, inside a
  `.clip-frame` with a fixed `aspect-ratio: 1280 / 800` so nothing shifts when it loads.
- It plays only while at least half of it is in view and the tab is visible, and pauses otherwise.
- A visible Play/Pause button sits in the caption row. Loops without a pause control are not
  allowed (section 11).
- Under `prefers-reduced-motion: reduce` or Save-Data it shows the poster and plays only when the
  reader presses Play. Without JavaScript it shows the poster and hides the button.
- The caption is the visible title, like other figures. The video's `aria-label` repeats it and
  `aria-describedby` points at a visually hidden description that says in words what the
  recording shows. The Markdown feeds (`/read/*.md`, `llms-full`) print that description instead
  of a player.
- Dark mode applies `filter: invert(0.92)` to the video and its poster, which turns the paper
  terminal into light ink on a ground close to `--page`.
- `pnpm run check` fails when a page embeds different clips in its two languages, or an unknown one.

### 10.3 Do and don't

Do:

- Show one action per recording and stop when its result is on screen.
- Re-record with `scripts/record-videos.sh` when a release changes what the commands print.

Don't:

- Autoplay with sound (there is no sound), add music, or zoom and pan inside a recording.
- Use a recording where a code block or a still screenshot says the same thing.
- Record an agent run that never happened, or imply an outcome the recording does not show. End
  a clip before a result only when its caption and description say where it stops.

## 11. Do and don't

Do:

- Reach for a hairline and whitespace before a box, and a box before a filled panel.
- Keep one primary action per view.
- Write both languages in the same change.

Don't:

- Introduce a hue, a gradient, a shadow or a second radius.
- Add cards with icons in a grid, hero metrics, or a tracked eyebrow over every section.
- Animate on scroll or loop anything without a pause control.
- Set reading text in sans or mono.
