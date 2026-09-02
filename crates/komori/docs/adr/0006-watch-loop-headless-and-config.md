# 0006 — Watch loop, headless, and config

Status: accepted

## Decision

The **Watch** never exits because the inbox is quiet. One `step_once` is one poll plus at
most one ACP turn (Unseen only). Pending `working` (draft + HEAD moved vs baseline) is not a
new turn: it is skipped by `next_thread` and only flushed. Abandoned leftover `working` (no
draft, or HEAD equals baseline) is reaped at the start of `step_once` (park `empty reply` /
`no commit`) before dispatch. The caller sleeps `poll` seconds only after Quiet. When Quiet
would otherwise apply and pending working remain, flush the group in that `step_once` (one
check, one ff-push, replies). Parked `red check` does not auto-flush on Quiet. Parked may be
`> 0` while Quiet; the printer says `QUIET` or `QUIET · N parked`, never `done` / `complete` /
`merge-ready`.

Config overlay is flags first, then `{invoking}/komori.yml` (repo root of `current_dir`, not
`.koi/`, not under the git dir), then defaults. Keys: `poll` (u64 seconds), `check` (string),
`allow_bot` (string list), `max_cost` (f64), `max_attempts` (u32). Extra YAML keys are
ignored. Missing file is fine. Unreadable YAML is Halted. `--allow-bot` present (non-empty)
replaces the yaml allowlist; an empty clap vec means not set. Defaults: `poll = 60`;
`max_cost` / `max_attempts` / `check` unset (unbounded / no check). `--inherit-koi` remains
the only `.koi` bridge (three keys) and is not implied by `komori.yml`.

Check argv for `host::verify` (`Option<&[String]>`, signature unchanged): `--check` else yaml
`check` else `{work}/.koi/sensors/*.sh` in filename order when at least one exists else
`None`. Flag/yaml string becomes `["bash", "-lc", <string>]`. Sensors fallback is one
`["bash", "-c", …]` (`set -e`, sorted names, skip dotfiles / non-files — same discover rule
as yokai `sensors::discover`, copied). Empty or missing `.koi/sensors/` is skip, not Halted.
Red check parks via host (`Parked` / `red check`).

`--max-cost` Halts the Watch before the next turn once summed `TurnSummary.cost_usd` (`None`
as 0) is `>=` the limit (yokai-shaped ceiling message). It does not park every remaining
thread. Unset is unbounded. `--max-attempts` parks that thread when `record.attempt >= n`
(no turn; do not increment). Bot skip (`eligible_for_dispatch` → `SkipBot`) persists
`parked` for that version and does not dispatch; it does not change `inbox::classify`.

`--headless` is this supervisor as lines (same machine P7 will view). Until P7, the line
printer always runs. Human-facing lines obey `.koi/run/DESIGN.md`: header status WORKING /
QUIET · N parked; `host  ff-push` / `host  reply`; default theme is terminal (do not print
`yoru`). Komori-owned `SupervisorEvent` (not yokai's). `--permission` is the agent tool axis
only (`approve-all` / `approve-reads` / `deny-all`); default stays `ApproveAll` on
`TurnRequest`. Bare `komori <n>` is autonomous: dispatch → verify → publish with no approval.

Launch requires a positional PR number or `--pr`. Preflight: injected `host::Gh` (default
program `gh`); Halted on `gh auth status` non-zero; GraphQL `pullRequest { number
headRefName isDraft url }` (missing PR ⇒ Halted); then `checkout::preflight`; then
`dispatch::require_adapter`. Do not `gh pr view`, `gh pr ready`, or `auth_probe`. Hold
`Prepared.lock` for the process lifetime. `run_turn` lives in Watch, not `dispatch`. Halted
from preflight or host stops the Watch (exit 2). Persist thread `halted` when a record
exists. Empty/missing `extract_reply` parks (`empty reply`) and does not publish.

## Context

Slices P1–P4 shipped inbox, persist, checkout, host publish, and turn assembly without
running a turn. The remaining host job is the poll loop that sits with an inbox, spends at
most one fresh tori turn per step, and lets Quiet keep fetching. Config has to work in a
repo that never ran `koi setup`, and the agent must not be re-dispatched on the same comment
version.

## Why

- **Quiet is not an exit.** The product sits with the PR. Parked threads are still
  unresolved; exiting would look like merge-ready.
- **Flags then yaml then defaults.** Launch overrides are explicit. A repo-root file is
  optional local prefs, not a second `.koi`.
- **Sensors as fallback, not a lock.** `--check` names the host command. Missing
  `.koi/sensors/` must not Halted or komori only works after `koi setup`.
- **Cost Halts the Watch; attempts park a thread.** A spend ceiling is process-wide. An
  attempt cap is per thread so a crash retry can still stop.
- **Bot skip parks in the loop.** Classify stays version-identity only. Persist `parked`
  so the same bot version is not re-hit every poll.
- **`--headless` is the supervisor.** P7 is a view. Lines now, cockpit later, one state
  machine.
- **`--permission` is tools, not launch mode.** Autonomous vs guarded is a later flag.
  Default `ApproveAll` matches bare `komori <n>`.

## Considered options

- **Issue "refuse `--check`" / sensors as the only default** — rejected: CONTEXT already
  answered this; omit `--check` → sensors when present, else nothing.
- **Fail-closed if no sensors** — rejected: would lock komori to `koi setup` repos.
- **Exiting on quiet** — rejected: Quiet is a header state; fetching continues.
- **`komori.yml` as implicit `.koi`** — rejected: `--inherit-koi` is the only three-key
  bridge. Yaml must not copy yokai loop prefs.
- **Re-dispatching the same comment version** — rejected: classify + persist after
  replied / parked / bot skip. Same `(id, updatedAt)` is not Unseen.
- **Auto-resolve** — rejected: reviewer-owned. Replied is a host reply after a verified
  remote commit, not "fixed."

## Consequences

- `crates/komori` gains `watch` (overlay, check resolve, GraphQL fetch, `step_once`,
  `SupervisorEvent`, headless printer) and clap flags `--headless`, `--check`, `--max-cost`,
  `--max-attempts`, `--poll`, `--permission`, positional / `--pr`. `main` is
  `#[tokio::main]` and actually runs. `dispatch.rs` still does not call `run_turn`.
- Host deps: `tokio` (`macros`, `rt-multi-thread`, `sync`, `time` — not `full`, not
  ratatui). `async-trait` is a **dev-dependency** for the fake connector. No yokai crate
  dep. No `async-trait` on the lib. `tempfile` stays a dev-dep. `gh_api_args` /
  `gh_graphql` are `pub(crate)` so Watch uses the same client shape as host.
- Tests inject `Gh.program` and a fake `AgentConnector`. No live agent, no live `gh`, no
  network. Same comment version is not dispatched twice; red check parks without push or
  reply; Quiet with parked stays watching.
- Glossary terms stay in `CONTEXT.md`. This ADR holds the Watch / config / headless facts;
  do not dump the loop into the glossary.
