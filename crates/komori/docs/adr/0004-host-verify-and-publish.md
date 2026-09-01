# 0004 — Host verify and publish

Status: accepted

## Decision

After a turn, the **host** verifies the work tree, then publishes: ff-push, confirm the remote
PR head OID contains `produced_commit`, then post a thread reply. The agent never talks to
GitHub. Reply text is an argument. Never auto-close a review thread. Never force-push.

Verify order is fixed; any earlier miss skips the rest:

1. Clean tree (`checkout::dirty_paths` empty). Non-empty is Halted (`dirty tree we did not make`).
2. HEAD vs `baseline_oid`. Detached (`current_branch` is `None`) is Halted. HEAD equals
   baseline is Parked (no commit). Baseline is not an ancestor of HEAD
   (`git merge-base --is-ancestor <baseline> HEAD`) is Halted. Else `produced_commit = HEAD`.
3. Optional check argv (`Option<&[String]>`, cwd = work path). `None` or empty skips. Non-zero
   exit is Parked (red check). Do not scan `.koi/sensors/` here. Do not push or reply on Parked.

Publish (one unit; Halted returns before the reply):

4. `git push origin HEAD:refs/heads/<branch>` with no `--force`, `-f`, or `--force-with-lease`.
   Missing `origin` or non-zero push is Halted. Never reply on a local-only commit.
5. Re-read `repository.pullRequest.headRefOid` via injected `gh` GraphQL (`owner` / `name` /
   `number` from `checkout::Remote` + PR). The remote OID **contains** our commit:
   `git merge-base --is-ancestor <produced_commit> <remote_oid>` (self counts). Fail or OID
   absent from the local object db is Halted. Do not reply.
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
`api`; for `github.com` omit it. Path-touch is not evidence. Persist on Replied: `state = replied`,
`produced_commit`, `reply_id`; leave `baseline_oid` / `attempt` / seen-version as the caller
passed them. On Parked: `state = parked` (do not increment `attempt`). On Halted:
`state = halted`. Caller `persist::save`s; this slice mutates the record.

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
  wrong test.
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

- `crates/komori` gains a `host` module: `verify`, `publish`, `verify_then_publish`, `Gh`
  program injection. Re-exported from `lib.rs`. `src/main.rs` stays name/version/about only.
  No live `gh`. No tokio. No new crates. `tempfile` stays a dev-dependency. `tori` stays
  unused here.
- Tests use temp git repos plus a local bare `origin` (file path; dummy HTTPS origin cannot
  receive a push) and a mock `gh` script that logs argv and prints fixture JSON. `cargo test
  -p komori` must pass with `gh` missing from PATH.
- The only GraphQL mutation in this module is `addPullRequestReviewThreadReply`. Push argv
  is `push origin HEAD:refs/heads/<branch>`. GraphQL uses `--input` JSON so a body that
  starts with `@` is posted as written. GHES argv is
  `api --hostname <host> graphql --input -` (`--hostname` after `api`).
- Glossary terms stay in `CONTEXT.md`. This ADR holds the verify/publish facts; do not dump
  them into the glossary.
