# Dotto is Orihon’s built-in design language

- **Status**: Superseded by [0010](0010-overlay-paper-reader.md) for reader CSS; `theme: "dotto"` metadata still applies
- **Date**: 2026-09-11

## Context

`artifact.json` recorded `"theme": "koi"` while the reader ignored it and used a private
card skin copied from Dotto hexes. Catalog blocks shared one bordered recipe. The
authoring catalog is closed; agents cannot ship HTML or JavaScript. Review comments
already exist as You/Agent threads and must stay that loop.

## Decision

The built-in artifact design language is `dotto`. New metadata writes `"theme": "dotto"`.
The value `koi` is rejected with a diagnostic. Orihon consumes `@getkoi/dotto` for tokens
and CSS primitives, then owns React primitives that stamp those slots and catalog
building blocks composed from them. A custom language is another package on the same
slot and token contract. Interaction stays catalog-safe: tabs, disclosures, copy,
hover/click diagrams, column comparisons, collapsible files, and comment threads. The
MDX catalog does not grow for this change. Comment JSONL is iterated in chrome, not
replaced.

## Consequences

Reading artifacts and the marketing site share one visual language without sharing
React trees. Existing bundles with `"theme": "koi"` fail check until metadata is
updated. Building-block anatomy lives in Orihon CSS and can be richer than the site’s
docs chrome while remaining quieter for long reading.
