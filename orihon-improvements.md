# Orihon reader — overlay B implementation brief

This is the scope to take the **19 Sep 2026** visual direction from the HTML prototype into the shipped React reader, Orihon `DESIGN.md`, and a later `PRODUCT.md` pass that no longer says the visual world is unset.

It is not a junji verb, not a yokai feature, and not an invitation to restyle the koi marketing site. Root `PRODUCT.md` / `DESIGN.md` remain **dotto** (landing + docs). Orihon’s product record is `crates/orihon/PRODUCT.md`. Orihon’s visual law, once written, is `crates/orihon/DESIGN.md` (does not exist yet).

---

## 1. Where the prototype lives

| Kind | Path |
|---|---|
| Prototype | [`crates/orihon/.impeccable/mocks/direction/reader-directions.html`](crates/orihon/.impeccable/mocks/direction/reader-directions.html) |
| Surface brief (direction contract) | [`crates/orihon/.impeccable/surfaces/crates-orihon-reader.md`](crates/orihon/.impeccable/surfaces/crates-orihon-reader.md) |
| Older handoff (superseded by this file) | [`crates/orihon/.impeccable/handoff.md`](crates/orihon/.impeccable/handoff.md) |
| Orihon product | [`crates/orihon/PRODUCT.md`](crates/orihon/PRODUCT.md) |
| Catalog contract | [`crates/orihon/reader/src/catalog/catalog.ts`](crates/orihon/reader/src/catalog/catalog.ts) |
| Incumbent reader (behavior, not look) | [`crates/orihon/reader/`](crates/orihon/reader/) |
| Canonical state screenshots | [`orihon-improvements/states/`](orihon-improvements/states/) |
| Process stills from this session | [`orihon-improvements/session-stills/`](orihon-improvements/session-stills/) |
| Impeccable crate root | [`.impeccable/config.json`](.impeccable/config.json) (`projectRoots: ["crates/orihon"]`) |

Serve the mock:

```bash
cd crates/orihon/.impeccable/mocks/direction
python3 -m http.server 8765
# http://127.0.0.1:8765/reader-directions.html
```

`html[data-direction="overlay"]` `html[data-theme="light"]`. One artifact in the page paints every catalog block plus Operate chrome.

The mock is the sketch. Do not paste it into React as a stylesheet dump. Rebuild in the reader with the same roles, layout, and interaction.

---

## 2. Product direction (`PRODUCT.md`)

Keep, do not reopen:

- Audience: human reviewer. Job: finish a read, send **one** feedback batch. The agent is a collaborator, not the primary user of the chrome.
- Disk is the review. Browser drafts are not feedback until Send batch. Server is the only `feedback.jsonl` writer.
- Closed catalog. Parse, don’t evaluate. Loopback only. Historical targets immutable (re-anchor or stale).
- Orihon is independent of junji/yokai. Voice: quieter and utilitarian than the koi landing world. Exact, local, filesystem-plain.
- Success: a later window acts on JSONL + `artifact.mdx`, not on remembered chat.

Change when the visual world is no longer unset:

- `PRODUCT.md` currently says the reader UI is scheduled for a full refactor and the visual world is deliberately unset. After this work ships, that paragraph must say the world is **overlay B / light paper** and point at `DESIGN.md`.
- Do not add hour-cycle, The Sentinel, or pixel spectacle as product requirements for the reader.
- Keyboard-complete review (read, select, comment, send) stays a product requirement. Comment mode (Ctrl+I) and Zen (Ctrl+Z) are part of that, ignored inside fields.

---

## 3. Visual direction (what `DESIGN.md` must record)

Root `DESIGN.md` (dotto) is an **anti-reference** for this surface. Do not use Geist Pixel Square in reader chrome. Do not use hard offset frames, hour switcher, or landing-page mythology.

`crates/orihon/DESIGN.md` should lock:

**Thesis.** The artifact is terrain. Review is a course overlay. The document does not become a chat.

**Modes.** Chrome is Operate. The artifact column is Read.

**Type.** Georgia / `ui-serif` for titles. System sans for prose. Mono for identity, paths, code, quotes, kickers, pills, TOC numbers, statusline copy.

**Material.** Warm pastel paper. 1.5px rules. **4px radius on panels, inputs, and buttons.** Pills stay fully round (`999px`). No drop-shadow costume. Soft emissive / tonal layering only.

**Color.** Named CSS variables on `html[data-theme]`. Only `light` ships. A later theme attaches by adding a block, not by forking layout.

**Course ink.** Primary fill `#422752`. Course, recommended, success/jade, and former mint/teal sit on hue **311.682** (lighter/darker steps of primary), not green. Peach `--color-accent` is draft only.

