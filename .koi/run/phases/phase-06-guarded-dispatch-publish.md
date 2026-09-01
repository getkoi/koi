# Phase 06 — Guarded dispatch + publish

Status: see this phase's heading in `BACKLOG.md` (source of truth; do not mirror tags here).

> **How-to contract** for one slice — not an essay, not a tutorial. Write it in step 3 of `next`
> (skip if the file already exists), or during `iterate` before `next`/yokai runs. Fill **Outcome** in
> `next` step 6. When the driver runs Plan → Build → Seal, this plan is the **spec** the self-correction
> loop converges against (Plan is skipped when this file is already on disk). **Explicitly out** is the
> scope guard.

## Outcome

`crates/komori` gained `approval` (`Stop::{Dispatch { id, path }, Publish { id, produced_commit, body }}`, `Decision::{Approve, Deny}`, `Approver`, `StdinApprover`, `parse_line`, `require_tty`, `decide_from`) and clap `--guarded` (bool, default off; launch-only). Overlay `guarded` copies the flag; yaml `guarded:` is ignored. `StepInput` carries `guarded` plus `approver: Option<&dyn Approver>`; `run_watch` constructs `StdinApprover` only when guarded — autonomous never calls `decide` or reads stdin. After bot skip / attempt cap / cost ceiling, guarded asks **dispatch** before `attempt += 1` / `working` / `run_turn` (deny parks `denied dispatch`, attempt unchanged) and **publish** after `host::verify` Ready before `host::publish` (one approval covers ff-push and reply; deny parks `denied publish` with no push/reply and does not reset HEAD). Watch helper `verify_then_maybe_publish` copies P3 record writes; `host::verify` / `publish` / `verify_then_publish` signatures are unchanged. Verify is not wrapped: red check / no-commit / empty reply still park with no publish ask. No TTY at a stop is Halted (`no TTY for guarded approval`) — not Approve, not silent park-as-deny; TTY is checked at the stop, so a quiet guarded Watch with no TTY may keep polling. `y`/`yes` → Approve; `n`/`no`/empty/other successful read → Deny; EOF/read error → Halted. `SupervisorEvent::Awaiting(Stop)`; headless lines `guarded  dispatch  <id>` / `guarded  publish  <id>` (two spaces after `guarded`); never `done` / `complete` / `merge-ready` / `yoru`. Deny persists `parked` so a second `step_once` is Quiet. No TUI, no yokai crate dep, no new crates. ADR-0007 accepted. Tests: injected `Approver` + fake `AgentConnector` + `Gh.program` + temp git repos. Deny publish leaves origin SHA unmoved and omits `addPullRequestReviewThreadReply`; deny dispatch leaves `run_turn` count 0; autonomous `decide` count is 0; red check / empty reply under guarded have no Publish stop. No live agent, no live `gh`, no real TTY. Full bar green: `10-fmt.sh`, `20-clippy.sh`, `30-test.sh`.

## Goal & scope

**In scope:** Launch mode `--guarded` on the existing Watch loop. Two human stops:
approve **dispatch** (before `run_turn`) and approve **publish** (push + reply as
**one** stop, after verify is Ready). Headless reads stdin. No TTY at a stop
fails closed (Halted — do not auto-approve). Bare `komori <n>` stays
autonomous: dispatch → verify → publish with **no** stdin wait. Deny parks.
P7 is still a `SupervisorEvent` view; this slice prints lines and reads stdin.

Human-facing lines obey `.koi/run/DESIGN.md` (header WORKING / QUIET · N parked;
`host  ff-push` / `host  reply`; guarded approve/deny on the current stop; never
call quiet `done` or `merge-ready`; default theme is terminal — do not print
`yoru`). Footer chrome and `[q]` `[x]` `[r]` `[p]` `[t]` are P7.

