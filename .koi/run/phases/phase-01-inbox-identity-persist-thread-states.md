# Phase 01 — Inbox identity, persist, thread states

Status: see this phase's heading in `BACKLOG.md` (source of truth; do not mirror tags here).

> **How-to contract** for one slice — not an essay, not a tutorial. Write it in step 3 of `next`
> (skip if the file already exists), or during `iterate` before `next`/yokai runs. Fill **Outcome** in
> `next` step 6. When the driver runs Plan → Build → Seal, this plan is the **spec** the self-correction
> loop converges against (Plan is skipped when this file is already on disk). **Explicitly out** is the
> scope guard.

## Outcome

`crates/komori` gained `inbox` (parse GraphQL `reviewThreads` + classify + `is_quiet`) and `persist` (watch path, sibling lock, load/save, `git_common_dir`). Inbox is unresolved threads whose last `comments.nodes` `(id, updatedAt)` is unseen; resolved, empty-comments, and conversation-tab issue comments are dropped; `isOutdated` is kept. Thread states are `unseen` / `working` / `replied` / `parked` / `halted` (serde snake_case). `replied`/`parked` wake on a new last id or the same id with a new `updatedAt`; `halted` does not wake; matching version keeps persisted `working`. Quiet is derived (zero unseen; parked may be `> 0`) and is not an exit. Watch file is `{git-common-dir}/komori/{host}/{owner}/{repo}/{pr}.json` with exclusive-create sibling `{pr}.lock`; `{host}` is the GitHub hostname. Persist takes `host`/`owner`/`repo`/`pr` as arguments (remote parse is P2). ADR-0002 accepted. `serde` + `serde_json` on the crate; `tempfile` as a dev-dep. Stub CLI unchanged. `tori` still unused. Fixtures under `crates/komori/tests/fixtures/` — no live `gh`. Full bar green: `10-fmt.sh`, `20-clippy.sh`, `30-test.sh`.

## Goal & scope

**In scope:** Library types and functions in `crates/komori` that (1) parse a GitHub GraphQL
`reviewThreads` fixture, (2) decide unseen vs already-seen from a persisted comment version,
(3) apply the thread-state machine and the wake rule, and (4) round-trip a watch file plus lock
under git-common-dir. No live `gh`. No agent. Stub CLI stays stub.

- **GraphQL envelope.** Parse `gh api graphql` stdout shape:
  `data.repository.pullRequest.reviewThreads.nodes[]`. Each node: `id` (`PRRT_…`), `isResolved`,
  `path`, `line`, `comments.nodes[]` with `id` (`PRRC_…`), `updatedAt`, `body`, `author.login`.
  Array order is GitHub's; **latest comment = last node**. Ignore a sibling `comments` (or
  `issueComments`) on the pull request — those are conversation-tab issue comments.
- **Comment version.** Pair `(comment_id, updated_at)` of that last node. Same pair after a
  persist ⇒ not unseen. New last `id` or same `id` with a new `updatedAt` ⇒ new version.
  A thread with empty `comments.nodes` has no version — omit it from the inbox (do not panic).
- **Inbox membership.** Unresolved (`isResolved == false`) **and** latest comment version
  unseen. `isResolved == true` drops the thread from the inbox; we never write that bit.
  Do not drop `isOutdated` threads (the issue does not).
- **Thread states** (enum; glossary words only — never `done` / `fixed` / `resolved` as our
  state): `unseen` → `working` → `replied` (host reply + remote OID, later) | `parked` |
  `halted`. **Wake:** `replied` or `parked` returns to `unseen` only when the latest comment
  version changes. **`halted` does not wake.** `working` is persistable so a restart can
  round-trip it; this phase does not recover a stale `working`.
- **Quiet.** Derived, not a thread state: zero unseen among unresolved threads. Parked count
  may be `> 0`. Quiet is not an exit.
- **Watch file path.**
  `{git-common-dir}/komori/{host}/{owner}/{repo}/{pr}.json`
  `{host}` is the GitHub hostname (`github.com` or GHES), not `uname -n`. `{pr}` is the PR
  number with no `#`. Create parent dirs on write. Not committed (lives under the git dir).
- **Lock.** Sibling `{pr}.lock` next to the json. Exclusive-create; RAII release deletes it.
  Second acquire on the same PR fails (Halted: lock held). Do not steal a live lock. Do not
  add `fs2`/`fs4`.
- **Watch JSON** (snake_case, ours — not the GraphQL envelope). Top-level `host`, `owner`,
  `repo`, `pr`. Map of thread id → `{ state, seen_comment_id, seen_updated_at, baseline_oid,
  attempt, produced_commit, reply_id }`. OID / commit / reply fields are `Option` / null here
  so later slices can fill them; round-trip must preserve them. `attempt` is `u32` (issue:
  "attempt id").
