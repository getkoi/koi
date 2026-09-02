# 0004 — Host verify and publish

Status: accepted

## Decision

After a turn, the **host** verifies the work tree. Sequential turns over the inbox share **one**
host check and **one** ff-push for the group; the host then posts a thread reply for each pending
draft whose commit landed in that push. The agent never talks to GitHub. Reply text is an
argument (persisted as `reply_draft` as soon as it extracts). Never auto-close a review thread.
Never force-push.

Per-thread tree verify (dirty / detached / no-commit / baseline-not-ancestor) runs after each
turn that produced a draft, with `check: None`. A ready thread is **pending** (`working`,
`produced_commit`, `reply_draft`, `last_host_step=verify`). If another unseen eligible thread
remains, the Watch continues the group without pushing. When no unseen remains, **flush**:

1. Optional check argv once on current HEAD (`input.check`). Red check parks **all pending**
   (`red check`; keep drafts and commits). Do not push. Do not start new turns.
2. Guarded: one `Stop::Publish` covers the batch (one push + all replies). Deny parks all
   pending (`denied publish`).
3. One ff-push. One containment wait (ls-remote first, then GraphQL). Then
   `addPullRequestReviewThreadReply` once per pending thread with that thread's draft. Do not
   call `publish` in a loop.
4. Mark each successful reply `replied` (clear `reason` + `reply_draft`). A reply mutation miss
   mid-batch halts that thread; already-replied stay replied.

Resume (no new ACP turn): leftover `working` with draft and HEAD moved vs baseline is pending
and flushes when unseen is empty. `halted` with `reply_draft`, no `reply_id`, and
`produced_commit` already on origin is **reply only** (skip a second push). Parked `red check`
does not auto-flush on Quiet; `[r]` that leaves draft+commit may resume flush instead of a
new turn. Host still will not commit/amend/rebase for the agent.

Verify order is fixed; any earlier miss skips the rest:

1. Clean tree (`checkout::dirty_paths` empty). Non-empty is Halted (`dirty tree we did not make`).
2. HEAD vs `baseline_oid`. Detached (`current_branch` is `None`) is Halted. HEAD equals
   baseline is Parked (no commit). Baseline is not an ancestor of HEAD
   (`git merge-base --is-ancestor <baseline> HEAD`) is Halted. Else `produced_commit = HEAD`.
3. Optional check argv (`Option<&[String]>`, cwd = work path). `None` or empty skips. Non-zero
   exit is Parked (red check). Do not scan `.koi/sensors/` here. Do not push or reply on Parked.

Publish (one unit per group; Halted returns before remaining replies):

4. `git push origin HEAD:refs/heads/<branch>` with no `--force`, `-f`, or `--force-with-lease`.
   Missing `origin` or non-zero push is Halted. Never reply on a local-only commit. Check and
   `git push` stdio stream to the supervisor as they arrive when a `HostSink` is present
   (piped stdout/stderr, two reader threads). Never inherit stdio.
5. Containment: the remote PR head **contains** our commit
   (`git merge-base --is-ancestor <produced_commit> <remote_oid>`, self counts). After a
   successful ff-push, check `git ls-remote origin refs/heads/<branch>` first (the actual
   origin SHA). Fetch that OID into the local object db if needed so merge-base can see it.
   If ls-remote is unavailable or does not contain the commit, poll GraphQL
   `repository.pullRequest.headRefOid` (first read immediate; backoff up to ~18s, 12
   attempts). Halt only if neither ls-remote nor GraphQL shows containment after that
   budget, if a read fails, or if a GraphQL OID is absent from the local object db. Do
   not reply. Do not force-push.
6. GraphQL `addPullRequestReviewThreadReply` with `pullRequestReviewThreadId` + `body`. Parse
   `data.addPullRequestReviewThreadReply.comment.id` into `reply_id`. Empty body is Halted
   (before push, so a silent ff is not left without a reply). That reply is the **replied**
   transition. Never `resolveReviewThread`, never `gh pr review`, never REST close.

Parked: red check; HEAD did not move. Halted: dirty tree; detached; baseline not ancestor of
HEAD; non-ff / push fail; remote OID does not contain our commit; `gh` fail; empty body.
Reuse `checkout::Halted`. Park is a distinct result, not `Halted`.

