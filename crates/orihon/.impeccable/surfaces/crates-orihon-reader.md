---
version: 1
slug: "crates-orihon-reader"
primary_target: "crates/orihon/reader"
related_targets: []
---

# Orihon reader

Visitor mode: Operate (complete a review batch). The artifact column is Read.

Audience: a human reviewer of an agent-authored artifact. Job: understand the piece and send one feedback batch. Comments, drafts, stale targets, agent replies, and Send batch are in scope. Catalog components stay the closed MDX contract; this shape pass restyles them in the overlay mock.

Pinned: html-effectiveness briefing grammar (named CSS variables, serif titles, sans body, mono for paths/code/quotes, 1.5px rules, 4px radii on panels and buttons, pills stay round). One shipped theme: light. Token roles stay named so a later `data-theme` can attach; yoru / yoi / asa / hiru are out of chrome. Light paper is warm base-100; primary fill is `#422752`; course ink and success sit on that same purple hue, not teal. Catalog blocks are in the overlay mock for this refine pass. Callout / Risk / OpenQuestion share a `.note` shell. Comment mode (Ctrl+I) highlights any hovered block; selecting text opens the composer.

Anti-reference: koi landing pixel spectacle, Geist Pixel Square chrome, hard offset frames as costume, root DESIGN.md as authority.

## Direction contract

THESIS: The artifact is terrain. Review is a course overlay that never restyles the document into a chat. Category default (boxed comment cards, pixel chrome, three-column marketing density) is refused.

OWN-WORLD: Warm pastel paper from the locked source palette (`--color-base-100` page, `--color-base-200` wash, `--color-base-content` ink). Send uses kept primary `#422752` with paper as label. Course color, recommended marks, and success/jade are the same purple hue as primary (lighter/darker steps), not mint or teal. Peach `--color-accent` for draft. Roles live on `html[data-theme]`; only `light` is provided. Georgia/ui-serif for titles; system sans for prose; mono for identity, quotes, paths, code. 1.5px `--rule` borders, 4px radii on panels and buttons, no drop-shadow costume. Highlights are accent underlines on the quote; the rail is a legend (no avatars), nested replies as a ruled indent, draft vs submitted vs stale as mono pills. Comment is off until Ctrl+I (statusline). Hover any block to mark it, or select text to comment on a quote.

STORY: The reviewer sees the question, the argument, and the marks on the sentences they touched. Drafts stay in the browser until Send batch. Agent replies appear in the same legend, on disk.

FIRST VIEWPORT: Thin chrome (orihon wordmark, artifact id, Send N draft). No hour or theme switcher. Two columns: reading column (~68ch) and a 300px review legend. ArtifactHeader + Summary lead; an in-column “On this page” course map (spine fill, sliding tick, numbered rows, catalog kind) sits before the sections; Decision is the focal instrument. A fixed bottom statusline holds review state, Comment (Ctrl+I / ⌘I), and Zen (Ctrl+Z / ⌘Z; ignored in fields). Composer is a panel, not a pixel frame.

FORM: Overlay / orienteering course on html-effectiveness paper. User lock over seed `4742a49a` (Operate). Prototype: `crates/orihon/.impeccable/mocks/direction/reader-directions.html` direction B.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance.

Unresolved: visual refine of every catalog block in the mock; whether outline returns at wide width as a third column (in-column map is now an instrument, not a boxed Details card); duplicate Send; mobile review rail.