1. **Flag.** Clap `--guarded` (bool, default off). Launch-only: not a
   `komori.yml` key, not copied by `--inherit-koi`, not implied by
   `--permission`. Overlay grows `guarded: bool` from the flag only. A yaml
   `guarded:` value is ignored (extra keys already ignored). `--permission`
   stays the agent tool axis (`approve-all` / `approve-reads` / `deny-all`).
   Yokai's `--guarded` (halt at `[gated]` phases) is the **name** only — do
   not copy that meaning.
2. **Two stops, fixed order.** After bot skip / attempt cap / cost ceiling
   (those still short-circuit with no ask):
   - **Dispatch stop** (guarded only): ask **before** `attempt += 1`, before
     `state = working`, before `run_turn`. Approve → existing P5 turn path.
     Deny → persist `parked` for that comment version, `attempt` unchanged,
     no turn, `StepOutcome::Progressed`.
   - **Publish stop** (guarded only): **after** `host::verify` returns
     `Ready`, **before** `host::publish`. One approval covers ff-push **and**
     thread reply. Deny → persist `parked`, do not push, do not reply. Approve
     → `publish` then Replied as today. Do **not** wrap verify: red check /
     no-commit still Park from verify with no publish ask. Empty reply / turn
     error still park before verify (no publish ask).
3. **Autonomous.** `guarded == false` (default): do not call the approver, do
   not read stdin, do not emit an awaiting-approval event. Existing P5
   `step_once` tests must keep passing without an interactive Approver.
   `run_watch` must not wait on stdin when autonomous.
4. **Headless stdin.** When `guarded` and a stop is reached: if
   `std::io::stdin().is_terminal()` is false → **Halted** (`no TTY for
   guarded approval` or equivalent; `checkout::Halted` through anyhow). Do
   not auto-approve. Do not silently park-as-deny on a missing TTY (that
   would mass-park every unseen thread). Check TTY **at the stop**, not at
   overlay: a quiet guarded Watch with no TTY may keep polling. On a TTY:
   print the DESIGN-obedient prompt, flush, read one line.
   - `y` / `yes` (trim, ASCII case-insensitive) → Approve.
   - `n` / `no` → Deny.
   - Any other successful read (including empty) → Deny (fail closed toward
     not dispatching / not publishing).
   - EOF or read error → Halted (cannot get an answer).
5. **Approver seam (testable).** Trait + types in a small `approval` module
   (re-export from `lib.rs`): `Stop::{Dispatch { id, path }, Publish { id,
   produced_commit, body }}`, `Decision::{Approve, Deny}`,
   `Approver::decide(&self, stop) -> Result<Decision>`. Production
   `StdinApprover` does the TTY check + prompt + `read_line`. Tests inject a
   fake that records stops and returns scripted decisions — no real stdin, no
   TTY requirement. `StepInput` carries `guarded: bool` and
   `approver: &'a dyn Approver` (or `Option`; unused when `guarded` is
   false). `host.rs` stays unaware of approval. Do not change `verify` /
   `publish` / `verify_then_publish` signatures.
6. **Watch split.** In `step_once`, after a non-empty reply, call `verify`
   then (maybe) `publish` instead of one `verify_then_publish` so the publish
   stop fits between them. Copy Replied / Parked / Halted record writes from
   `verify_then_publish` (same fields, same meanings). Autonomous may use
   this same split with no ask. Leave `verify_then_publish` in `host` for
   P3 tests. Persist deny as `parked` with a reason (`denied dispatch` /
   `denied publish`). Do not invent a new thread state. Do not reset HEAD on
   deny-publish (local commit may remain).
7. **Events / lines.** Add komori-owned `SupervisorEvent` variant(s) for the
   current stop (`AwaitingDispatch` / `AwaitingPublish`, or one `Awaiting`
   with a `Stop`). Headless `format_event` / `print_event`:
   `guarded  dispatch  <id>` and `guarded  publish  <id>` (two spaces after
   `guarded`, same family as `host  ff-push`). Publish prompt may print the
   reply body (that stop is where the human reads the draft). Never `done` /
   `complete` / `merge-ready`. Do not print `yoru`. P7 binds keys to these
   events; this slice does not.
