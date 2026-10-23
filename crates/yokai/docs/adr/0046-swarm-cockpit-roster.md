# 0046 — Swarm roster in the Cockpit

Status: superseded by [0062](0062-remove-swarms.md). Previously accepted — amends [0008](0008-attributed-tui-stream-and-effects.md),
[0009](0009-per-session-records-and-the-sessions-view.md),
[0037](0037-phase-rail.md), and [0045](0045-swarm-inside-build.md).
Glossary: **Swarm roster**, **Focused worker**.

During fan-out the Cockpit **morphs**: the agent pane splits into a **swarm roster** (every work item: id, title, status, last event, quiet age while running and silent) and one **focused** stream. Split, merge, and one-item skip stay a single stream. `[w]` still cycles three views — the roster is not a fourth View.

Progress stays yokai-shaped (`worker: Option<id>` on `LoopEvent` / `SupervisorEvent`); `tori::ProgressEvent` is untagged. The context gauge tracks the focused worker (honest used/size). The operator picks the focused worker: first work item at open, click a roster row to change; sibling activity never steals the stream, and a finished worker stays focused until another click. No pacing keys (ADR-0004) — click is the picker; `←`/`→` and Shift+wheel pan the already-focused stream (and the roster when the wheel is over it), same as the deliverable patch. Both panes unwrap and scroll in two axes; wheel hit-tests roster vs stream. Headless prefixes `[id]`. The rail Current label is `workers {running}/{total}` (same for judge-workers). Fail-fast: the failed row stays fail, siblings abort, morph lifts on `WorkersEnded`. Session records persist `work_item` + `work_title`.

## Considered options

- A fourth `[w]` Swarm view — rejected: watching is the Cockpit's job; a view you must cycle to hides the fan-out.
- Tile N full streams — rejected: cap is 8; unreadable.
- Summed or max occupancy on one gauge — rejected: revives the dishonest ratio 0009 killed.
- Auto-follow last activity (original) — rejected: the stream jumped between workers on every sibling event and was unreadable. Sticky focus until click is the operator's choice.