`gh` is `{program} api [--hostname <host>] graphql --input -` with JSON `{ query, variables }`
on stdin. `--hostname` is a `gh api` flag (not a root `gh` flag). Do not pass variables as
`-f`/`-F` `key=value`: `gh` treats a value that starts with `@` as a filename, and thread
replies commonly mention people. For `host != "github.com"`, pass `--hostname <host>` after
`api`; for `github.com` omit it. Path-touch is not evidence. Poll and publish share this
client. Transient transport flakes (TLS / timeout / connection-reset / EOF / HTTP 502·503·504,
and spawn/wait I/O that looks like transport) retry three times (first attempt immediate;
tests skip sleep). Auth, GraphQL application `errors` on a completed body, missing fields,
and JSON parse do not retry. Exhausted budget is still Halted (`gh failed: …`). Persist on Replied: `state = replied`,
`produced_commit`, `reply_id`, `reason` cleared, `last_host_step` as the last step that ran;
leave `baseline_oid` / `attempt` / seen-version as the caller passed them. On Parked:
`state = parked`, `reason` set, `last_host_step` kept (do not increment `attempt`). On Halted:
`state = halted`, `reason` set, `last_host_step` kept. Caller `persist::save`s; this slice mutates the record.

## Context

A turn may leave a commit on the work tree. GitHub only sees it after a push. A thread reply
that claims work landed while the commit is local-only would lie. Reviewer close of a thread
is external; komori must not set that bit. Red check is recoverable exhaustion (Parked), not
a stop we cannot recover (Halted). `gh` must be injectable so tests never hit the network.

## Why

- **Host writes only.** The agent drafts; the host pushes and posts. One place to refuse
  force-push and auto-close.
- **ff-push only.** A non-ff push means the PR head moved. Halt rather than overwrite.
- **Remote OID contains `produced_commit` before reply.** The PR head on GitHub must include
  our commit (ancestor-or-self). The reverse (our commit contains the remote OID) is the
  wrong test. GraphQL `headRefOid` often lags the git ref we just pushed: a stale OID is
  the previous PR head, which we already have locally, so ancestry returns false and
  would halt after a successful ff-push. `git ls-remote` reads the origin SHA first;
  GraphQL poll is secondary. Halt only when neither shows containment.
- **Host steps are observable.** Verify, check, ff-push, OID wait, and reply emit before
  the work, not after. Check and push logs stream. Publish is uncancellable (`[x]` does
  not abort it).
- **Never auto-close.** Replied means a host reply after a verified remote commit. The
  reviewer owns close.
- **Red check parks.** The tree is clean and HEAD moved; the named command failed. Visible,
  still unresolved, no push.
- **Dirty / detached / rewritten history / non-ff / missing containment halt.** Those are
  not "try again later"; they are a stop we cannot recover from this turn.

## Considered options

- **Agent `gh`** — rejected: the agent would be able to push, comment, and close. Host-only
  GitHub writes keep those off the tool axis.
- **Auto-close the thread after a reply** — rejected: close is reviewer-owned. A reply is
  not "fixed."
- **`--force-with-lease`** — rejected: still overwrites a moved PR head. ff-only; Halted on
  reject.
- **Path-touch as required evidence** — rejected: a commit that does not change the thread
  path can still be the work. HEAD moved vs baseline plus check plus remote containment
  are the tests.
- **Reply before remote OID** — rejected: would post on a local-only commit when push or
  containment fails.

## Consequences

- `crates/komori` gains a `host` module: `verify`, `publish`, `publish_batch`, `verify_then_publish`, `Gh`
  program injection, `HostSink`. Re-exported from `lib.rs`. `src/main.rs` stays name/version/about only.
  No live `gh`. No tokio in `host.rs`. No new crates. `tempfile` stays a dev-dependency. `tori` stays
  unused here.
- Tests use temp git repos plus a local bare `origin` (file path; dummy HTTPS origin cannot
  receive a push) and a mock `gh` script that logs argv and prints fixture JSON. `cargo test
  -p komori` must pass with `gh` missing from PATH.
- The only GraphQL mutation in this module is `addPullRequestReviewThreadReply`. Push argv
  is `push origin HEAD:refs/heads/<branch>`. GraphQL uses `--input` JSON so a body that
  starts with `@` is posted as written. GHES argv is
  `api --hostname <host> graphql --input -` (`--hostname` after `api`). `gh_graphql` retries
  transient transport flakes (three attempts) so one TLS timeout does not Halt the Watch.
  Non-transient `gh` errors stay Halted on the first miss.
- Glossary terms stay in `CONTEXT.md`. This ADR holds the verify/publish facts; do not dump
  them into the glossary.
