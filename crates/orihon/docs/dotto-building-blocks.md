# Orihon × Dotto building-block plan

Execution companion to [ADR 0007](adr/0007-dotto-first-class-design-language.md) and
[dotto ADR 0002](../../../site/src/dotto/docs/adr/0002-shared-css-package.md).

## Ownership

| Layer | Owner | Lives in |
|---|---|---|
| Hours, tokens, open-box CSS (`data-slot`) | Dotto | `packages/dotto/` |
| Site React/Astro wrappers | Site | `site/src/dotto/react/` |
| Reader React primitives | Orihon | `crates/orihon/reader/src/ui/` |
| Catalog building blocks | Orihon | `render.tsx` + `theme.css` |

A custom design language replaces `@getkoi/dotto`, not the catalog.

## Reading bar

Geist 17px, line-height 1.7, measure 72ch. Pixel Square only on chrome (mark, kickers).
WCAG AA every hour. No cream `hiru`. No gray drop-shadows. Status always as text.
Jade/amber only when the block is literally status (risk severity, file attention).

## Thariq jobs, catalog-safe

Steal composition, not cream paper or live author JS.

- **Proposal** — column `Option`s, reco banner, labelled pro/con, chips
- **Plan** — milestone spine with when/owner, diagram, risk, open questions
- **PR** — `FileCard` with attention text, collapsible safe files, labelled diff
- **Explainer** — TL;DR `Summary`, numbered `Details`, `Tabs`, `Glossary`
- **Comments** — You/Agent on Dotto field/button/panel slots; keep JSONL

Not this pass: drag boards, live simulations, throwaway editors, new MDX components,
new archetypes.

## Verify

Gallery (`/?gallery=1`) and a live draft in Playwright: every catalog story, all four
hours, keyboard comment composer, axe clean.
