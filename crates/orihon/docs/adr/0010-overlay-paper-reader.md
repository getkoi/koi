# Overlay B / light paper is the reader’s visual language

- **Status**: Accepted
- **Date**: 2026-09-19
- **Supersedes**: [0007](0007-dotto-first-class-design-language.md) for reader CSS consumption only

## Context

ADR 0007 made `dotto` the built-in `artifact.json` theme and had the reader consume
`@getkoi/dotto` tokens, hour remaps, and pixel chrome. That language belongs to the
koi marketing site. The reader’s job is a long read plus one feedback batch. A
locked overlay B prototype on light paper (serif titles, system sans, 1.5px rules,
4px panels, primary `#422752`) is the visual contract.

## Decision

The reader paints **overlay B / light paper**. Named CSS variables live on
`html[data-theme]`. Only `light` ships. Hours are out of chrome. The reader no
longer imports `@getkoi/dotto`. `artifact.json` still records `"theme": "dotto"` as
the built-in language identifier so existing bundles stay valid; `koi` remains
rejected. Catalog names and MDX constraints are unchanged.

## Consequences

Reading artifacts no longer share Dotto hour chrome with the marketing site. A
later theme is a new token map, not a layout fork. Agents that assumed Geist Pixel
Square or an hour switcher in the reader are wrong. Visual law lives in
[`DESIGN.md`](../../DESIGN.md).