**Anti-reference.** Boxed comment-card chat. Pixel chrome. Three-column marketing density. Section numbers as decoration (TOC numbers are earned: reading order). Kickers above display headings. Thick colored card rails.

Seed lock from the surface brief: Operate, seed `4742a49a`.

---

## 4. Theme tokens (light)

Source palette (user-supplied OKLCH, Daisy-like), then roles. Primary was reverted to hex after the pastel pass.

```css
html[data-theme="light"] {
  --color-base-100: oklch(97.788% 0.004 56.375);
  --color-base-200: oklch(93.982% 0.007 61.449);
  --color-base-300: oklch(91.586% 0.006 53.44);
  --color-base-content: oklch(23.574% 0.066 313.189);
  --color-primary: #422752;
  --color-primary-content: oklch(43% 0.078 311.682);
  --color-secondary: oklch(89% 0.061 343.231);
  --color-secondary-content: oklch(45% 0.187 3.815);
  --color-accent: oklch(90% 0.076 70.697);
  --color-accent-content: oklch(47% 0.157 37.304);
  --color-neutral: oklch(27% 0.006 286.033);
  --color-neutral-content: oklch(92% 0.004 286.32);
  --color-info: oklch(68% 0.169 237.323);
  --color-info-content: oklch(29% 0.066 243.157);
  --color-success: oklch(69% 0.08 311.682);
  --color-success-content: oklch(32% 0.055 311.682);
  --color-warning: oklch(79% 0.184 86.047);
  --color-warning-content: oklch(28% 0.066 53.813);
  --color-error: oklch(64% 0.246 16.439);
  --color-error-content: oklch(27% 0.105 12.094);

  --paper: var(--color-base-100);
  --panel: var(--color-base-100);
  --wash: var(--color-base-200);
  --rule: var(--color-base-300);
  --ink: var(--color-base-content);
  --muted: oklch(48% 0.035 313.189);
  --faint: oklch(58% 0.022 313.189);
  --accent: var(--color-primary-content);
  --accent-core: oklch(85% 0.06 311.682);
  --on-accent: var(--color-base-100);
  --jade: var(--color-success-content);
  --amber: var(--color-warning-content);
  --blood: var(--color-error-content);
  --you: var(--color-secondary-content);
  --agent: var(--color-success-content);
  --draft-mark: var(--color-accent-content);
  --select: var(--color-secondary);
}
```

History that must not be re-applied:

1. Paper briefly `#f5f8ff` — **replaced** by pastel base-100.
2. Primary briefly the mint OKLCH from the Daisy dump — **reverted** to `#422752` only.
3. Success / jade / course ink were teal/mint — **retuned** to hue 311.682.

Ship a token audit in development (footer squares reading live CSS). Do not ship it in the reader.

Also theme browser chrome: `::selection`, `caret-color`, `scrollbar-color`, `:focus-visible` (2px accent, 2px offset).

---

## 5. Layout (Operate + Read)

```
┌ chrome: orihon · identity · Send N draft ─────────────┐
├ artifact column (~68ch, max ~860px) │ rail 300px      │
│ ArtifactHeader, Summary, TOC map,   │ Review legend   │
│ catalog, Question                   │ comments        │
├ statusline: copy · Comment Ctrl+I · Zen Ctrl+Z ───────┤
└ composer (fixed panel, hidden until Comment) ─────────┘
```

- Two columns. No third-column outline (in-column course map instead). Open to revisit at wide width; do not invent it in v1 of this refactor.
- Prototype bar at the top of the mock is **not** product chrome.
- Duplicate Send (chrome + rail) is unresolved. Do not pick a winner in this brief; keep one obvious Send in implementation until the human marks it.
- Mobile: rail stacks under the article. Operate-on-phone is unresolved; the mock stacks, it does not solve a dedicated mobile review rail.
- Zen: `html[data-zen]` hides rail, composer, proto-bar, token audit; strip highlight washes. Status copy: “Reading”. Shortcut ignored in inputs.

Screenshots: `01-desktop-first-viewport.png`, `02-chrome.png`, `06-rail.png`, `22-zen-on.png`, `31-mobile-first.png`.

---

## 6. Exhaustive session decisions (in order)

These are locks unless the human rejects them.

### Direction

