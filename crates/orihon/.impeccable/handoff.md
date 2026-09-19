# Orihon reader visual direction — handoff

Status: **direction B locked.** The complete implementation brief, token table, session decisions, and Playwright state map are in [`orihon-improvements.md`](../../orihon-improvements.md) (rasters under `orihon-improvements/`).

The React app under `crates/orihon/reader/` is still the incumbent UI. Do not treat the mock as shipped chrome.

## What exists

| Path | Role |
|---|---|
| `crates/orihon/PRODUCT.md` | Orihon product record. Root `PRODUCT.md` / `DESIGN.md` are the koi **site** + **dotto**, not this reader. |
| `crates/orihon/.impeccable/surfaces/crates-orihon-reader.md` | Surface brief + direction contract. |
| `crates/orihon/.impeccable/mocks/direction/reader-directions.html` | Overlay B prototype, `data-theme="light"` only. |
| `orihon-improvements.md` | Scope to implement: DESIGN.md, tokens, catalog refactor, Comment/Zen, screenshots. |

Serve: `python3 -m http.server 8765` from `crates/orihon/.impeccable/mocks/direction/` → `http://127.0.0.1:8765/reader-directions.html`.
