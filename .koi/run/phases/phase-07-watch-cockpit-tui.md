# Phase 07 — Watch cockpit TUI

Status: see this phase's heading in `BACKLOG.md` (source of truth; do not mirror tags here).

> **How-to contract** for one slice — not an essay, not a tutorial. Write it in step 3 of `next`
> (skip if the file already exists), or during `iterate` before `next`/yokai runs. Fill **Outcome** in
> `next` step 6. When the driver runs Plan → Build → Seal, this plan is the **spec** the self-correction
> loop converges against (Plan is skipped when this file is already on disk). **Explicitly out** is the
> scope guard.

## Outcome

`crates/komori` gained `tui` (`tui::run`, Theme registry with `TERMINAL` first then four hour RGB palettes) and clap `--theme` (`ThemeArg`: `terminal` / `yoru` / `yoi` / `asa` / `hiru`; Overlay `theme` from the flag only, default `terminal`; yaml `theme:` ignored). Launch: `headless = cli.headless || !stdout().is_terminal()` — headless / no TTY keeps the P5 line printer (`WatchIo { control: None, extra_approver: None }`); on a TTY `tui::run` consumes the event channel and does not also `print_event`. Layout is header · context gauge · inbox · stream · footer per DESIGN.md. Wordmark is the word `komori`. Keys: `[q]` quit-confirm (`y` leave / `n` stay) then `Control::Quit` / restore / abort Watch / exit 0 (not Halted; mid-turn leaves `working`); `[x]` `Control::Abort` only while `run_turn` is in flight (`TurnLive(true)` around that future) — persist `parked` / `aborted`, no verify, no publish; `[r]` `persist::retry_parked` (parked→unseen, keep seen version; does not wake halted/replied/working; wakes Quiet sleep); `[p]` skip Quiet sleep only; `[t]` cycles palettes in-session. Guarded TUI: `ChannelApprover` (`decide` blocks on `std::sync::mpsc`); `y`/`n` via `parse_line` on `Awaiting`; quit-confirm owns `y`/`n` while open. Headless guarded keeps `StdinApprover`. Autonomous never calls `decide`. `InboxRow.subject` is first body line truncated to 72 (TUI-only; headless lines stay id/path/state). Glyphs `○●·░×`. Stream cap 300 / 256 KiB; Usage is side-band gauge; `host  ff-push` / `host  reply`; never `done` / `complete` / `merge-ready`; default frame has no `yoru`. `ratatui = "0.30"`. No tachyonfx, no yokai crate dep, no kitsune / rail / backlog. `host.rs` signatures unchanged. `dispatch.rs` still has no `run_turn`. ADR-0008 accepted. Tests: TestBackend frames; injected Control + hanging connector for abort; ChannelApprover Deny on publish; clap `--theme yoru`; yaml `theme:` ignored; `retry_parked` three parked + one halted. No live agent, no live `gh`, no real TTY. Full bar green: `10-fmt.sh`, `20-clippy.sh`, `30-test.sh`.

## Goal & scope

**In scope:** A ratatui **watch cockpit** that is a `SupervisorEvent` view over the existing
Watch (`step_once` / `run_watch`). Same supervisor as `--headless` lines. Layout
and tokens from `.koi/run/DESIGN.md`: header · context gauge · inbox · stream ·
footer. Default theme **terminal**. Hours via `--theme` / `[t]` only. Keys
`[q]` `[x]` `[r]` `[p]` `[t]`. Guarded TUI binds `y`/`n` to the existing
`Approver` seam (stdin stays with headless). No kitsune, no phase rail, no
backlog, no yokai crate dep.

Human-facing chrome obeys `.koi/run/DESIGN.md` (quiet is not `done` /
`merge-ready`; default hour is not `yoru`; host lines `host  ff-push` /
`host  reply`; parked count in the QUIET header; wordmark is the word
`komori`).

