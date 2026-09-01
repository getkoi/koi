# Phase 05 — Headless supervisor loop

Status: see this phase's heading in `BACKLOG.md` (source of truth; do not mirror tags here).

> **How-to contract** for one slice — not an essay, not a tutorial. Write it in step 3 of `next`
> (skip if the file already exists), or during `iterate` before `next`/yokai runs. Fill **Outcome** in
> `next` step 6. When the driver runs Plan → Build → Seal, this plan is the **spec** the self-correction
> loop converges against (Plan is skipped when this file is already on disk). **Explicitly out** is the
> scope guard.

## Outcome

`crates/komori` gained `watch`: `overlay` (flags, then `{invoking}/komori.yml`, then defaults; missing yaml is fine; unreadable YAML Halted), `resolve_check` (`--check` / yaml string → `["bash", "-lc", …]`; else `{work}/.koi/sensors/*.sh` as one `["bash", "-c", set -e …]` in filename order; missing/empty sensors dir ⇒ `None`, not Halted), `gh_auth_status`, `fetch_pull_request` (GraphQL `headRefName` / `isDraft` / `url`; missing PR Halted), `step_once` (one poll + at most one thread: first Unseen, else stale Working), `run_watch` (sleeps `poll` seconds only after Quiet; never exits because the inbox is empty), and headless `format_header` / `format_event` / `print_event`. Types: `Overlay`, `PullRequestInfo`, `StepInput`, `StepOutcome::{Quiet { parked }, Progressed}`, `HeaderStatus::{Working, Quiet { parked }}`, `InboxRow`, komori-owned `SupervisorEvent` (not yokai's). Bot skip persists `parked` (attempt unchanged, no turn). `--max-attempts` parks when `attempt >= n`. `--max-cost` Halts the Watch before the next turn (does not park remaining threads). Before a turn: `attempt += 1`, `state = working`, `seen_*` = this version, `baseline_oid = HEAD`, save, then `assemble_prompt` + `turn_request` (`--permission` overlays default `ApproveAll`); `run_turn` lives here, not in `dispatch`. Empty/missing `extract_reply` or connector/`is_error` parks (`empty reply` / `turn error`) and does not publish. Else `verify_then_publish`; Halted from host stops the Watch (`main` exit 2). `host::gh_api_args` / `gh_graphql` are `pub(crate)`; `verify` signature unchanged (no sensors scan in `host.rs`). Clap: positional PR or `--pr` (required), `--headless`, `--check`, `--max-cost`, `--max-attempts`, `--poll`, `--permission`. `#[tokio::main]`; `tokio` features `macros` / `rt-multi-thread` / `sync` / `time`; `async-trait` is a **dev-dependency**. No `--guarded`, no TUI, no yokai crate dep. ADR-0006 accepted. Tests: injected `Gh.program` + fake `AgentConnector` + temp git repos. Same body after Replied is not dispatched again; red check / sensors fail parks with no push and no reply; parked-only stays Quiet twice; bot skip parks; `max_attempts = 1` parks a new comment version without a second turn. No live agent, no live `gh`. Full bar green: `10-fmt.sh`, `20-clippy.sh`, `30-test.sh`.

## Goal & scope

**In scope:** The **Watch** loop in `crates/komori`: poll unresolved review threads, dispatch
one fresh tori turn per unseen thread, then host verify + publish. Quiet does not
exit. `--headless` is this supervisor as lines (same machine P7 will view). Flags
first, then optional repo-root `komori.yml`, then built-in defaults. `--check` /
sensors fallback / cost / attempt caps land here. `main` actually runs.

Human-facing lines obey `.koi/run/DESIGN.md` (header status WORKING / QUIET · N
parked; `host  ff-push` / `host  reply`; never call quiet `done` or `merge-ready`;
default theme is terminal — do not print `yoru`).

1. **Launch.** Positional PR number (required; `--pr` is an alias for the same
   value — one of them must be set). `--headless`, `--check <cmd>`, `--max-cost`,
   `--max-attempts`, `--poll` (seconds), `--permission` (tori `PermissionMode`:
   `approve-all` / `approve-reads` / `deny-all`). Existing P4 flags stay:
   `--inherit-koi`, `--allow-bot`, `--agent` / `--model` / `--effort`. Bare
   `komori <n>` is autonomous: dispatch → verify → publish with no approval.
   Until P7 exists, TTY vs not does not matter — the line printer always runs
   (do not error "TUI not implemented"). P7 will branch `!headless && tty` to
   the cockpit; this slice only needs the printer + the shared loop.
2. **Config overlay.** Flags first. Then `{invoking}/komori.yml` (repo root of
   `current_dir`, not `.koi/`, not `komori.yml` under the git dir). Keys only:
   `poll` (u64 seconds), `check` (string), `allow_bot` (string list), `max_cost`
   (f64), `max_attempts` (u32). Extra YAML keys ignored (`deny_unknown_fields`
   off). Missing file is fine (not Halted). Unreadable YAML ⇒ Halted. Overlay:
   flag if present, else yaml, else default. `--allow-bot` present (non-empty)
   replaces yaml allowlist; empty clap vec means "not set" → yaml. Defaults:
   `poll = 60`; `max_cost` / `max_attempts` / `check` unset (unbounded / no
   check). `--inherit-koi` is still the only `.koi` bridge (three keys); it is
   not implied by `komori.yml`.
3. **Check resolution.** One argv for `host::verify` (`Option<&[String]>` — do
   **not** change that signature). Resolve in order: `--check` → yaml `check` →
   else `{work}/.koi/sensors/*.sh` in filename order when at least one exists →
   else `None`. `--check` / yaml string becomes `["bash", "-lc", <string>]` so
   `'cargo test --workspace'` works. Sensors fallback becomes one `["bash",
   "-c", …]` that runs each discovered `*.sh` fail-fast (`set -e`, sorted
   names, skip dotfiles / non-files — same discover rule as yokai
   `sensors::discover`, **copied**, do not depend on yokai). Empty sensors dir
   or missing `.koi/sensors/` ⇒ skip (komori is not locked to `koi setup`
   repos). Red check still parks via `host::verify` (`Parked` / `red check`).
   Do not treat a missing sensors folder as Halted.
4. **Preflight (live path).** Injected `host::Gh` (default program `gh`). Halted
   on `gh auth status` non-zero. GraphQL `pullRequest { number headRefName
   isDraft url }` for the CLI PR; missing PR ⇒ Halted. Do not `gh pr view`.
   Do not `gh pr ready` (draft is allowed; pass `isDraft` through
   `checkout::preflight`). Branch name is `headRefName`. Then
   `checkout::preflight(invoking, branch, pr, worktrees_root, is_draft)` —
   lock, origin, in-place vs dedicated worktree. Hold `Prepared.lock` for the
   process lifetime. Adapter: `dispatch::require_adapter` on the resolved
   agent. Do not call `auth_probe`.
5. **Watch step (the testable seam).** `step_once` (name flexible) does **one**
   poll + at most **one** thread. Not a tight loop. Caller sleeps `poll`
   seconds only after Quiet.
   - Fetch `reviewThreads` via injected `gh` GraphQL stdin (same argv as
     `host.rs`: `{program} api [--hostname <host>] graphql --input -`, JSON
     `{ query, variables }`; `--hostname` after `api`; omit for `github.com`;
     no `-f`/`-F`). Parse with `inbox::parse_review_threads`. No pagination.
   - `persist::load` (missing file ⇒ empty `WatchFile` for this remote + pr).
     `classify`. `is_quiet`.
   - **Quiet:** return Quiet. Do **not** `process::exit`. Parked count may be
     `> 0`. Printer: `QUIET · N parked` (omit the parked clause when N is 0)
     and idle watching copy — never `done` / `complete` / `merge-ready`.
   - **Next thread:** first classified `Unseen`, else first `Working` (stale
     in-flight after a crash). Never Parked / Replied / Halted. Sequential —
     one thread this step.
   - **Bot skip:** `eligible_for_dispatch` is `SkipBot` ⇒ persist `state =
     parked` for that version, save, return (do not dispatch). Do not
     increment `attempt`. Do not change `inbox::classify`.
   - **Attempt cap:** when `max_attempts` is `Some(n)` and `record.attempt >=
     n`, persist parked, save, return (no turn). When starting a turn:
     `attempt += 1`, `state = working`, `seen_*` = this version, `baseline_oid
     = HEAD` of `Prepared.path`, save, **then** dispatch.
   - **Cost cap:** before a turn, if `max_cost` is `Some(limit)` and summed
     `TurnSummary.cost_usd` (treat `None` as 0) `>= limit`, **Halt** the Watch
     (process; yokai-shaped ceiling message). Do not park every remaining
     thread. Unset `max_cost` is unbounded.
   - **Dispatch:** `assemble_prompt` + `turn_request` (work path =
     `Prepared.path`; agent/model/effort from overlay inherit; still fresh:
     no `bind_live_session`). Apply `--permission` onto `TurnRequest.permission`
     when the flag is set; default stays `ApproveAll`. `NativeAcpConnector`
     (or the injected `AgentConnector` in tests). `progress_channel`. Collect
     agent text for `extract_reply`. Do not resume ACP sessions.
   - **After the turn:** missing/empty `extract_reply` ⇒ Parked (`empty
     reply`); do not call `publish`. Connector `Err` or `TurnSummary.is_error`
     ⇒ Parked (`turn error`). Else `host::verify_then_publish` with the
     resolved check argv, reply body, `PublishSpec` (branch, remote, pr,
     thread id, gh). Host already parks on red check / no commit and Halts on
     dirty / detached / non-ff / missing containment. P5 `persist::save`s
     after. Do not increment `attempt` again (host does not either).
   - **Halted** from preflight or from host (dirty tree, head moved, push
     fail, gh fail): persist thread `halted` when a record exists, then **stop
     the Watch** (exit 2, like yokai headless Halt). Same worktree is not
     safe to continue.
6. **Printer / events.** Komori-owned `SupervisorEvent` (new enum — **not**
   yokai's). Headless maps events to lines. Include enough for P7 to be a
   view: quiet/working, inbox snapshot (id, path, state), poll clock, cost,
   parked count, `host  ff-push` / `host  reply`, connector `Progress`. Do
   not emit yokai `PhaseStarted` / `ActStarted` / `SensorResult` /
   `Judge*` / `GateStarted`. Do not implement ratatui, keys, or hours.
7. **Command style.** `#[tokio::main]` in `main`. Git / `gh` stay
   `std::process::Command` (checkout/host already do). Only `run_turn` + the
   poll sleep are async. No `async-trait` on the crate (dev-dep for the mock
   connector, same as yokai). `dispatch.rs` still must not call `run_turn`.
8. **ADR-0006** at
   `crates/komori/docs/adr/0006-watch-loop-headless-and-config.md`: six-section
   outline from CONTEXT › Deliverable spec model. Decision facts: Watch never
   exits on quiet; flags then `komori.yml` then defaults; `--check` else
   sensors `*.sh` else nothing; `--max-cost` Halts the Watch; `--max-attempts`
   parks the thread; bot skip parks; `--headless` is the same supervisor as
   lines; `--permission` is the agent tool axis. Considered: issue "refuse
   `--check` sensors default"; fail-closed if no sensors; exiting on quiet;
   `komori.yml` as implicit `.koi`; re-dispatching the same comment version;
   auto-resolve.
9. **Deps.** `tokio` (`macros`, `rt-multi-thread`, `sync`, `time` — not
   `full`, not ratatui). `async-trait` **dev-dependency** for the fake
   connector. `tempfile` stays a dev-dep. No yokai crate dep. No
   `async-trait` on the lib.
10. **Tests in the crate.** Injected `Gh` scripts + fake `AgentConnector` +
    temp git repos (P2/P3 fixture style). Gate of this slice: same body not
    re-dispatched; park on red check; quiet-with-parked stays watching
    (checklist below). No live agent, no live `gh`, no network.

**Explicitly out:**

- `--guarded` approvals before dispatch or before publish (P6). Autonomous
  path must not wait on stdin. Do not add the flag.
- TUI / watch cockpit, ratatui, hours, `[q]` `[x]` `[r]` `[p]` `[t]`, glyphs
  `○●·░`, context gauge, kitsune, phase rail, backlog. P7 consumes
  `SupervisorEvent`; this slice only prints lines. Do not default the hour to
  `yoru`.
- `--theme`, `--once`, `--max-tokens`, `--host` / sandbox, `--working-folder`,
  `--branch`, `--url`. PR identity is GraphQL `headRefName` from the number.
- Changing `inbox::classify` or dropping bots inside parse. Bot skip is persist
  `parked` in this loop.
- Changing `host::verify` / `publish` / `verify_then_publish` signatures or
  attempt accounting. Do not scan sensors inside `host.rs`. Do not
  `resolveReviewThread`. Do not force-push.
- Changing checkout resolve / worktree dest / lock steal. Do not `checkout` /
  `switch` / `pull` / `fetch` the invoking tree. Do not `gh pr ready`.
- Pagination (`pageInfo` / cursors). Conversation-tab issue comments.
  Parallel turns / extra worktrees per thread.
- Implicit `.koi` config (reading `config.yml` without `--inherit-koi`).
  Copying `permission` / `build` / `swarm` / `recovery` from `.koi`. Reading
  `.koi/sandbox.yml`. Configurable prompt templates.
- `bind_live_session`, yokai `live-session.json`, resuming ACP sessions.
- Daemon / launchd / systemd. `process::exit` because the inbox is quiet.
- Claiming a thread was "fixed." Auto-resolve. Auto-merge. CI babysitting.
  Rebase.
- Types or modules in `crates/yokai` or `crates/tori` (use `TurnRequest` /
  `AgentConnector` / `NativeAcpConnector` / `progress_channel` /
  `PermissionMode` only). Do not depend on the `yokai` crate. Do not import
  yokai `SupervisorEvent` / `ProjectConfig` / `sensors`.
- Rewriting yokai ADR-0005 / ADR-0039; site MDX; README "What ships".
- Using yokai/junji **phase**, **gate**, **contract**, or **Build** in komori
  crate docs or type names (this junji plan file may use them about *this*
  slice).

## Port from / change

- [getkoi/koi#51](https://github.com/getkoi/koi/issues/51) — **Loop** (WATCH →
  DISPATCH → HOST VERIFY → REPLY / PARK; quiet keeps fetching); **CLI**
  `komori 142` / `--headless` / `--max-cost` / `--max-attempts` / `--poll` /
  `--check`; **Config** flags first + `komori.yml`; **Cost** caps; **Locked**
  TUI is a thin view over a headless state machine. CONTEXT wins over the
  issue where they disagree: sensors fallback when `--check` is omitted
  (PLAN L62–63; issue open question #3 is already answered); checkout is
  in-place or dedicated worktree, not refuse / ff-checkout (ADR-0003).
- `.koi/run/CONTEXT.md` L19–21 (Watch never exits on empty), L35–73
  (Dispatch / Publish / Quiet / Halted / Check), L91–104 (modes, work unit,
  persist, config, cost, check, TUI/`--headless`).
- `.koi/run/DESIGN.md` L41–50, L66–76 — header status; `--headless` is the
  same supervisor as lines; `host  ff-push` / `host  reply`; quiet is not
  `done`; default `terminal`.
- `.koi/run/PLAN.md` L19–24, L62–63, L73–76 — loop; sensors fallback; success
  is sit quiet, pick up a comment, turn, push, host reply.
- `crates/komori/src/{inbox,persist,checkout,host,dispatch,cli,main}.rs` —
  compose; do not reimplement porcelain / GraphQL parse / verify order.
- `crates/komori/src/host.rs` `Gh` / `gh_api_args` pattern (private today —
  `pub(crate)` the argv helper or copy the 15-line spawn into watch; one
  client shape, two queries).
- `crates/tori/src/lib.rs` L186–195 `AgentConnector::run_turn`;
  `NativeAcpConnector`; `progress_channel`. Skip `bind_live_session` /
  `auth_probe`.
- `crates/yokai/src/main.rs` L68–70, L132–202 — `--headless`,
  `#[tokio::main]`, `NativeAcpConnector`, halt exit 2. Copy the *shape*,
  not `Outcome::Complete` / phase language.
- `crates/yokai/src/supervisor.rs` L130–152 `step_once` / `LoopState` — one
  bounded step tests can call. L1620–1646 fake `AgentConnector`. Do not
  port phase/gate/judge events.
- `crates/yokai/src/sensors.rs` L31–59 `discover` — filename-sort `*.sh`.
- `crates/komori/docs/adr/0005-dispatch-turn-prompt-and-inherit.md` —
  `run_turn` was deferred here. Next ADR is `0006-`.
- Exemplar ADR outline: `crates/komori/docs/adr/0005-dispatch-turn-prompt-and-inherit.md`.

Do not open `crates/yokai/src/tui.rs` except to confirm P7 still owns chrome
(header/gauge/inbox/stream/footer). Do not copy yokai `SupervisorEvent`
variants.

## Approach

1. Read the Port-from files. Confirm: quiet is not an exit; flags > yaml >
   defaults; sensors fallback only when check is unset; `run_turn` lives in
   watch, not dispatch; DESIGN lines, no TUI.
2. Add `tokio` (narrow features) and dev-dep `async-trait`. Module `watch`
   (re-export from `lib.rs`): config overlay, check resolve, GraphQL fetch,
   `step_once`, `SupervisorEvent`, headless printer helper.
3. Grow clap: positional / `--pr`, `--headless`, `--check`, `--max-cost`,
   `--max-attempts`, `--poll`, `--permission`. `main` is `#[tokio::main]`:
   overlay → inherit → gh auth + PR GraphQL → preflight → load watch → loop
   `step_once` / sleep. Hold the lock.
4. Fake `AgentConnector` in tests (yokai supervisor test shape: counted
   `run_turn`, optional commit + fenced `reply` text, no network). Inject
   `Gh.program` as a script that serves reviewThreads / headRefOid / reply
   fixtures (extend P3's mock).
5. Write ADR-0006 with the six sections. Do not dump the loop into the
   glossary.
6. Tests (must-now):
   - Same GraphQL body after a Replied persist: second `step_once` does not
     call `run_turn` (quiet).
   - `--check` / sensors script exits non-zero: thread `parked`, mock `gh`
     log has no `addPullRequestReviewThreadReply`, no `git push` of that
     commit.
   - Inbox that is parked-only: `step_once` returns Quiet twice; process
     helper does not exit; `is_quiet` true with parked `> 0`.
   - Bot skip persists `parked` (not left `unseen`); `run_turn` count 0.
   - `max_attempts = 1`: second unseen-but-capped step parks without a
     second turn.
   - `komori.yml` `poll` / `check` apply when flags omit them; `--check`
     wins over yaml; missing yaml is not Halted.
   - `--inherit-koi` still copies only three keys (do not regress P4).
   - Clap parses `komori 142 --headless --max-cost 10 --max-attempts 2
     --poll 60 --check 'true'`.
   - Production `dispatch.rs` still contains no `run_turn`.
   Then the full bar.

## Risks & mitigations

- **Quiet becomes an exit** → Quiet is a `step_once` result; `run` sleeps
  and polls again. A test calls step twice on parked-only inbox.
- **Same comment version burns cost** → classify + persist after replied /
  parked / bot skip; test asserts `run_turn` is not called again.
- **Sensors fail-closed like yokai** → missing `.koi/sensors/` is skip, not
  Halted. A temp repo with no `.koi` still Watch-steps.
- **`host::verify` stays one argv** → wrap yaml/`--check` and sensors in
  `bash -lc` / `bash -c`. Do not change P3's signature.
- **Stale `working` sits forever** → `step_once` picks `Working` after
  `Unseen`. Crash mid-turn retries until `max_attempts`.
- **Bot skip stays `unseen` and re-hits every poll** → persist `parked` here;
  do not change `classify`.
- **Live agent / live `gh` in `cargo test`** → inject connector + `Gh.program`;
  PATH without `gh` / `cursor-agent` must still pass (`cargo test -p komori`).
- **Tokio in dispatch / host** → keep those modules sync; only watch/main
  are async.
- **TUI scope creep** → no ratatui dep; DESIGN is cited for **lines** only.
- **Cost cap parks one thread and keeps spending** → ceiling Halts the Watch
  before the next turn.
- **Glossary leak** → grep new crate files for `phase` / `gate` / `contract` /
  `Build` / `babysit` / `done` as a state name before sealing.
- **Empty reply still publishes** → Park before `publish`; P3 Halted-empty
  is what happens if someone passes `""` — this loop must not.

## Tests & parity gate

Passing means the slice tests above are green **and**:

- `bash .koi/sensors/10-fmt.sh` — `cargo fmt --all -- --check`
- `bash .koi/sensors/20-clippy.sh` — `cargo clippy --all-targets -- -D warnings`
- `bash .koi/sensors/30-test.sh` — `cargo test` (workspace, including new komori tests)

No live GitHub, no live agent. `cargo test -p komori` must not require `gh`,
`node`, `cursor-agent`, or network.

## Acceptance checklist

- [x] Watch loop: poll → at most one turn per step → `verify_then_publish`.
      Quiet with parked threads keeps watching (no exit). Same comment
      version is not dispatched again.
- [x] `--check` else `komori.yml` check else `{work}/.koi/sensors/*.sh`
      (filename order) else nothing. Red check parks; no push / no reply.
      Missing sensors dir is skip.
- [x] Flags first over `komori.yml`. `--max-cost` Halts the Watch;
      `--max-attempts` parks the thread; bot skip parks. `--headless` lines
      obey DESIGN.md (WORKING / QUIET · N parked; `host  ff-push` /
      `host  reply`; never `done`).
- [x] ADR-0006 uses the six-section outline. No TUI, no `--guarded`, no yokai
      crate dep, no live agent / `gh`.
- [x] Full verification bar exits 0 (language gates + repo gates).
- [x] Backlog compacted (this phase `[done]`; carry-forward updated); committed per standing overrides.