1. **Stay on direction B · overlay**, not A · briefing. A was removed from the mock.
2. **One shipped theme: light.** Hours (yoru / yoi / asa / hiru) out of chrome. Token map stays extendable via `html[data-theme]`.
3. Shape around **all Orihon catalog building blocks** in one artifact, not a widget gallery.
4. User points manually (image + note). Skip react-grab. (Grab was requested, then cancelled.)
5. Visual grammar: html-effectiveness *roles* (named vars, serif titles, sans body, mono for identity/quotes/paths/code, 1.5px rules, paper panels). Anti-reference: koi landing pixel spectacle, Geist Pixel Square chrome, hard offset frames, root DESIGN.md as authority, boxed comment cards.

### Palette and chrome

6. Paper first set to `#f5f8ff`, then replaced by pastel `--color-base-100`.
7. Primary `#422752`. Send fill uses it; label is paper (`--on-accent`).
8. Button radius **4px**, then **all panel/input radii 4px** to match. Pills stay round.
9. Token audit strip at the end of the prototype (labeled squares, live computed hex).
10. Statusline fixed at the bottom with Zen + Ctrl/⌘Z keycaps.
11. Statusline and Zen made discreet (~31px, faint type, no fat bar).
12. Pastel OKLCH palette applied; **only primary reverted** to `#422752`.
13. Green/teal/mint (course ink, recommended, success, `--jade`, `--agent`, `--accent-core`) retuned to primary’s purple hue 311.682.

### Comments (legend)

14. Mention/quote styled as a quote (serif italic, accent left rule).
15. Quote sits **after** the You / time / pill row, not above it.
16. Quote font reduced (13px).
17. Nested agent reply: ruled indent, no quote required.
18. Draft / submitted / stale / on disk: mono pills. (Detector still flags 10.5px pill type; raise to 11px when implementing.)

### On this page (TOC)

19. In-column map, not a boxed Details card that looks like a Callout.
20. Numbered stations (01–07), catalog kind on the right (hidden &lt;640px).
21. Live current via IntersectionObserver; header shows `n / 7`.
22. Collapse keeps the current title.
23. Overdrive: 1.5px course spine; fill and tick travel together to the current row; View Transition on jump (underline later removed).
24. **No underline on the active TOC item.** Current = ink + weight + spine tick + accent number.

### Catalog refine (pointed notes 4–10)

25. Decision title must not share a line with the `recommended` badge. Badge **below** the full-width question.
26. Callout, Risk, OpenQuestion share one **`.note`** shell (kicker row + body). Tone/severity still change wash. OpenQuestion keeps owner on the kicker. Catalog semantics stay distinct; CSS copies do not.
27. FileCard body type is 13px. Safe files collapse to `path · pill · stats`; expand for the note. Attention files stay open with the diff.
28. Mockup empty state: drop the 120px min-height; short dashed panel.
29. Question form: fieldsets, full-row Choice/MultiChoice, FreeResponse, Approval as a committed control that fills primary when checked. Not a naked radio list in a matching card.
30. Commenting on the artifact is **Comment mode** (not always-on inspect).

### Comment mode

31. Enable only with **Ctrl+I / ⌘I** (and the statusline **Comment** toggle). Off: no outlines, no composer from hover or selection.
32. When on: hover **any** block in the artifact (not a `data-commentable` whitelist). Crosshair on the column; text cursor on prose so selection stays possible.
33. Hover + click comments that element (composer quote from the block).
34. Selecting text (≥2 characters) opens the composer on that quote. Does not also fire the block-click path.
35. Skip TOC, chrome, rail, statusline, composer. Ignore the shortcut inside fields.
36. Rename: UI string is **Comment**, never Inspect.
37. Status when on: `Comment · hover a block, or select text`.

---

## 7. Component refactor (catalog → reader)

Catalog names and `commentable` flags stay in `catalog.ts`. The React renderers change.