1. **Launch branch.** Match yokai `main.rs`: `headless = cli.headless ||
   !stdout().is_terminal()`. Headless (or no TTY) keeps today's line printer.
   Else `tui::run` consumes the event channel — do not also `print_event`.
   Bare `komori <n>` on a TTY is the cockpit (autonomous still does not ask).
   `--headless` is the same machine as lines, not a second Watch.
2. **`--theme`.** Clap `ValueEnum`: `terminal` / `yoru` / `yoi` / `asa` /
   `hiru`. Launch-only: not a `komori.yml` key, not copied by `--inherit-koi`,
   not persisted. Overlay grows `theme` from the flag only (default
   `terminal` when omitted). `[t]` cycles the registry in-session and snaps.
   Yaml `theme:` is ignored. No `YOKAI_THEME` / `KOMORI_THEME` env.
3. **Module.** `crates/komori/src/tui.rs` (split only if the file is unwieldy).
   Re-export `tui::run` from `lib.rs`. Copy **shape** from
   `crates/yokai/src/tui.rs`: `Theme` + `THEMES` (`TERMINAL` first, then the
   four hour palettes' RGB from yokai L186–303 and `TERMINAL` ANSI from
   L307–334), `ratatui::init` / `restore`, event apply, TestBackend tests.
   Do **not** copy kitsune/mascot/deliverable/sessions/`[w]`/tachyonfx/mouse
   hit zones. Strip yokai act names (`plan`/`build`/`seal`) from comments and
   type names in this crate — map DESIGN roles onto the palette fields
   (working/turn = magenta / hour accent; host/tool = cyan; halt = red;
   parked = yellow / amber; quiet = green / jade; mute = dark gray).
4. **Layout.** Vertical split, thin bordered blocks, no drop shadow, no
   splash. Header: `komori · agent · model · $cost · PR #n · status` with
   status `WORKING` / `QUIET` / `QUIET · N parked` (omit parked clause when
   N is 0) — same facts as `format_header`. Wordmark is solid magenta on
   `terminal` (not a kitsune glyph). Gauge strip under the header: live
   context from `ProgressEvent::Usage { used, size }` / `ContextWindow
   { size }` as **side-band** (drives `LineGauge`, never enters the stream).
   Empty gauge at 0 until a reading. Terminal theme uses Green / Yellow /
   Red stops at 0.70 / 0.85 (`CTX_WARN` / `CTX_ALERT`); hours lerp yokai
   `gauge_lo/mid/hi`. Inbox pane is the first body you read (replaces yokai
   phase list + rail). Stream is the live turn, or idle watching when Quiet.
   Footer: launch word (`autonomous` / `guarded`) · keys · last `Poll
   { seconds }` (not a per-frame countdown) · cost. Guarded + current
   `Awaiting` adds `y approve · n deny` on that stop.
5. **Inbox rows.** Grow `InboxRow` with `subject: String` — first line of
   `ClassifiedThread.version.body`, trimmed, truncated to 72 chars, no
   wrapping. Headless `format_event` / `print_event` stay id / path / state
   (do not churn P5 line tests). TUI paints one row: glyph + path + subject.
   Glyphs (TUI only): `○` unseen, `●` working, `·` replied, `░` parked, `×`
   halted (fail color). Unresolved-only list is whatever `classify` already
   emitted.
6. **Stream.** Attributed left rail + source glyphs (agent prose, thought,
   tool, file, host). Map `SupervisorEvent::Progress` like yokai `entry_line`
   (no act banners, no judge, no sensor). `HostFfPush` / `HostReply` are cyan
   host lines (`host  ff-push` / `host  reply`). `Parked` / `Replied` /
   `Halted` / `Watching` are status lines. Soft cap 300 entries / 256 KiB
   (evict oldest); wipe the in-memory stream when a new working thread
   starts (Header `WORKING` after Quiet, or a new `Inbox` working id). Scroll
   the stream with ↑/↓/PgUp/PgDn. Never label Quiet `done` / `complete` /
   `merge-ready`.
