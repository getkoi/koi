# 0008 — Watch cockpit TUI

Status: accepted

## Decision

The cockpit is a `SupervisorEvent` view over the same Watch as `--headless`
(`step_once` / `run_watch`). Launch: `headless = cli.headless ||
!stdout().is_terminal()`. Headless or no TTY keeps the line printer. On a TTY,
`tui::run` consumes the event channel and does not also `print_event`. Bare
`komori <n>` on a TTY is the cockpit; autonomous still does not ask.

Layout is header · context gauge · inbox · stream · footer. Default palette is
`terminal`. Hours (`yoru` / `yoi` / `asa` / `hiru`) are `--theme` / `[t]` only:
not a `komori.yml` key, not copied by `--inherit-koi`, not persisted, no env.
`[t]` cycles the registry in-session and snaps. Yaml `theme:` is ignored.

Keys: `[q]` quit-confirm (`y` leave / `n` stay) then `Control::Quit`, restore,
abort the Watch task, process exit 0 (not Halted). Mid-turn quit drops
`run_turn` and leaves `working`. `[x]` is `Control::Abort` only while `run_turn`
is in flight (`TurnLive(true)` around that future; Progress does not arm it):
cancel that future, persist `parked` / `aborted`, no verify, no publish. `[r]` is `Control::RetryParked`: every watch-file `parked` record →
`unseen` (keep `seen_comment_id` / `seen_updated_at`); does not wake `halted` /
`replied` / `working`; count 0 is a no-op; during Quiet sleep also wakes so the
retry is not delayed `poll` seconds. `[p]` is `Control::PollNow` (skip Quiet
sleep only; ignore during a turn / verify / publish). `[t]` cycles palettes
(TUI-only, no Control, no config write). The footer pins those glyphs on the
left and a mute cheat sheet on the right (`q quit  x abort  r retry  p poll  t theme`).
`[x]` on the left still hides unless `run_turn` is live; the cheat sheet always
names it. Guarded `Awaiting` binds `y`/`n` to
`parse_line` via `ChannelApprover`; quit-confirm owns `y`/`n` while open.
Headless guarded keeps `StdinApprover`. Autonomous never calls `decide`.

`run_watch` takes `Option<UnboundedReceiver<Control>>` (headless: `None`) and
an optional extra `Approver`. Quiet sleep is `tokio::select!` sleep vs Control.
`step_once` selects only around `run_turn` for Abort/Quit so persist-on-abort
still runs; do not cancel verify / publish. `[x]` is armed only by a silent
`TurnLive(true)` around `run_turn` (not by Progress, not by host steps): leftover
`Abort` is drained after the turn so verify / publish cannot cancel the next thread.
Host events (`HostVerify`, `HostCheck`, `HostPublish`, `HostFfPush`, `HostOid`,
`HostReply`, `HostLog`) emit when the step starts; `HostPublish` prints
`host  publish (uncancellable)`. `host.rs` stays unaware of Control
and approval. No yokai crate dependency. No splash, no rail, no backlog view.

## Context

P5 shipped the Watch as lines. P6 added guarded stdin stops. Humans leaving a
session up need an inbox + poll clock over that same supervisor, without a
second machine and without yokai's title card / rail / sessions body.

## Why

- **One Watch.** `--headless` is the same loop as the cockpit. A second
  supervisor would drift.
- **`terminal` default.** Hours are opt-in. The issue mock's `yoru` footer is
  an hour, not v1 chrome.
- **`[r]` retries parked.** Komori parked threads are still unresolved; unparking
  them is the escape hatch. That is not yokai resume-after-abort-the-run.
- **`[x]` parks an in-flight turn.** Cancelling `run_turn` drops the adapter
  child. Persist `parked` so the next poll does not treat it as stale
  `working` forever. Verify / publish must not be cancelled mid-write.
- **ChannelApprover on the cockpit.** ratatui owns stdin. Blocking `decide` on
  `std::sync::mpsc` matches `StdinApprover` / `read_line`. Headless keeps stdin.
- **Quiet is not a victory.** Header says `QUIET` / `QUIET · N parked`. Stream
  and footer never print `done` / `complete` / `merge-ready`.
- **No tick when settled.** Last `Poll { seconds }` is copy, not a countdown,
  so idle Quiet draws near-zero CPU.

## Considered options

- **Copying yokai TUI as a crate dep** — rejected: different job (inbox +
  clock); would pull splash, rail, sessions, and yokai types into komori.
- **Defaulting `yoru`** — rejected: that is the issue mock footer; ADR-0042
  already made `terminal` the default.
- **Splash title card** — rejected: no mark besides the word `komori`; no
  motion library.
- **Wrapping verify with approval** — rejected: P6 already parked red check /
  no-commit with no publish ask.
- **Mouse hit zones / body switch** — rejected: keys only; no sessions or
  deliverable body.
- **`YOKAI_THEME` / `KOMORI_THEME` env** — rejected: launch flag and `[t]`
  only.
- **`theme` in `komori.yml`** — rejected: launch-only, like `--guarded`.
- **StdinApprover under the cockpit** — rejected: stdin is the TUI; a second
  reader would steal keys.

## Consequences

- `crates/komori` gains `tui` (`Theme` registry with `TERMINAL` first, then the
  four hour RGB palettes), clap `--theme`, Overlay `theme` from the flag,
  `watch::Control`, `persist::retry_parked`, `InboxRow.subject` / `InboxRow.reason`,
  `ChannelApprover`. `ratatui = "0.30"`. tokio stays `macros` /
  `rt-multi-thread` / `sync` / `time`. `async-trait` stays a dev-dependency.
  `dispatch.rs` still does not call `run_turn`.
- Tests: TestBackend frames; injected Control + hanging connector for abort;
  ChannelApprover Deny on publish; clap `--theme yoru`; yaml `theme:` ignored;
  `retry_parked` three parked + one halted. No live agent, no live `gh`, no
  real TTY, no network.
- Glossary terms stay in `CONTEXT.md`. This ADR holds the cockpit facts; do not
  dump chrome into the glossary.