| Catalog | Mock class / pattern | Implement |
|---|---|---|
| ArtifactHeader | `.artifact-header`, serif h1, mono kind | Keep. No hour/theme switcher. |
| Summary | `.summary` panel | Short answer + Stat row + Chip row. |
| Stat | `.stat` | Serif value, muted label/hint. |
| Chip | `.chip` + `data-tone` | Mono pill. `decision` = course ink. |
| Section | `h2.sec` + `.prose` | Serif 22px, measure 68ch. |
| Callout | `.note[data-kind=callout]` | Shared note shell. Not commentable. |
| Risk | `.note[data-kind=risk]` | Same shell; severity in kicker **and** wash. Commentable. |
| OpenQuestion | `.note[data-kind=open-question]` | Same shell; owner on kicker. Commentable. Not Question. |
| Decision | `.decision` | Full-width question, status badge underneath, Option columns. Commentable. |
| Option | `.option` | Recommended border in course ink. Commentable. |
| Tradeoff | `.tradeoff` | Pro = jade, con = amber. Not commentable. |
| Evidence | `.evidence` | Quote + mono source. |
| Code | `.catalog-code` | Mono, wash, copy control. |
| Tabs/Tab | `.code-tabs` | 4px joined to panel. |
| FileTree | `.file-tree` | Labelled pre, not a picture of a repo. |
| Diff | `.diff-grid` | Before/after labelled; color is not the only signal. |
| Diagram | `.diagram` | Nodes 4px radius. |
| Timeline/Step | `.timeline` | Ruled list. Step commentable. |
| Details | `.details` | Native disclosure. |
| FileCard | `.file-card` | Attention open; safe = `<details>`. Commentable. |
| Glossary/Term | `.glossary` / `.term` | Term commentable. |
| Mockup | `.mockup` | Tight dashed stage. Commentable. |
| Question | `.question` | See §6.29. Commentable as a form; controls still work when Comment mode is off. |
| Choice / MultiChoice / FreeResponse / Approval | `.q-opt` / `.q-free` / `.q-approve` | Full-row hit; `:has(:checked)`. |
| GFM table | `.md-table` | Keep. |

Shared primitives to extract (one implementation, many catalog names):

- **Note shell** — Callout, Risk, OpenQuestion.
- **File identity row** — path + attention pill + stats (FileCard open and collapsed).
- **Status pill** — Chip, recommended, file attention, comment state.
- **Paper panel** — 1.5px rule, 4px radius, `--panel` fill.

Do not introduce a second card language.

---

## 8. Operate chrome to implement

- **Send batch** — primary `#422752`, 4px, disabled after send. Drafts clear. Status: “On disk. No drafts.”
- **Review rail** — legend, no avatars. Author row, then quote, then body, then Discard/Reply.
- **Composer** — fixed panel, 4px, quote + textarea + Cancel / Add draft. Opens from Comment mode only (hover-click or selection).
- **Statusline** — Comment (Ctrl+I) + Zen (Ctrl+Z). Discreet. Group `status-tools`.
- **Highlights** — submitted = course wash + 2px underline; draft = peach. Zen strips them.
- **Comment mode** — `html[data-comment]`, outline 1.5px accent, floating “Comment” tag, composer.

Incumbent reader already has Zen (Ctrl/Cmd+Z, skip fields, `data-zen`). Extend, don’t replace the contract.

---

## 9. Implementation plan (`crates/orihon/reader/`)

1. Write `crates/orihon/DESIGN.md` from this brief + the state rasters (provenance on each shipping screenshot).
2. Point the surface brief `primary_target` at the path impeccable can resolve (`reader` relative to `crates/orihon`).
3. Token layer: CSS variables on `html[data-theme="light"]` matching §4. Remove Dotto hour remaps from reader chrome.
4. Shell: chrome + two-column layout + statusline + composer.
5. Catalog renderers: note shell, Decision heading, FileCard collapse, Question rows, TOC course map (data from heading ids).
6. Comment mode + selection; keep Send / JSONL / stale targets behavior from the incumbent.
7. Axe + keyboard pass. Pill type ≥11px.
8. Impeccable finish (review + detect). Do not ship the prototype bar or token audit.

Out of scope until marked: third-column outline, duplicate Send, dedicated mobile review rail, extra themes, react-grab.

---

## 10. Unresolved (on purpose)

- Outline as a third column at wide width.
- Duplicate Send (header vs rail).
- Mobile review rail (stack vs overlay vs bottom sheet).
- Visual pass on remaining catalog blocks that were not pointed at (diagram nodes, table, timeline density, glossary).
- Pill 10.5px vs 11px floor.
- Impeccable `buildPath` in `.impeccable/config.json`.

---

## 11. Prototype how-to and images

State index: [`orihon-improvements/states/README.md`](orihon-improvements/states/README.md).

Start here:

- First viewport — `orihon-improvements/states/01-desktop-first-viewport.png`
- Course map — `04-toc-expanded.png`, `07-toc-collapsed.png`, `08-toc-current-walk.png`
- Decision + notes + question — `11-decision.png`, `12-notes.png`, `15-question-choice-approved.png`
- Comment — `18-comment-hover.png`, `20-composer-from-hover.png`, `21-composer-from-selection.png`
- Zen + Send — `22-zen-on.png`, `28-statusline-sent.png`
- Mobile — `31-mobile-first.png` … `35-mobile-statusline.png`

Process stills in `orihon-improvements/session-stills/` include earlier light/pastel/token/statusline experiments and direction A vs B. They are history, not the contract. The contract is the mock HTML + `states/` + this file.