- **`git rev-parse --git-common-dir`.** Small helper via `std::process::Command` (no tokio).
  If git prints a relative path, join it to the calling cwd and absolutize. Persist tests may
  inject a fake common-dir and skip git; one test uses `git init` to prove the resolver.
- **ADR-0002** at `crates/komori/docs/adr/0002-inbox-identity-and-watch-file.md`: six-section
  outline from CONTEXT › Deliverable spec model. Decision facts: unresolved+unseen inbox;
  version = last comment `(id, updatedAt)`; wake only from `replied`/`parked`; persist path +
  sibling lock; quiet is derived. Considered: conversation-tab comments; machine-hostname
  `{host}`; flock crate; waking `halted`.
- **Deps.** `serde` (`derive`) + `serde_json` on the crate. `tempfile` as **dev-dependency**
  only. No tokio. `tori` path dep stays unused.
- **Tests in the crate** (`#[cfg(test)]` next to the modules, yokai style). Fixtures as JSON
  files under `crates/komori/tests/fixtures/`. Gate of this slice: identity + persist
  roundtrip (checklist below).

`.koi/run/DESIGN.md` is binding for later human-facing chrome; this phase ships none.

**Explicitly out:**

- Live `gh` / GraphQL network. Pagination (`pageInfo` / cursors). `resolveReviewThread` or any
  review mutation. Conversation-tab issue comments as inbox items.
- Agent, `TurnRequest`, prompts, `--inherit-koi`, bot allowlist (`--allow-bot`). Author login
  may be parsed; do not filter bots here (P4).
- Checkout, worktree under `~/.koi/komori/worktrees/`, foreign-worktree fail, draft-PR
  preflight, remote parse of `host`/`owner`/`repo` from git (P2). This phase takes those
  path parts as arguments (tests pass literals).
- Host verify, ff-push, remote OID check, host reply post, mocked `gh` publish (P3). Persist
  may store null `baseline_oid` / `produced_commit` / `reply_id`; do not compute them.
- Headless Watch loop, poll timer, `--check` / sensors fallback, cost/attempt caps,
  `komori.yml`, flags-first CLI (P5). Quiet must not become `process::exit`.
- `--guarded` approvals (P6).
- TUI / watch cockpit, `SupervisorEvent`, glyphs, `[q]`/`[x]`/`[r]`/`[p]`/`[t]`. Do not
  implement DESIGN.md chrome here.
- Full clap surface (PR number, `--headless`, `--guarded`, `--theme`, …). `src/main.rs` stays
  name/version/about only.
- Types or modules in `crates/yokai` or `crates/tori`. Do not call `tori`.
- Stealing a lock whose pid is dead; `flock`; a lock under `/tmp` or `~/.koi/`.
- `{host}` = machine hostname. Sandbox. Daemon/launchd/systemd.
- Auto-resolve; claiming a thread was "fixed"; force-push; CI/rebase/merge.
- Rewriting yokai ADR-0005 / ADR-0039; site MDX; README "What ships".
- Using yokai/junji **phase**, **gate**, **contract**, or **Build** in komori crate docs or
  type names (this junji plan file may use them about *this* slice).

## Port from / change

