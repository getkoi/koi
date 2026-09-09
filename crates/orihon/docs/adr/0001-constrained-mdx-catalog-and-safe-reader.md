# 0001 — Constrained MDX catalog and safe reader

- **Status**: Accepted
- **Date**: 2026-09-05

## Context

Orihon sources are authored by coding agents and reviewed by people. Unrestricted MDX
permits imports, expressions, raw HTML, inline styles, and executable JavaScript. That
would bypass the visual catalog, make behavior unpredictable, and prevent a reliable
agent correction loop. Orihon needs a contract that Rust can validate before opening an
artifact and that the browser can render without evaluating source code.

## Decision

Orihon accepts a closed MDX profile: CommonMark prose, registered Orihon catalog
components, and literal catalog-valid props. It rejects imports, exports, arbitrary
expressions, raw HTML, inline styles, unknown components, and arbitrary React imports.

The TypeScript catalog is authoritative. Its build emits a machine-readable manifest for
Rust validation and generated catalog reference material for the Orihon skill. Rust
preflight returns structured source diagnostics. The embedded React reader parses MDX to
an AST and renders only registered components; it never compiles or evaluates author MDX
as JavaScript.

## Consequences

Artifacts have predictable rendering, accessible theme control, and a small safe
authoring vocabulary. Agents can correct invalid source from deterministic diagnostics
before opening it. New component capabilities require an intentional catalog change and
generated-contract update. Rust preflight and the JavaScript reader must share
conformance fixtures to prevent acceptance drift.
