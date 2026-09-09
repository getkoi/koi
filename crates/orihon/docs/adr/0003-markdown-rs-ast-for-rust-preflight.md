# 0003 — markdown-rs AST for Rust preflight

- **Status**: Accepted
- **Date**: 2026-09-05

## Context

Orihon needs source-positioned Rust diagnostics for its closed MDX profile without
compiling or evaluating author source. The parser must distinguish Markdown, JSX,
expressions, ESM, and raw HTML while preserving enough syntax detail for catalog prop,
slot, ID, archetype, and asset checks. Rust and browser acceptance must remain aligned
through the shared fixture corpus.

## Decision

Rust preflight parses source with `markdown-rs` in MDX mode and inspects its mdast.
Orihon does not provide JavaScript expression or ESM parser callbacks and never invokes
an MDX compiler or runtime. Catalog and archetype validation run over the resulting
syntax tree, with acceptance defined by the shared Rust/browser fixtures.

## Consequences

Rust receives typed MDX nodes and source positions without adding a JavaScript runtime.
Forbidden syntax can produce deterministic repair diagnostics before the reader opens.
Orihon still owns catalog-valid prop, slot, ID, asset, and archetype checks, and parser
upgrades require rerunning the cross-runtime fixture corpus because the two AST
implementations may classify malformed syntax differently.
