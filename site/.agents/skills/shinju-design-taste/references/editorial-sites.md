# Editorial sites in the Koi family

## Give the reader an entry point

Use one landing page and one fixed topbar. Lead with what the tool does, who reaches for it and one concrete way to begin. Put deeper choices in the handbook. For Koi, the starting point is a developer who wants to keep their workflow and harness, keep costs low and run several tasks at once. Show how a first task works before introducing the full vocabulary.

Write PT-BR like a colleague explaining what they built. “Eu tava de saco cheio de mudar meu jeito de trabalhar toda vez que queria usar outro agente” is a useful register for an author story. Keep instructions direct and calm. Write idiomatic en-US with the same meaning. Group related steps into a continuous explanation, give sections short navigable titles and put advanced detail after the first successful use.

For a bilingual open-source tool, give both languages working, equivalent routes and anchor destinations. Offer a copyable getting-started prompt with a real first task and observable outcome. Keep llms.txt in step with the introduction, quick start and canonical guide links. The Koi implementation uses React, Vite, TanStack Start, TanStack Router's typed localized paths and accessible Base UI primitives with original styling. Reuse those choices when reproducing this implementation.

Keep trust and authorship specific. Koi uses a prominent VTEX wordmark with copy crediting individual engineers, “Histórias” for its publication, and a separate author page with the author's real portrait and coffee link. On another site, substitute its actual people, evidence and destinations.

## Compose with type and space

Use the Caixa / Every Layout influence in the construction: shared edges, intrinsic stacks and grids, a restrained reading measure, and hierarchy that survives removing all decoration. Leave room for personality in an illustration, a small seal, or a meaningful physical interaction. Avoid repeated promotional tiles and labels that only repeat a heading.

| Role | Starting values from Koi |
| --- | --- |
| UI, navigation, controls | Work Sans; use consistent sizes for items of equal depth |
| Long reading, editorial text | Spectral, 1.125–1.3125rem with 1.6 line height. Cap the article at 51rem on wide screens |
| Commands, code, technical notation | Source Code Pro |
| Page and primary ink | Light #fafafa / #1b1b1b; dark #181818 / #eeeeec |
| Quiet surface and fine dividing line | Light #f0f0f0 / #c8c8c6; dark #232323 / #41413f |
| Shared shell | 96rem maximum, responsive gutter clamp(16px, 4.8vw, 72px) |

Keep chromatic marks small and washed out. Soften borders especially in dark mode. Frost the fixed topbar (Koi uses an 18px backdrop blur). Where illustrations pass behind text, add enough surface opacity that only a silhouette reads through. Check text over the darkest and lightest passing shape. Provide a solid fallback.

### Scale the article and its index together

At a default root size of 16px, Koi prose grows from 18 to 21px, the index from 15 to 17px and code from about 14.4 to 16.3px. Use a fluid middle term with a rem floor and ceiling, such as `clamp(1.125rem, 1rem + 0.26vw, 1.3125rem)` for prose. Preserve browser font preferences. Recalibrate the measure with actual paragraphs when changing typefaces.

Give extra desktop space to section titles after the article reaches its reading measure. At 1440px the Koi contents column is about 234px wide. At 1920px it is about 368px, beside an 816px article. Below 74rem, place the collapsible contents above the article. Check a long Portuguese heading and a code example at phone, laptop and wide desktop sizes. These dimensions are Koi design choices. Rello and colleagues studied font size during Wikipedia reading, and Dyson and Haselgrove studied how line length interacts with reading speed and comprehension. [Rello, Pielot & Marcos (2016), *Make It Big! The Effect of Font Size and Line Spacing on Online Readability*, CHI](https://pielot.org/pubs/Rello2016-Fontsize.pdf) · [Dyson & Haselgrove (2001), *The influence of reading speed and line length on the effectiveness of reading from screen*, International Journal of Human-Computer Studies](https://doi.org/10.1006/ijhc.2001.0458)

### Assign contrast by purpose

Use ink for prose and keyboard focus, secondary ink for subtitles and navigation, a separate neutral for control outlines, and fine lines for decorative divisions. Give selected items another visible cue such as a bar, underline or weight change. Legge and colleagues measured reading speed with both chromatic and luminance differences. Their low-vision group gained no advantage from chromatic contrast. Buchner and Baumgartner found a proofreading advantage for dark letters on a light surface under the conditions they tested. Preserve the reader’s preferred theme and check both palettes independently. [Legge, Parish, Luebker & Wurm (1990), *Psychophysics of reading XI*, JOSA A](https://pubmed.ncbi.nlm.nih.gov/2231110/) · [Buchner & Baumgartner (2007), *Text–background polarity affects performance irrespective of ambient illumination and colour contrast*, Ergonomics](https://pubmed.ncbi.nlm.nih.gov/17510822/)

Measure relative luminance against the actual adjacent surface. Check ordinary text at 4.5:1 or above and cues required to identify a control or its state at 3:1 or above. Keep purely decorative dividers quiet. For translucent surfaces, composite the surface against the lightest and darkest possible backdrops before calculating contrast. [W3C, WCAG 2.2, text contrast](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html) · [W3C, WCAG 2.2, non-text contrast](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html)

| Koi reference pair | Light | Dark |
| --- | ---: | ---: |
| Article ink on page | 16.50:1 | 15.28:1 |
| Secondary ink on sidebar | 6.65:1 | 8.92:1 |
| Control outline on code toolbar | 3.15:1 | 3.26:1 |

The code toolbar is the limiting opaque surface for the shared control outline. Use `#80807c` on the light toolbar (`#e5e5e5`) and `#84847f` on the dark toolbar (`#353535`). Compare unrounded ratios when checking thresholds.

## Keep the handbook still while the reader navigates

Align the first sidebar label with the left edge of the topbar logo. Extend the light gray rail surface all the way to the viewport edge and down the whole side. Keep its background plain. Align the first row of the rail with the article header. Koi uses a rail width of clamp(13rem, 16vw, 16rem); use the available space for labels and a consistent rhythm between groups.

Separate navigation between documents from the table of contents within a document. Show one active document. Give the local contents one heading, with short links derived from the actual sections. On narrow screens, collapse navigation without repeating its title or squeezing the reading column.

Reserve the scrollbar gutter and column geometry even when article length or heading count changes. Keep the shell in place during transitions. Let the first page of a visit settle in briefly with opacity and a small translation; later client navigations swap the article in place, so moving between pages never blinks. Ensure the outgoing article cannot overlap the new one. Reduced-motion users should get the same destination immediately.

Walk from a short page to a long page, to a subsection, then back. Watch the logo and the first rail label for sideways movement. Count active document links. Test deep links under the fixed header, keyboard focus, long Portuguese labels, narrow screens, dark mode and reduced motion.
