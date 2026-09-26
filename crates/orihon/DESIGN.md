---
name: orihon reader
description: Overlay B / light paper — the artifact is terrain, review is a course overlay.
colors:
  base-100: "oklch(97.788% 0.004 56.375)"
  base-200: "oklch(93.982% 0.007 61.449)"
  base-300: "oklch(91.586% 0.006 53.44)"
  base-content: "oklch(23.574% 0.066 313.189)"
  primary: "#422752"
  primary-content: "oklch(43% 0.078 311.682)"
  secondary: "oklch(89% 0.061 343.231)"
  secondary-content: "oklch(45% 0.187 3.815)"
  accent-peach: "oklch(90% 0.076 70.697)"
  accent-peach-content: "oklch(47% 0.157 37.304)"
  success: "oklch(69% 0.08 311.682)"
  success-content: "oklch(32% 0.055 311.682)"
  warning: "oklch(79% 0.184 86.047)"
  warning-content: "oklch(28% 0.066 53.813)"
  error: "oklch(64% 0.246 16.439)"
  error-content: "oklch(27% 0.105 12.094)"
  muted: "oklch(48% 0.035 313.189)"
  faint: "oklch(49.2% 0.024 313.189)"
typography:
  display:
    fontFamily: "ui-serif, Georgia, Times New Roman, serif"
    fontSize: "36px"
    fontWeight: 500
    lineHeight: 1.15
    letterSpacing: "-0.015em"
  headline:
    fontFamily: "ui-serif, Georgia, Times New Roman, serif"
    fontSize: "22px"
    fontWeight: 500
    lineHeight: 1.3
    letterSpacing: "normal"
  body:
    fontFamily: "system-ui, -apple-system, Segoe UI, Roboto, sans-serif"
    fontSize: "15.5px"
    fontWeight: 400
    lineHeight: 1.65
    letterSpacing: "normal"
  label:
    fontFamily: "ui-monospace, SF Mono, Menlo, Monaco, monospace"
    fontSize: "11px"
    fontWeight: 400
    lineHeight: 1.4
    letterSpacing: "normal"
rounded:
  panel: "4px"
  pill: "999px"
spacing:
  line: "1.5px"
  measure: "68ch"
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.base-100}"
    rounded: "{rounded.panel}"
    padding: "8px 12px"
    typography: "{typography.body}"
---

# Orihon reader

Visual law for the embedded artifact reader. Root `DESIGN.md` (dotto) is an anti-reference for this surface. Provenance: overlay B prototype `crates/orihon/.impeccable/mocks/direction/reader-directions.html`, seed `4742a49a`, 19 Sep 2026.

## Overview

The artifact is terrain. Review is a course overlay that never restyles the document into a chat. Chrome is Operate; the artifact column is Read. One shipped theme: light paper. Extra themes attach as new `html[data-theme]` token maps; layout stays.

## Colors

Warm pastel paper from the locked OKLCH source palette. Send fill is `#422752` with paper as the label. Course ink, recommended marks, and success/jade sit on hue **311.682**, not teal or mint. Peach is draft only. Named CSS variables on `html[data-theme="light"]`.

Browser chrome is themed: `::selection`, `caret-color`, `scrollbar-color`, `:focus-visible` (2px accent, 2px offset).

## Typography

Georgia / `ui-serif` for titles. System sans for prose. Mono for identity, paths, code, quotes, kickers, pills, TOC numbers, and statusline copy. Body measure 68ch, column max ~860px. Pill type is 11px.

## Layout

Thin chrome: orihon wordmark, artifact id, Send. Two columns: reading column and a 300px review legend. ArtifactHeader + Summary lead; an in-column “On this page” course map sits before the sections. A fixed statusline holds review state, Comment (Ctrl/⌘I), and Zen (Ctrl/⌘Z). Composer is a 4px paper panel. Mobile stacks the rail under the article. No hour switcher, no third-column outline, no prototype bar, no token audit.

## Elevation & Depth

1.5px rules. No drop-shadow costume. Soft emissive / tonal layering only.

## Shapes

4px radius on panels, inputs, and buttons. Pills stay fully round (`999px`).

## Components

- **Note shell** — Callout, Risk, OpenQuestion share one `.note` (kicker row + body). Tone/severity change wash, not a second card language.
- **Decision** — full-width question, status badge underneath, option columns. Recommended border in course ink.
- **Question** — fieldsets, full-row Choice/MultiChoice, FreeResponse, Approval filling primary when checked.
- **FileCard** — attention stays open; safe files collapse to `path · pill · stats`.
- **Course map** — numbered stations, catalog kind, live current via IntersectionObserver, 1.5px spine with fill and tick. No underline on the active item.
- **Review legend** — author row, then quote (serif italic, accent rule), then body, then Discard/Reply. Nested agent replies as a ruled indent. Draft / submitted / stale / on disk as mono pills.
- **Comment mode** — off until Ctrl/⌘I. Hover any block (not a commentable whitelist); selecting ≥2 characters comments the quote. UI string is Comment, never Inspect.

## Do's and Don'ts

### Do

- **Do** keep hours (yoru / yoi / asa / hiru) out of reader chrome.
- **Do** treat historical JSONL targets as immutable; re-anchor or mark stale.
- **Do** keep drafts in the browser until Send batch.
- **Do** honor `prefers-reduced-motion`.

### Don't

- **Don't** use Geist Pixel Square, hard offset frames, or landing-page mythology.
- **Don't** box comments as chat cards with avatars.
- **Don't** put kickers above display headings.
- **Don't** use thick colored card rails or section numbers as decoration (TOC numbers are reading order).
- **Don't** ship the prototype bar or the token-audit strip.