8. **Busy-loop guard.** Deny must persist `parked` (not leave `unseen`).
   `run_watch` does not sleep on `Progressed`; leaving the thread unseen
   would re-ask immediately. Parked returns to unseen only on a new comment
   version (existing classify). P7 `[r]` retries parked — do not implement
   `[r]` here.
9. **ADR-0007** at
   `crates/komori/docs/adr/0007-guarded-dispatch-and-publish.md`: six-section
   outline from CONTEXT › Deliverable spec model. Decision facts: `--guarded`
   is approve-before-dispatch and approve-before-publish (push+reply one
   stop); not yokai's gated-phase halt; `--permission` is tools; headless
   stdin or Halted if no TTY; deny parks; verify is not wrapped; autonomous
   does not wait on stdin; flag is launch-only. Considered: wrapping verify;
   auto-approve when stdin is not a TTY; leaving deny as unseen; putting
   `guarded` in `komori.yml`; conflating `--permission deny-all` with
   launch mode; TUI keys in this slice.
10. **Deps.** No new crates. No ratatui. `std::io::IsTerminal` on stdin. No
    yokai crate dep. `dispatch.rs` still must not call `run_turn`. Git / `gh`
    stay `std::process::Command`.
11. **Tests in the crate.** Injected `Approver` + existing fake
    `AgentConnector` + `Gh.program` + temp git repos. Gate of this slice:
    deny publish skips push and reply; autonomous path unchanged (checklist
    below). No live agent, no live `gh`, no network.

**Explicitly out:**

- TUI / watch cockpit, ratatui, hours, `[q]` `[x]` `[r]` `[p]` `[t]`, glyphs
  `○●·░`, context gauge, kitsune, phase rail, backlog, footer chrome. P7
  consumes `SupervisorEvent` (including the new awaiting variants) and binds
  approve/deny keys. Do not default the hour to `yoru`. Do not add `--theme`.
- Changing yokai `--guarded` (gated-phase halt) or adding komori types to
  `crates/yokai` / `crates/tori`.
- Wrapping **verify** with an approval. Red check / no-commit still park
  inside `verify` with no publish stop. Do not ask before the check runs.
- Auto-approve when stdin is not a TTY. Silent park-as-deny on missing TTY.
  Waiting on stdin in the autonomous path.
- A new thread state (`denied`, `skipped`, `rejected`). Deny is `parked`.
  Do not Halt on an explicit `n` (that is Deny → park).
- Putting `guarded` in `komori.yml` or inheriting it from `.koi/run/config.yml`.
  Conflating `--permission deny-all` with `--guarded`.
- Changing `host::verify` / `publish` / `verify_then_publish` signatures.
  Scanning sensors inside `host.rs`. `resolveReviewThread`. Force-push.
  Reply on a local-only commit. Auto-resolve.
- Changing `inbox::classify`, checkout resolve / worktree dest / lock steal,
  `dispatch::assemble_prompt` / `turn_request` / `eligible_for_dispatch`, or
  attempt accounting on deny-dispatch (attempt stays unchanged). Do not
  increment `attempt` again after the turn.
- Changing overlay keys other than adding `guarded` from the flag.
  `--once`, `--max-tokens`, `--host` / sandbox, `--working-folder`,
  `--branch`, `--url`.
- Pagination, conversation-tab issue comments, parallel turns / extra
  worktrees, `bind_live_session`, resuming ACP sessions, daemon /
  launchd / systemd, exiting because the inbox is quiet.
- Claiming a thread was "fixed." CI babysitting. Rebase. Merge. Site MDX.
  Rewriting yokai ADR-0005 / ADR-0039.
- Using yokai/junji **phase**, **gate**, **contract**, or **Build** in komori
  crate docs or type names (this junji plan file may use them about *this*
  slice).

