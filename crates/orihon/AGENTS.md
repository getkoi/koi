# Orihon

Local-first artifact CLI and embedded reader. Independent of junji and yokai.
Do not create or open an artifact unless the user invoked Orihon.

## Read first

1. [`CONTEXT.md`](CONTEXT.md) — glossary. Use these terms.
2. [`docs/architecture.md`](docs/architecture.md) — current crate, not the old
   handoff sketches.
3. [`docs/adr/`](docs/adr/) — why the crate behaves this way.

Root [`AGENTS.md`](../../AGENTS.md) covers the workspace. Reader visual law is
[`DESIGN.md`](DESIGN.md); crate product record is [`PRODUCT.md`](PRODUCT.md).
Root site DESIGN/PRODUCT do not apply to the reader. The helper skill is
[`skills/orihon/SKILL.md`](../../skills/orihon/SKILL.md).

## Layout

| Path | Role |
|---|---|
| `src/main.rs` | CLI |
| `src/artifact.rs` | Bundle identity, init, promote, ignore |
| `src/preflight.rs` | Rust MDX lint |
| `src/server.rs` | Loopback Axum, descriptors, watch, SSE |
| `src/feedback.rs` | Append-only JSONL |
| `reader/src/catalog/` | Catalog source of truth |
| `reader/src/mdx/` | Browser parse (no evaluate) |
| `reader/src/reader/` | Chrome, render, comments |
| `reader/src/review/` | Selection, reanchor, highlights |
| `generated/catalog.json` | Embedded manifest |
| `tests/fixtures/` | Shared valid/invalid MDX corpus |

## Build and test

From the repo root:

```bash
cargo test -p orihon
cargo fmt --all
cargo clippy -p orihon --all-targets -- -D warnings
```

Reader:

```bash
cd crates/orihon/reader
pnpm test
pnpm run typecheck
```

Source builds need Node >= 20.19 and pnpm. Released binaries embed the reader.

Catalog changes must regenerate `generated/catalog.json` and
`skills/orihon/references/catalog.md`. CI fails on a diff.

## Rules

- Never compile or evaluate author MDX. Parse to an AST and render registered
  components only.
- Bind loopback only. No accounts, tokens, or remote listeners.
- The server is the only `feedback.jsonl` writer. Browser drafts are not
  feedback until Send batch.
- Historical comment targets are immutable. Re-anchor or mark stale; do not
  rewrite the event.
- Drafts under `.koi/orihon/artifacts/drafts/` are disposable. Do not commit
  them. Do not silently delete or overwrite a bundle.
- A custom design language replaces `@getkoi/dotto` CSS, not the catalog.
  The reader paints overlay B / light paper ([`DESIGN.md`](DESIGN.md)).
- Record a behavior change as an ADR under `docs/adr/`.
