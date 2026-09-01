# 0003 — Checkout, worktree, and preflight

Status: accepted

## Decision

If the invoking checkout already has the PR branch, work there (in-place). Otherwise create
one dedicated worktree at `{worktrees_root}/{repo}-komori-worktree`, where the default
`worktrees_root` is `{HOME}/.koi/komori/worktrees` (`HOME` via `std::env::var_os("HOME")`).
The dest name uses the parsed repo, prefix `<repo>-komori-worktree`. If another worktree
already holds the branch, preflight fails and the error names that worktree's path. Do not
switch or fast-forward the invoking checkout.

`origin` is parsed from `git remote get-url origin` into `{host}` / `{owner}` / `{repo}`.
Accepted URL shapes: `https://{host}/{owner}/{repo}.git`, `https://{host}/{owner}/{repo}`,
`git@{host}:{owner}/{repo}.git`, `ssh://git@{host}/{owner}/{repo}.git`. A trailing `.git` is
stripped. `{host}` is the GitHub hostname (`github.com` or GHES), not the machine hostname.
Missing or unparseable `origin` is Halted.

Preflight acquires the sibling watch lock (`persist::acquire` on
`watch_path(git_common_dir(invoking), host, owner, repo, pr)`) before adding a worktree.
`LockHeld` is Halted. Do not steal. The caller holds the returned `WatchLock`.

Draft PRs are allowed. Preflight does not call `gh pr ready` and does not fail when
`is_draft` is true.

In-place with a dirty tree (`git status --porcelain` non-empty) is Halted. Invoking dirt is
ignored when adding a dedicated worktree. If the dest already exists as a worktree on the
target branch, reuse it. If the dest path exists and is not that worktree, Halted; do not
delete leftovers. Local `refs/heads/<branch>` is used when present; otherwise
`origin/<branch>` via `git worktree add --track -b`. No `git fetch`. Neither ref is Halted.

## Context

komori watches one PR in one work tree. Git allows a branch to be checked out in only one
worktree. The invoking checkout is the folder where the user launched komori; moving `HEAD`
there would surprise them. Persist already keys the watch file by host/owner/repo/PR and
takes those parts as arguments; this slice is what fills them from `origin`. The lock from
ADR-0002 must be held before a dedicated worktree is added so two komori processes do not
share a PR.

## Why

- **In-place when already on the branch.** Git will not give a second checkout of the same
  branch. Working in the invoking tree is the only legal option then.
- **Dedicated worktree when the branch is free.** Leaves the invoking `HEAD` put. The dest
  lives under `~/.koi/komori/worktrees/`, not under repo-root `.koi/` and not next to the
  user's other checkouts unless they already occupy the branch.
- **Foreign fail names the path.** The user can see which folder holds the branch. Refusing
  silently or stealing that checkout would hide the conflict.
- **Origin parse fills persist keys.** `{host}` must be the GitHub hostname so github.com and
  GHES do not share a watch file. The machine hostname is the wrong key.
- **Lock before add.** The watch file identity is the repo; the worktree is a tool for that
  identity. Holding the lock first matches Halted: lock held.
- **Draft PRs are watched.** Requiring `gh pr ready` would hide the inbox this tool exists
  to sit with.

## Considered options

- **Issue #51 refuse-if-wrong-branch** — rejected: safe, and useless unless the user is
  already on the PR branch. In-place plus a dedicated worktree is what git actually allows.
- **In-place fast-forward checkout of a different branch** — rejected: would move the
  invoking `HEAD` under the user. Do not `checkout`, `switch`, or fast-forward that tree.
- **Extra worktrees per thread** — rejected: v1 is one repo, one PR, one worktree (or the
  invoking checkout when it already holds the branch). Sequential turns.

## Consequences

- `crates/komori` gains a `checkout` module: `parse_origin_url` / `origin_remote`, `resolve`,
  `add_worktree`, `preflight` → `Prepared { path, lock, remote }`. Re-exported from `lib.rs`.
  `src/main.rs` stays name/version/about only. No live `gh`. No tokio. No new crates.
  `tempfile` stays a dev-dependency. `tori` stays unused here.
- Tests use temp git repos and inject `worktrees_root`. They must not write the default
  `~/.koi/komori/worktrees/` path. Git is required (same as `git_common_dir` tests).
- Persist API is unchanged: this slice only calls `acquire` / `watch_path` / `git_common_dir`.
  Glossary terms stay in `CONTEXT.md`. This ADR holds the checkout/preflight facts; do not
  dump them into the glossary.