## Port from / change

- [getkoi/koi#51](https://github.com/getkoi/koi/issues/51) — TUI "no
  step/approve choreography" is the **autonomous** default. CONTEXT wins:
  `--guarded` is the asking mode (two stops). CLI table has no `--guarded`;
  add the flag here. Locked: TUI is a thin view over a headless state
  machine; `--headless` is the same supervisor as lines.
- `.koi/run/CONTEXT.md` L35–46 (Dispatch / Publish), L63–68 (Autonomous /
  Guarded — not yokai's gated halt), L93 (modes: approve before dispatch and
  before publish; `--permission` is tools), L97 (host posts after verify and
  after publish approval when guarded).
- `.koi/run/DESIGN.md` L41–50, L55–56, L66–76 — footer adds approve/deny on
  the current stop; no step/approve choreography **except** the two guarded
  approvals; `host  ff-push` / `host  reply`; quiet is not `done`; default
  `terminal`.
- `.koi/run/PLAN.md` L23–24, L43–45, L55–58, L75 — `--guarded` is the family
  word; push+reply one approval; refuse dispatch and refuse publish.
- Carry-forward: P6 wraps **publish** (not verify); autonomous `run_watch`
  must not wait on stdin; no `--guarded` until this slice.
- `crates/komori/src/watch.rs` — `step_once` (bot skip → attempt cap → cost
  → bump/working/turn → `verify_then_publish` today); `Overlay`;
  `StepInput`; `SupervisorEvent`; `format_event` / `print_event`;
  `run_watch`. Insert stops; split verify vs publish.
- `crates/komori/src/host.rs` `verify` / `publish` / `verify_then_publish`
  (P3 record writes) — call, do not reimplement; do not add Approver here.
- `crates/komori/src/cli.rs` — add `--guarded` beside `--headless`.
- `crates/komori/src/main.rs` — pass production `StdinApprover` into
  `run_watch` when `overlay.guarded`; autonomous passes through with
  `guarded = false` and must not read stdin.
- `crates/yokai/src/main.rs` L48–50 — clap `--guarded` **shape** (long bool).
  Do not port `allow_gated: !a.guarded` or phase-halt strings.
- `crates/komori/docs/adr/0004-host-verify-and-publish.md` — publish is one
  unit; this slice asks once before that unit.
- `crates/komori/docs/adr/0006-watch-loop-headless-and-config.md` —
  `--permission` is tools, not launch mode; autonomous default. Next ADR is
  `0007-`.
- Exemplar ADR outline: `crates/komori/docs/adr/0006-watch-loop-headless-and-config.md`.

Do not open `crates/yokai/src/tui.rs` except to confirm P7 still owns chrome
(header/gauge/inbox/stream/footer, including guarded footer keys).

## Approach

1. Read the Port-from files. Confirm: two stops; wrap publish not verify;
   deny parks; no TTY Halted at the stop; autonomous does not touch stdin;
   DESIGN lines; no TUI.
2. Add `approval` module (Stop, Decision, Approver, line parser, TTY check,
   `StdinApprover`). Re-export from `lib.rs`. Grow clap `--guarded`. Overlay
   copies the flag only.
3. Teach `step_once`: dispatch ask after caps / before attempt bump; after
   a non-empty reply, `verify` then publish-ask then `publish`. Emit awaiting
   events; map them in `format_event`. `run_watch` / `main` wire
   `StdinApprover` only when guarded. Grow `Fixture::input` / `StepInput`
   with `guarded` + approver (default autonomous in existing tests).
4. Write ADR-0007 with the six sections. Do not dump the two stops into the
   glossary (terms already exist).
5. Tests (must-now):
   - Guarded + deny **publish**: `run_turn` ran, thread `parked`, mock `gh`
     log has no `addPullRequestReviewThreadReply`, origin SHA did not move
     (no `git push` of that commit). Approver saw a `Publish` stop.
   - Guarded + deny **dispatch**: `run_turn` count 0, `parked`, `attempt`
     unchanged (0). No `Publish` stop. Second `step_once` is Quiet (not an
     immediate re-ask).
   - Guarded + approve both: Replied, push + reply, same as today's happy
     path. Approver saw Dispatch then Publish.
   - Autonomous (`guarded = false`): existing same-body / red-check tests
     still pass; fake Approver `decide` count is 0 (or approver is unused).
   - Red check under guarded: parks with no publish stop (verify Park, no
     `Publish` decide, no push / no reply).
   - Empty reply under guarded: parks with no publish stop.
   - No TTY helper: `decide` on a non-terminal stdin path returns Halted;
     no publish. Unit-test the TTY check + `parse_line` (`y`/`yes` /
     `n`/`no` / empty / other) without a real terminal.
   - Clap parses `komori 142 --guarded --headless`. Default `guarded` is
     false. Yaml `guarded: true` does not set `Overlay.guarded`.
   - Production `dispatch.rs` still contains no `run_turn`. Headless
     awaiting lines contain `guarded  dispatch` / `guarded  publish` and do
     not contain `done` / `yoru`.
   Then the full bar.

## Risks & mitigations

- **Deny left unseen busy-loops** → persist `parked` on both denies; test
  a second `step_once` is Quiet.
- **Publish ask wraps verify** → call `verify` first; red-check test asserts
  zero `Publish` decides.
- **Autonomous hangs on stdin in CI** → `guarded == false` never calls
  `decide`; P5 tests stay the default.
- **No TTY auto-approves in a pipe** → Halted at the stop, not Approve.
  Test the helper, not a live pipe.
- **No TTY silently parks every thread** → Halted, not Deny. Distinct from
  explicit `n`.
- **`verify_then_publish` drift** → copy the record writes in one watch
  helper; host tests still cover `verify_then_publish`.
- **Attempt burned on denied dispatch** → ask before `attempt += 1`; test
  attempt stays 0.
- **TUI scope creep** → no ratatui; events + stdin only. DESIGN cited for
  **lines**.
- **`--permission` confused with launch mode** → flag stays independent;
  ADR considered-options names this.
- **Blocking `read_line` on the tokio worker** → acceptable for this stop
  (one human wait). Do not add tokio `io-std`. Printer is a separate task;
  `StdinApprover` prints + flushes before reading so the prompt is visible
  even if the event channel lags.
- **Glossary leak** → grep new crate files for `phase` / `gate` / `contract`
  / `Build` / `babysit` / `done` as a state name before sealing.
- **Yokai meaning leak** → do not Halt because a backlog heading is
  `[gated]`; do not print "relaunch without --guarded".

## Tests & parity gate

Passing means the slice tests above are green **and**:

- `bash .koi/sensors/10-fmt.sh` — `cargo fmt --all -- --check`
- `bash .koi/sensors/20-clippy.sh` — `cargo clippy --all-targets -- -D warnings`
- `bash .koi/sensors/30-test.sh` — `cargo test` (workspace, including new komori tests)

No live GitHub, no live agent. `cargo test -p komori` must not require `gh`,
`node`, `cursor-agent`, a TTY, or network.

## Acceptance checklist

- [x] `--guarded`: approve before dispatch and before publish (push+reply
      one stop). Deny parks; deny publish does not push or reply. Headless
      reads stdin; no TTY at a stop is Halted (fail closed).
- [x] Autonomous path unchanged: no stdin wait, P5 step tests still green
      without an interactive Approver. `--permission` is still tools only.
      `--guarded` is not a yaml / inherit key.
- [x] ADR-0007 uses the six-section outline. No TUI, no yokai crate dep, no
      live agent / `gh`. Lines obey DESIGN.md.
- [x] Full verification bar exits 0 (language gates + repo gates).
- [x] Backlog compacted (this phase `[done]`; carry-forward updated); committed per standing overrides.
