# 0025 — Bounded TUI agent-stream memory

Status: accepted — builds on [0008](0008-attributed-tui-stream-and-effects.md) / [0009](0009-per-session-records-and-the-sessions-view.md)
(attributed stream + session log), [0004](0004-autonomous-by-default.md) (read-only monitor), and
[0019](0019-deliverable-view.md) (soft byte caps for heavy UI payloads). Adds the glossary term
**Agent stream** to [`CONTEXT.md`](../../CONTEXT.md).

## Decision

The cockpit **agent stream** is a live monitor with a fixed RAM budget, not an archive. On each
`PhaseStarted` the TUI wipes the in-memory stream (and in-flight line buffers); within a phase it
evicts oldest entries by a **byte budget** with a soft line ceiling. In-flight `cur` / `cur_thought`
and tori's `ProgressEmitter` pending text are hard-capped so a slow consumer or newline-free dump
cannot bypass the ring. The `[w]` Sessions view keeps a tighter recent-window of `SessionRecord`s;
disk `sessions.jsonl` / `ledger.jsonl` remain the unbounded audit trail. The run ledger in RAM stays
uncapped in v1 (compact rows).

## Why

- **Container runs have tight memory.** An unattended multi-phase run used to keep ~1000 stream
  lines plus uncapped in-flight/pending text; styled `stream_cache` roughly doubles that. The TUI
  is a watcher surface (0004), not a scrollback archive — durable history already lives on disk (0009).
- **Phase-scoped wipe stops growth with run length.** A sliding ring alone still lets finished phases
  occupy the budget until they slowly fall off; wiping on phase start makes RAM depend on the
  *current* phase only.
- **Byte budget beats line count.** One huge tool dump is one "line"; soft-truncate by bytes matches
  Deliverable's patch caps (0019).
- **Bound the pipes.** Channel capacity alone was not enough: coalesced pending strings and
  partial lines grew without bound under backpressure.

## Considered options

- **Tighter sliding ring only** — rejected: memory still scales with how much prior-phase chatter
  remains in the window.
- **Session-scoped wipe** — deferred: phase boundaries are the unit a watcher reasons about; tengu's
  many sessions per phase would thrash the pane.
- **Configurable / container-only budgets** — rejected for v1: one driver-wide budget everywhere keeps
  host and sandbox behaviour identical and avoids config surface.
- **Cap or rotate disk JSONL** — out of scope: audit durability stays append-only.
- **Cap the in-memory ledger** — deferred until profiling says the compact rows matter.