7. **Keys (escape hatches + reframes only).** No pacing of the Watch.
   - `[q]` / Esc: quit-confirm popup (`y` leave / `n` stay). Confirmed →
     `Control::Quit`, `ratatui::restore`, abort the Watch task, process exit
     0 (not Halted). Mid-turn quit drops the `run_turn` future and leaves
     `working` (same as a crash; next launch picks stale Working).
   - `[x]`: `Control::Abort` **only** while `run_turn` is in flight. Cancel
     that future (tori drops the adapter child). Persist `parked` /
     `aborted`, no verify, no publish, `Progressed`. Footer hides `[x]` when
     Quiet / no live turn.
   - `[r]`: `Control::RetryParked`. Every watch-file record in `parked` →
     `unseen` (keep `seen_comment_id` / `seen_updated_at`). Do **not** wake
     `halted` / `replied` / `working`. Count 0 is a no-op. If the Watch is
     in the Quiet sleep, also wake (`PollNow`) so the retry is not delayed
     `poll` seconds.
   - `[p]`: `Control::PollNow` — skip the Quiet sleep only. Ignore during a
     turn / verify / publish.
   - `[t]`: cycle `THEMES`, snap immediately. TUI-only; no Control; do not
     write config.
   - Guarded `Awaiting`: `y`/`Y` Approve, `n`/`N` Deny via `parse_line`
     (same as headless). Quit-confirm owns `y`/`n` while open. Do not send
     Approve on a stray `y` when not awaiting.
8. **Control + Approver wiring.** Komori-owned `watch::Control::{Abort,
   RetryParked, PollNow, Quit}` — not yokai's `Resume`. `run_watch` takes
   `Option<UnboundedReceiver<Control>>` (headless / existing tests: `None`,
   never recv). Quiet sleep is `tokio::select!` sleep vs Control. `step_once`
   selects **only around `run_turn`** for Abort/Quit so persist-on-abort
   still runs; do not cancel `verify` / `publish`. TUI guarded: a
   `ChannelApprover` (`Approver::decide` stays sync; blocks on
   `std::sync::mpsc` like `StdinApprover` blocks on `read_line`). TUI task
   sends `Decision` on `y`/`n`. Headless guarded keeps `StdinApprover`.
   Autonomous still `None`. Do not call `StdinApprover` when the cockpit
   owns stdin. `host.rs` stays unaware of Control and approval.
9. **Helper.** `retry_parked(watch: &mut WatchFile) -> usize` in persist or
   watch: count of records flipped parked→unseen; caller `persist::save`s.
   Matching version then keeps `unseen`, so `next_thread` can pick it.
10. **Motion / CPU.** No tachyonfx, no kitsune splash, no dissolves. Post-draw
    snaps (`[t]`, gauge, inbox). Settled Quiet parks with **no tick**
    (near-zero CPU). Poll copy updates when a `Poll` event actually arrives.
11. **Deps.** `ratatui = "0.30"` (same as yokai). No `tachyonfx`. No yokai
    crate dep. `tokio` stays `macros` / `rt-multi-thread` / `sync` / `time`
    (not `full`). `async-trait` stays a **dev-dependency**. Git / `gh` stay
    `std::process::Command`. `dispatch.rs` still must not call `run_turn`.
12. **ADR-0008** at `crates/komori/docs/adr/0008-watch-cockpit-tui.md`:
    six-section outline from CONTEXT › Deliverable spec model. Decision
    facts: TUI is a `SupervisorEvent` view; header · gauge · inbox · stream
    · footer; default `terminal`; `--theme` / `[t]` hours; keys `[q]` `[x]`
    `[r]` `[p]` `[t]`; `[r]` retries parked (not yokai resume); `[x]` parks
    an in-flight turn; guarded `y`/`n` on `Awaiting`; `--headless` or no TTY
    is lines; no kitsune / rail / backlog; no yokai dep. Considered: copying
    yokai TUI as a crate dep; defaulting `yoru`; kitsune splash; wrapping
    verify; mouse/`[w]`; env theme; putting `theme` in `komori.yml`;
    StdinApprover under the cockpit.
