# 0019 — Deliverable view: read proving commits in the cockpit

Status: accepted — builds on [0008](0008-attributed-tui-stream-and-effects.md) / [0009](0009-per-session-records-and-the-sessions-view.md)
(`[w]` body views), [0004](0004-autonomous-by-default.md) (read-only cockpit), and the idle-park redraw
loop; adds the glossary term **Deliverable** to [`CONTEXT.md`](../../CONTEXT.md).

## Decision

The TUI gains a third `[w]` body — **Deliverable** — so a watcher can read *what* a proving phase left on
disk, not only *that* `commit_made`. A **deliverable** is the ledger run's `head_before`→`head_after`
range when HEAD moved. The view lists proving runs only (`commit_made`), defaults to the latest, and lets
the human explicitly select run → commit → file. Layout is two panes: left nested list, right patch.

Git stays hybrid: the run ledger already stores the SHAs; the TUI lazy-fetches commit lists, file
manifests, and per-file patches via `vcs` on background tasks — never on the draw path. Soft caps
(≤200 files, ≤2k lines / ~256 KiB per patch) truncate oversized diffs; only the current selection is
cached. Patches are syntax-highlighted with **syntect** (language by file extension; Ember/Iris-tinted
diff gutters) on the same load task; `ui()` only blits prebuilt lines. Theme switches restyle/reload the
cached patch off-path. The cockpit stays **read-only** (0004 upheld).

## Why

- **`commit yes/no` hid the product.** The contract already proved HEAD moved and recorded the SHAs; the
  cockpit never showed the range. Watching an unattended run needs to answer “what landed?” without leaving
  the TUI.
- **Lazy TUI git keeps the event channel and idle park calm.** Preloading patches into `PhaseVerified` or
  the ledger would bloat durable records and force work nobody may open. Hybrid SHA-on-ledger + on-demand
  fetch pays only when someone is reading, and never from `ui()` / `needs_anim()`.
- **Range + selectable commits match the contract.** `commit_made` is `head_after != head_before`; Seal and
  repair can both land. Tip-only would lie; a combined range with selectable commits keeps orientation
  without a fourth flat view.
- **Soft truncate, not hard refuse.** A huge tree should still show the top of the manifest/patch with an
  ellipsis — refusing the whole open is worse UX and still cheap under caps.
- **Syntect off-path.** Plain `+/-` colouring is not enough for “read it amazingly”; highlighting bounded
  patches in `spawn_blocking` keeps draw-on-dirty intact.

## Considered options

- **Supervisor-enriched diffs on verify** — rejected: event/ledger bloat; cost paid even when unread.
- **Tip-only (`head_after`)** — rejected: multi-commit proving ranges (Seal + repair) would be invisible.
- **Auto-follow latest only** — rejected: mid-read jumps when the next phase finishes.
- **Drill-in from ledger / overlay** — rejected in favour of a third `[w]` view (product choice); selection
  still lives inside Deliverable.
- **Hard refuse oversize diffs** — rejected: soft truncate shows something useful under the same caps.
- **Plain theme `+/-` without syntect** — rejected: reading quality; syntect stays off the draw path.