- [getkoi/koi#51](https://github.com/getkoi/koi/issues/51) — **Locked decisions** Inbox + Persist;
  **Loop** thread-state diagram + wake rule + `isResolved` drop; **Shape** watch-file fields
  (thread version, baseline head OID, attempt id, produced commit, reply id).
- `.koi/run/CONTEXT.md` L24–26 (Inbox), L43–67 (Replied / Parked / Quiet / Halted), L94–96
  (inbox + done locks), L100 (persist path + lock).
- `crates/komori/CONTEXT.md` — same glossary terms; keep `_Avoid_`; do not dump locked
  decisions into the glossary (ADR-0002 holds them).
- `crates/komori/src/lib.rs`, `src/main.rs`, `Cargo.toml` — extend lib; do not grow the stub CLI.
- `crates/yokai/src/sessions.rs` L15–40, L97–154 — serde JSON write/read + tempfile roundtrip
  tests (shape only; komori file is one object, not JSONL).
- `crates/yokai/src/vcs.rs` L37–43 — `git rev-parse` invocation shape; use `std::process::Command`,
  not `tokio::process::Command`.
- GitHub GraphQL: `PullRequest.reviewThreads` → `PullRequestReviewThread` (`id`, `isResolved`,
  `path`, `line`, `comments`) → `PullRequestReviewComment` (`id`, `updatedAt`, `body`, `author`).
- Exemplar ADR outline: `crates/komori/docs/adr/0001-own-crate-tori-only.md` (Status · Decision ·
  Context · Why · Considered options · Consequences). Next file is `0002-`.

Do not open `crates/yokai/src/tui.rs`, `supervisor.rs`, or `crates/tori/src/` for this slice.

## Approach

1. Read the Port-from files. Confirm `{host}` is GitHub hostname and the lock is a sibling of
   the json, not a flock crate.
2. Add `serde` (`derive`) + `serde_json` to `crates/komori/Cargo.toml` dependencies;
   `tempfile` to dev-dependencies. Do not add tokio, fs2/fs4, or a yokai dep.
3. Add modules (names without yokai words): `inbox` (parse fixture + classify + quiet) and
   `persist` (path, lock, load/save). Re-export from `lib.rs`. Leave `main.rs` unchanged.
4. Define `ThreadState`: `Unseen`, `Working`, `Replied`, `Parked`, `Halted` (serde
   `rename_all = "snake_case"`). Quiet is a function over classified threads, not a variant.
5. Parse the GraphQL envelope into thread records. Latest version = last `comments.nodes`
   `(id, updatedAt)`. Drop `isResolved == true`. Ignore PR-level issue comments.
6. Classify against a `WatchFile`: missing thread or missing/mismatched version ⇒ `unseen`
   (unless the persisted state is `halted` — stay `halted`). Matching version keeps persisted
   `replied` / `parked` / `working`. Wake only `replied`/`parked` on version change.
7. Implement `watch_path(common_dir, host, owner, repo, pr)` →
   `{common}/komori/{host}/{owner}/{repo}/{pr}.json` and `{pr}.lock` beside it. `load` /
   `save` create dirs, write the snake_case object, read it back. Lock: exclusive-create
   RAII; Drop unlinks; second acquire errors.
8. `git_common_dir(cwd)` via `git rev-parse --git-common-dir`; absolutize relative output.
9. Write ADR-0002 with the six sections. Do not edit the glossary except a one-line pointer
   at the ADR if the yokai CONTEXT header pattern needs it — prefer ADR-only for the lock.
10. Fixtures + unit tests (must-now): unresolved first-seen → unseen; resolved dropped; same
    version stays replied (not re-unseen); wake on new comment id; wake on same id new
    `updatedAt`; parked + same version stays parked and quiet is true when no unseen;
    halted + new comment stays halted; persist roundtrip including null OIDs; lock conflict
    then acquire-after-release; path string; issue-comment sibling ignored; `git init`
    common-dir resolver. Then the full bar.

## Risks & mitigations

- **`{host}` misread as machine hostname** → path builder takes GitHub host as an argument;
  tests pass `"github.com"`. Remote parse is P2.
- **Wake on any comment edit in the thread** → compare only the **last** comment's
  `(id, updatedAt)`, not max-`updatedAt` across nodes.
- **Halted wakes and loops a broken preflight** → wake list is `replied` and `parked` only.
- **Live `gh` sneaks in "to make fixtures real"** → tests read `tests/fixtures/*.json` only.
- **Lock crate / steal-on-stale grows the slice** → exclusive-create sibling file; fail if
  present; Drop removes. Stale lock after kill is Halted (glossary), not auto-steal.
- **Quiet becomes an exit** → `is_quiet` is a boolean; no `process::exit`. Loop is P5.
- **Glossary leak** → grep new crate files for `phase` / `gate` / `contract` / `Build` /
  `babysit` / `done` as a state name before sealing.
- **Unused `tori` still unused** → leave the path dep; do not re-export `TurnRequest`.

## Tests & parity gate

Passing means the slice tests above are green **and**:

- `bash .koi/sensors/10-fmt.sh` — `cargo fmt --all -- --check`
- `bash .koi/sensors/20-clippy.sh` — `cargo clippy --all-targets -- -D warnings`
- `bash .koi/sensors/30-test.sh` — `cargo test` (workspace, including new komori tests)

No live GitHub. `cargo test -p komori` must not require `gh` or network.

## Acceptance checklist

- [x] Inbox classify: unresolved+unseen in; `isResolved` dropped; same `(id, updatedAt)` not
      unseen; wake from replied/parked on version change; halted does not wake; quiet with
      parked and no unseen.
- [x] Watch file roundtrip at
      `{git-common-dir}/komori/{host}/{owner}/{repo}/{pr}.json`; sibling lock exclusive;
      second acquire fails; release then acquire works.
- [x] ADR-0002 uses the six-section outline; persist path and version pair are in the Decision.
- [x] No live `gh`, no CLI flags, no TUI, no yokai/tori src edits.
- [x] Full verification bar exits 0 (language gates + repo gates).
- [x] Backlog compacted (this phase `[done]`; carry-forward updated); committed per standing overrides.