13. **Tests in the crate.** `ratatui::{backend::TestBackend, Terminal}` —
    construct UI state, `apply_event`, draw, assert buffer text. Injected
    `Control` + hanging `AgentConnector` for abort. Injected `Approver` +
    existing fake connector + `Gh.program` stay for Watch. No live agent,
    no live `gh`, no real TTY, no network.

**Explicitly out:**

- Kitsune splash, Kitsune header glyph, tachyonfx, mascot, a komori mark
  other than the word `komori`. Phase rail, backlog, sessions view,
  deliverable view, `[w]` body switch, mouse capture / clickable chips.
- Defaulting the hour to `yoru`. Persisting theme to `komori.yml` /
  `.koi/run/config.yml`. `YOKAI_THEME` / `KOMORI_THEME`. Fifth hour.
- Yokai crate dependency. Copy-pasting `crates/yokai/src/tui.rs` wholesale
  (6689 lines) or adding komori types to `crates/yokai` / `crates/tori`.
- Changing `host::verify` / `publish` / `verify_then_publish` signatures.
  Wrapping verify with approval. Scanning sensors in `host.rs`.
  `resolveReviewThread`. Force-push. Reply on a local-only commit.
  Auto-resolve. Claiming a thread was "fixed."
- Changing `inbox::classify`, checkout resolve / worktree dest / lock steal,
  `dispatch::assemble_prompt` / `turn_request` / `eligible_for_dispatch`.
  `bind_live_session` / `auth_probe`. Resuming ACP sessions.
- Yokai `[r]` meaning (resume after abort-the-run). Komori `[r]` retries
  **parked threads only**. Do not unhalt. Do not invent a `denied` state.
- Putting `theme` / `guarded` in `komori.yml` or inheriting them from
  `--inherit-koi`. Conflating `--permission deny-all` with launch mode.
  Changing yokai `--guarded` (gated-phase halt).
- `--once`, `--max-tokens`, `--host` / sandbox, `--working-folder`,
  `--branch`, `--url`. Pagination. Conversation-tab issue comments.
  Parallel turns / extra worktrees. Daemon / launchd / systemd. Exiting
  because the inbox is quiet.
- Live countdown in the footer (would keep a tick). Per-frame poll clock.
  Printing `done` / `complete` / `merge-ready` anywhere in chrome.
- CI babysitting, rebase, merge, site MDX. Rewriting yokai ADR-0005 /
  ADR-0039 / ADR-0042. Using yokai/junji **phase**, **gate**, **contract**,
  or **Build** in komori crate docs or type names (this junji plan file may
  use them about *this* slice).

## Port from / change

- [getkoi/koi#51](https://github.com/getkoi/koi/issues/51) — TUI section:
  inbox + watch clock; glyphs `○●·░`; keys `q` `x` `r` `p`; `--headless` is
  the same supervisor. CONTEXT / DESIGN win over the mock's `yoru` footer.
- `.koi/run/DESIGN.md` — binding: atmosphere, color table, layout, glyphs,
  keys `[q]` `[x]` `[r]` `[p]` `[t]`, do/don't (no kitsune/rail/backlog;
  quiet is not done; default `terminal`).
- `.koi/run/CONTEXT.md` L72–74 (TUI cousin), L93 (modes), L104 (TUI locked
  decision), L111–113 (DESIGN contract).
- `.koi/run/PLAN.md` L59–60, L73–76 — yokai cousin, `yoru`-as-default
  fights ADR-0042; Quiet never says `done`.
- Carry-forward: until now the line printer always runs; P7 is
  `!headless && tty`; `[r]` retries parked (not implemented in P6);
  `--theme` was out; no ratatui yet; `SupervisorEvent::Awaiting(Stop)`.
