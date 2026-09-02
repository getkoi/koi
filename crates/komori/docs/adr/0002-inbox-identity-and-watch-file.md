# 0002 — Inbox identity and watch file

Status: accepted

## Decision

Inbox membership is unresolved GraphQL `reviewThreads` (`isResolved == false`) whose latest
comment version is unseen. Conversation-tab issue comments are not inbox items.
`isResolved == true` drops the thread; komori never writes that bit. `isOutdated` does not
drop a thread.

The comment version is the last `comments.nodes` entry's `(id, updatedAt)` pair. Array order
is GitHub's. A thread with empty `comments.nodes` has no version and is omitted. Same pair
after persist is not unseen; a new last `id` or the same `id` with a new `updatedAt` is a new
reviewer version. A host-posted reply (`latest.id == reply_id`) is not a reviewer version
and must not wake. A reviewer's new last `id` or an edit of the same `id` (`updatedAt`
change) still wakes `replied` / `parked`. Parked without `reply_id` is not treated as
replied.

Thread states are `unseen`, `working`, `replied`, `parked`, `halted`. `replied` or `parked`
return to `unseen` only when the reviewer version changes. `halted` does not wake. `working`
is persistable. Quiet is derived: zero unseen among unresolved threads. Parked may be `> 0`.
Quiet is not a thread state and not an exit.

The watch file is `{git-common-dir}/komori/{host}/{owner}/{repo}/{pr}.json` with sibling
`{pr}.lock`. `{host}` is the GitHub hostname (`github.com` or GHES), not the machine
hostname. `{pr}` is the PR number with no `#`. The lock is exclusive-create; RAII release
deletes it. A second acquire fails (Halted: lock held). Do not steal a live lock.

Watch JSON is snake_case: top-level `host`, `owner`, `repo`, `pr`, and a map of thread id to
`state`, `seen_comment_id`, `seen_updated_at`, `baseline_oid`, `attempt`, `produced_commit`,
`reply_id`, `reply_draft`, `reason`, `last_host_step`. OID / commit / reply / `reply_draft` /
`reason` / `last_host_step` may be null (`serde` default so older watch files still load).
`reply_draft` is written as soon as the turn's fenced reply extracts, before verify / check /
push, and cleared on `replied`. Parked / halted / working keep the draft so the host can
finish publish without a new turn. `reason` is written when state becomes `parked` or
`halted` and cleared on `replied` / `working`. `[r]` (`retry_parked`) leaves `reason`,
`last_host_step`, and `reply_draft` until the next dispatch. `halted` does not wake.

## Context

komori watches one PR and dispatches one turn per unseen thread. Identity has to survive a
restart without a live GraphQL round-trip in this slice, and without treating GitHub resolve
as an internal state. The persist path has to live under the git dir so it is not committed,
and it has to be keyed by GitHub host plus owner/repo/PR so two remotes do not collide.

## Why

- **Unresolved + unseen matches the work item.** A resolved thread is the reviewer's call.
  An already-seen latest comment must not dispatch again.
- **Last-node version is GitHub's order.** Using max-`updatedAt` across the thread would wake
  on an edit of an older comment.
- **Wake is narrow.** `replied` / `parked` should resume when the reviewer speaks again.
  The host's own reply (`latest.id == reply_id`) is not that signal. `halted` is a stop we
  cannot recover (including lock held); waking it would loop a broken preflight.
- **Quiet is a reading, not a stop.** The Watch loop keeps fetching when parked remain.
- **Sibling exclusive-create lock is enough.** The git-common-dir path is the identity; the
  lock is presence of `{pr}.lock`. No flock crate.

## Considered options

- **Conversation-tab issue comments as inbox items** — rejected: Inbox is
  `PullRequestReviewThread` only. PR-level `comments` / `issueComments` stay out of v1.
- **`{host}` = machine hostname (`uname -n`)** — rejected: the path key is the GitHub host so
  github.com and GHES repos do not share a file.
- **flock crate (`fs2` / `fs4`)** — rejected: exclusive-create of a sibling file is the lock.
  A leftover file after kill is Halted (lock held), not auto-steal.
- **Waking `halted` on a new comment** — rejected: halted is unrecoverable from inside the
  loop; a new comment must not resume it.

## Consequences

- `crates/komori` parses `data.repository.pullRequest.reviewThreads.nodes` and classifies
  against the watch file. Tests use fixtures under `crates/komori/tests/fixtures/`; no live
  `gh`.
- Persist helpers take `host` / `owner` / `repo` / `pr` as arguments. Remote parse of those
  parts is a later slice. `git rev-parse --git-common-dir` is a small `std::process::Command`
  helper; tests may inject a fake common-dir.
- `serde` + `serde_json` are crate dependencies; `tempfile` is a dev-dependency. No tokio,
  no `fs2`/`fs4`. The `tori` path dep stays unused here.
- Glossary terms stay in `CONTEXT.md`. This ADR holds the inbox/persist facts; do not dump
  them into the glossary.