- `crates/yokai/src/tui.rs` — **shape only**: L1–29 (cockpit vs splash),
  L133–367 (Theme / `THEMES` / `resolve_theme_hour`), L307–334 (`TERMINAL`),
  L186–303 (hour RGB), L2478–2521 (gauge ratio/color), L2529– (stream
  glyphs), L3044–3113 (header + gauge, skip kitsune column), L4501–4619
  (`run` loop: drive task + event apply + idle no-tick), L4338–4399 (keys;
  drop `[w]` / Resume). Do not port splash, `[w]`, mouse, deliverable.
- `crates/yokai/src/main.rs` L68–70, L81–108, L135, L174–177 — `--headless`
  or no TTY → lines; `--theme` ValueEnum. Do not port `--guarded` meaning,
  sandbox, `--once`.
- `crates/yokai/docs/adr/0042-terminal-theme.md` — registry, default
  `terminal`, `[t]` first press → yoru, named ANSI, theme not in config.
- `crates/yokai/docs/adr/0004-autonomous-by-default.md` — cockpit is
  escape hatches, not pacing. Komori `[r]` is retry parked, not yokai
  resume.
- `crates/yokai/docs/adr/0008-attributed-tui-stream-and-effects.md` —
  attributed stream, Usage side-band gauge, splash-only motion (komori:
  **no** splash).
- `crates/yokai/docs/adr/0025-bounded-tui-stream-memory.md` — 300 lines /
  256 KiB (wipe on new working thread, not "phase").
- `crates/komori/src/watch.rs` — `SupervisorEvent`, `InboxRow`,
  `format_header` / `format_event` / `print_event`, `run_watch`,
  `step_once` (`run_turn` select). Add `Control`; optional rx; grow
  `InboxRow.subject`.
- `crates/komori/src/{main,cli,approval,lib}.rs` — launch branch, `--theme`,
  ChannelApprover, re-exports.
- `crates/komori/docs/adr/0006-watch-loop-headless-and-config.md` —
  `--headless` is the supervisor; P7 is the view. Next ADR is `0008-`.
- `crates/komori/docs/adr/0007-guarded-dispatch-and-publish.md` — TUI binds
  keys to `Awaiting`; do not change the two stops.
- `crates/komori/CONTEXT.md` — no glossary dump of chrome; do not add
  yokai **phase** / **gate** / **contract** / **Build**.
- Exemplar ADR outline: `crates/komori/docs/adr/0007-guarded-dispatch-and-publish.md`.
- `crates/tori/src/native_acp.rs` L147–149 — cancelling `run_turn` drops the
  adapter child. Call, do not edit tori.

## Approach

1. Read the Port-from files. Confirm: view not a second machine; DESIGN
   tokens; default `terminal`; keys; `[r]` = unpark; `[x]` = cancel turn +
   park; no kitsune/tachyonfx/yokai dep.
2. Add `ratatui = "0.30"` to `crates/komori/Cargo.toml`. Add `tui` module
   with Theme registry (copy palettes), layout, `apply_event`, input,
   `run`. Grow clap `--theme` + Overlay. `main`: TTY branch; TUI gets
   ChannelApprover when guarded; headless keeps printer + StdinApprover.
3. Teach Watch: `Control`, optional rx, Quiet-sleep select, `run_turn`
   select for Abort/Quit, `retry_parked`, `InboxRow.subject`. Headless
   `run_watch(..., None)` must keep P5/P6 tests green.
4. Write ADR-0008 with the six sections. Do not add TUI jargon to the
   glossary beyond existing terms (Watch / Inbox / Quiet / Guarded).
5. Tests (must-now):
   - TestBackend: Header contains `komori`, `WORKING` or `QUIET · N parked`;
     buffer does not contain `done` / `complete` / `merge-ready`; default
     theme name is `terminal` (not `yoru`).
   - Inbox glyphs `○` / `●` / `·` / `░` on applied `Inbox` rows; subject
     first line visible; path visible.
   - Apply `HostFfPush` / `HostReply` → stream contains `host  ff-push` /
     `host  reply`. Apply `Usage` → gauge ratio changes; that event is not
     a stream essay.
   - `[t]` advances theme; hour name appears (e.g. `yoru`) only after a
     cycle, not on a fresh default state.
   - Footer lists `q` `x` `r` `p` `t`. Quiet frame omits a live `[x]`
     (or `[x]` is a no-op with no Abort sent).
   - `retry_parked`: three parked + one halted → parked become unseen,
     halted unchanged. Matching version stays unseen so a following
     `classify` + `next_thread` can pick it.
   - Abort: hanging `run_turn` + `Control::Abort` → thread `parked`
     (`aborted`), `run_turn` not left running, no `addPullRequestReviewThreadReply`,
     no push.
   - Guarded TUI seam: ChannelApprover Deny on Publish → same P6 deny
     publish assertions; `y`/`n` `parse_line` reused. Autonomous TUI path
     never calls `decide`.
   - Clap parses `komori 142 --theme yoru`. Default theme is terminal.
     Yaml `theme: yoru` does not set Overlay. `--headless` still prints
     lines (existing printer tests). Production `dispatch.rs` still
     contains no `run_turn`. Crate files still have no yokai dep.
   Then the full bar.

## Risks & mitigations

- **StdinApprover + ratatui share stdin** → TUI uses ChannelApprover;
  headless only uses StdinApprover.
- **`[r]` does nothing because classify keeps parked** → write `unseen`
  into the record; matching version keeps that persisted state; test it.
- **Abort cancels `step_once` before persist** → select only around
  `run_turn`; park then return Progressed.
- **Quit during `decide` deadlocks** → aborting the Watch task drops
  `decide`; TUI restore still runs in the UI task.
- **Footer countdown burns CPU** → store last `Poll.seconds`; no tick
  when settled.
- **Copying yokai TUI** → new file, DESIGN layout only; no kitsune, no
  `[w]`, no tachyonfx; grep the new module for `kitsune` / `phase rail` /
  `backlog` / `Build`.
- **Default yoru leak** → TestBackend default frame must not contain
  `yoru`; ADR considered-options names the mock footer.
- **Glossary leak** → grep new crate files for `phase` / `gate` /
  `contract` / `Build` / `babysit` / `done` as a state name before sealing.
- **P5 line tests churn** → do not change headless `format_event` inbox
  shape; subject is TUI-only on the struct.
- **LineGauge panic outside 0..=1** → clamp like yokai `ctx_ratio`.
- **Blocking `decide` on the tokio worker** → same P6 acceptance; TUI
  loop is a separate task so keys still flow.

## Tests & parity gate

Passing means the slice tests above are green **and**:

- `bash .koi/sensors/10-fmt.sh` — `cargo fmt --all -- --check`
- `bash .koi/sensors/20-clippy.sh` — `cargo clippy --all-targets -- -D warnings`
- `bash .koi/sensors/30-test.sh` — `cargo test` (workspace, including new komori tests)

No live GitHub, no live agent. `cargo test -p komori` must not require `gh`,
`node`, `cursor-agent`, a TTY, or network.

## Acceptance checklist

- [x] Cockpit is a `SupervisorEvent` view (`!headless && tty`): header ·
      gauge · inbox · stream · footer per DESIGN.md. Default `terminal`.
      Keys `[q]` `[x]` `[r]` `[p]` `[t]`. `[r]` retries parked; `[x]`
      parks an in-flight turn; `[p]` skips Quiet sleep. Guarded `y`/`n`
      on `Awaiting`. `--headless` / no TTY still prints lines.
- [x] No kitsune, no phase rail, no backlog, no yokai crate dep, no
      tachyonfx. Quiet chrome never says `done` / `merge-ready`. ADR-0008
      uses the six-section outline.
- [x] Full verification bar exits 0 (language gates + repo gates).
- [x] Backlog compacted (this phase `[done]`; carry-forward updated); committed per standing overrides.
