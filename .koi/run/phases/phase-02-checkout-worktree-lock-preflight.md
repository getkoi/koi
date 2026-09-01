# Phase 02 — Checkout, worktree, lock, preflight

Status: see this phase's heading in `BACKLOG.md` (source of truth; do not mirror tags here).

> **How-to contract** for one slice — not an essay, not a tutorial. Write it in step 3 of `next`
> (skip if the file already exists), or during `iterate` before `next`/yokai runs. Fill **Outcome** in
> `next` step 6. When the driver runs Plan → Build → Seal, this plan is the **spec** the self-correction
> loop converges against (Plan is skipped when this file is already on disk). **Explicitly out** is the
> scope guard.

## Outcome

`crates/komori` gained `checkout`: parse `origin` into `{host, owner, repo}`, `resolve` (`InPlace` / `Add` / `Foreign { path }`), `add_worktree`, and `preflight` → `Prepared { path, lock, remote }`. In-place when the invoking checkout already has the PR branch (dirty porcelain Halted); otherwise one dedicated `{worktrees_root}/{repo}-komori-worktree` (invoking `HEAD` stays put; invoking dirt ignored). Foreign worktree Halted and the error names that path; dest that already holds the branch is reused. Lock is `persist::acquire` before add (`LockHeld` Halted). Origin fills persist keys (HTTPS + SSH; `{host}` is GitHub hostname). `is_draft` does not halt. No `git fetch` / `checkout` / `switch` of the invoking tree. No live `gh`. Stub CLI unchanged. `tori` still unused. ADR-0003 accepted. Tests are temp git repos with injected `worktrees_root`. Full bar green: `10-fmt.sh`, `20-clippy.sh`, `30-test.sh`.

## Goal & scope

**In scope:** Library functions in `crates/komori` that (1) parse `origin` into GitHub
`host` / `owner` / `repo`, (2) choose the work tree for a named PR branch, (3) add a
dedicated komori worktree when the branch is free, (4) fail closed when another worktree
already holds it, and (5) compose that with the P1 sibling lock and the draft-PR allow
rule. No live `gh`. No agent. Stub CLI stays stub.

- **Invoking checkout.** The work tree the caller passes (tests use a temp repo). Read its
  current branch with `git rev-parse --abbrev-ref HEAD` (`HEAD` ⇒ detached — not the PR
  branch). Do **not** `checkout`, `switch`, or fast-forward this tree.
- **Resolve.** Compare the invoking checkout's current branch to the target branch name
  (argument — this slice does not resolve a PR number via `gh`):
  - Same branch ⇒ **in-place**: work path is the invoking checkout.
  - Else list `git worktree list --porcelain`. If any other entry has
    `branch refs/heads/<target>`, **foreign**: fail and include that worktree path in the
    error (Halted). The invoking checkout is never the "other" tree in this case.
  - Else the branch is free ⇒ **add** a worktree (below).
- **Dedicated worktree.** Parent dir
  `{worktrees_root}/{repo}-komori-worktree` where default
  `worktrees_root` is `{HOME}/.koi/komori/worktrees` (`HOME` via
  `std::env::var_os("HOME")`, same as yokai `home_dir`). Callers (and every test) pass an
  explicit `worktrees_root` so nothing writes the real home path. Create the parent. Then
  `git worktree add <dest> <branch>` from the invoking checkout when a local branch exists;
  if only `origin/<branch>` exists, `git worktree add --track -b <branch> <dest> origin/<branch>`.
  If neither ref exists, Halted (no such branch). Do not `git fetch`.
- **Reuse.** If `<dest>` already exists as a worktree on the target branch, reuse it
  (do not add a second). If the path exists and is not that worktree, Halted. Do not
  `rm -rf` leftovers.
- **In-place dirty.** If resolve is in-place and `git status --porcelain` is non-empty,
  Halted (dirty tree we did not make). Porcelain parse matches yokai `dirty_paths` (skip
  two status chars + space). When resolve is add, invoking dirt is ignored — the new tree
  starts clean and the invoking checkout stays put.
- **Remote parse.** `git remote get-url origin` from the invoking checkout. Accept
  `https://{host}/{owner}/{repo}.git`, `https://{host}/{owner}/{repo}`,
  `git@{host}:{owner}/{repo}.git`, `ssh://git@{host}/{owner}/{repo}.git`. Strip a trailing
  `.git`. `{host}` is the hostname (`github.com` or GHES), not `uname -n`. Missing
  `origin` or unparseable URL ⇒ Halted. Persist still takes the parsed parts as arguments;
  this slice is what fills them.
- **Lock.** Preflight calls `persist::acquire` on
  `watch_path(git_common_dir(invoking), host, owner, repo, pr)` **before** adding a
  worktree. `LockHeld` ⇒ Halted. Return the `WatchLock` so the caller holds it. Do not
  steal. Do not reimplement the lock.
- **Draft PRs.** Allowed. Preflight does not call `gh pr ready` and does not fail when a
  caller marks `is_draft == true`. A unit test proves draft does not halt.
- **Command style.** `std::process::Command` (same as `persist::git_common_dir`). No tokio.
- **ADR-0003** at `crates/komori/docs/adr/0003-checkout-worktree-and-preflight.md`:
  six-section outline from CONTEXT › Deliverable spec model. Decision facts: in-place when
  the invoking checkout already has the PR branch; otherwise one dedicated worktree under
  `~/.koi/komori/worktrees/` with prefix `<repo>-komori-worktree`; foreign worktree ⇒ fail
  and name the path; never switch or ff the invoking checkout; draft PRs allowed; `origin`
  parse fills `{host}`/`{owner}`/`{repo}`; lock acquire is part of this preflight.
  Considered: issue #51 refuse-if-wrong-branch; in-place `ff-checkout` of a different
  branch; extra worktrees per thread.
- **Deps.** No new crates. `tempfile` stays a **dev-dependency**. `tori` path dep stays
  unused.
- **Tests in the crate.** Temp git repos (`git init`, local branches, extra worktrees).
  Gate of this slice: in-place / add / foreign-worktree fail (checklist below).

`.koi/run/DESIGN.md` is binding for later human-facing chrome; this phase ships none.

**Explicitly out:**

- Live `gh` / GraphQL / `gh auth status` / `gh pr view` / `gh pr ready`. Resolving a PR
  number to a branch name. "PR exists" as a network check (P5).
- Host verify after a turn: expected-commit clean tree, `HEAD` moved vs baseline OID,
  `--check`, ff-push, remote PR-head OID, host reply post, mocked `gh` publish (P3).
- Agent, `TurnRequest`, prompts, `--inherit-koi`, bot allowlist, tori adapter-tool
  preflight (P4).
- Headless Watch loop, poll timer, `--check` / sensors fallback, cost/attempt caps,
  `komori.yml`, flags-first CLI (P5).
- `--guarded` approvals (P6).
- TUI / watch cockpit, `SupervisorEvent`, glyphs, `[q]`/`[x]`/`[r]`/`[p]`/`[t]`. Do not
  implement DESIGN.md chrome here.
- Full clap surface (PR number, `--branch`, `--url`, `--headless`, `--guarded`, …).
  `src/main.rs` stays name/version/about only.
- Switching or fast-forwarding the invoking checkout onto the PR branch. `git checkout`,
  `git switch`, `git pull`, `git fetch`.
- A second worktree for a second thread or a second PR. Parallel turns. Cloud VM.
- Writing the default `~/.koi/komori/worktrees/` from tests (always inject
  `worktrees_root`). Writing under repo-root `.koi/`.
- Inbox classify / watch-file schema changes. Persist API stays; this slice only *calls*
  `acquire` / `watch_path` / `git_common_dir`.
- Stealing a lock whose pid is dead; `flock`; a lock under `/tmp` or `~/.koi/`.
- `{host}` = machine hostname. Sandbox. Daemon/launchd/systemd.
- Auto-resolve; claiming a thread was "fixed"; force-push; CI/rebase/merge.
- Types or modules in `crates/yokai` or `crates/tori`. Do not call `tori`. Do not copy
  yokai doctor checks (agent binary, working folder, sensors, sandbox).
- Rewriting yokai ADR-0005 / ADR-0039; site MDX; README "What ships".
- Using yokai/junji **phase**, **gate**, **contract**, or **Build** in komori crate docs or
  type names (this junji plan file may use them about *this* slice).

## Port from / change

- [getkoi/koi#51](https://github.com/getkoi/koi/issues/51) — **CLI** preflight line (repo
  remote parse, lock not held); **Open questions** #1 (refuse vs ff-checkout — PLAN
  overrode both) and #2 (draft PRs — locked: watch anyway). Do not take the issue's
  "PR is on this checkout's branch (or we can ff-checkout it)".
- `.koi/run/CONTEXT.md` L75–81 (Worktree / Invoking checkout), L92 (Checkout lock),
  L95 (one worktree), L103 (Draft PRs).
- `.koi/run/PLAN.md` L38–41, L51–54 — why in-place + dedicated worktree, not refuse and
  not in-place checkout of a different branch.
- `crates/komori/src/persist.rs` — `git_common_dir` `Command` shape; `acquire` / `LockHeld`
  / `watch_path`; tests pass `host`/`owner`/`repo`/`pr` as literals until this slice
  parses them.
- `crates/yokai/src/vcs.rs` L37–70 (`head` / inside-work-tree), L72–95 (`dirty_paths`
  porcelain), L432–506 (tempdir + `git init` test fixture). Use `std::process::Command`,
  not `tokio::process::Command`.
- `crates/yokai/src/preflight.rs` L485–493 — fail-fast *posture* only (any fail ⇒ stop).
  Do not port doctor checks, `Level`/`Check`, sandbox, or sensors.
- `crates/yokai/src/sandbox.rs` L79–81 — `HOME` via `std::env::var_os("HOME")`.
- Exemplar ADR outline: `crates/komori/docs/adr/0002-inbox-identity-and-watch-file.md`.
  Next file is `0003-`.

Do not open `crates/yokai/src/tui.rs`, `supervisor.rs`, or `crates/tori/src/` for this slice.

## Approach

1. Read the Port-from files. Confirm resolve never calls `checkout`/`switch`, and that
   `{host}` comes from `origin`, not the machine name.
2. Add module `checkout` (resolve, add, list, remote parse, compose preflight). Re-export
   from `lib.rs`. Leave `main.rs` unchanged. No new Cargo deps. No tokio.
3. `parse_origin_url(&str) -> Result<{host, owner, repo}>` plus
   `origin_remote(invoking) -> git remote get-url origin`. Cover the four URL shapes.
4. `current_branch` / `worktree_list --porcelain` / `dirty_paths` as sync git helpers.
   `resolve(invoking, branch) -> InPlace | Add | Foreign { path }`.
5. `add_worktree(invoking, dest, branch)` only when resolve says Add. Default dest
   `{worktrees_root}/{repo}-komori-worktree`. Reuse dest if it already holds that branch.
6. `preflight(invoking, branch, pr, worktrees_root, is_draft) -> Prepared { path, lock,
   remote }`: parse origin → `git_common_dir` + `acquire` → resolve → add if needed.
   `is_draft` must not fail. In-place + dirty ⇒ Halted. Foreign ⇒ Halted with path.
   `LockHeld` ⇒ Halted.
7. Write ADR-0003 with the six sections. Do not dump the decision into the glossary.
8. Temp-repo tests (must-now): in-place when invoking is already on the branch (path is
   the temp repo; no new worktree); add when invoking is on `main` and `feat/pr` exists
   only as a local branch — dest is under the injected root and `rev-parse --abbrev-ref`
   there is `feat/pr`, invoking `HEAD` unchanged; foreign when a second worktree already
   holds `feat/pr` — error contains that path, dest is not created; lock held then
   acquire-after-release; `is_draft == true` does not halt; HTTPS + SSH origin parse;
   in-place dirty Halted; missing origin Halted. Then the full bar.

## Risks & mitigations

- **Tests write `~/.koi/komori/worktrees/`** → `worktrees_root` is a required argument on
  add/preflight in tests; default home path is only for the no-override helper.
- **Resolve checks out the invoking tree** → no `git checkout` / `git switch` / `git pull`
  in the module; in-place test asserts invoking HEAD is unchanged after add-path cases.
- **`git worktree add` while invoking already holds the branch** → resolve must return
  InPlace first; never Add in that case.
- **Foreign fail omits the path** → `Foreign` carries the porcelain `worktree` path;
  assertion is substring of that path.
- **Tokio sneaks in because yokai vcs is async** → copy the git *argv* and porcelain
  parse only; keep `std::process::Command`.
- **Lock reimplemented under `/tmp`** → call `persist::acquire`; Halted is `LockHeld`.
- **`{host}` from `uname`** → parse `origin` only; tests use `github.com` and a GHES host.
- **Draft check becomes `gh pr ready`** → no `gh` in this module; `is_draft` is a bool.
- **Glossary leak** → grep new crate files for `phase` / `gate` / `contract` / `Build` /
  `babysit` / `done` as a state name before sealing.

## Tests & parity gate

Passing means the slice tests above are green **and**:

- `bash .koi/sensors/10-fmt.sh` — `cargo fmt --all -- --check`
- `bash .koi/sensors/20-clippy.sh` — `cargo clippy --all-targets -- -D warnings`
- `bash .koi/sensors/30-test.sh` — `cargo test` (workspace, including new komori tests)

No live GitHub. `cargo test -p komori` must not require `gh` or network. Worktree tests
require `git` (already assumed by P1 `git_init_common_dir_resolver`).

## Acceptance checklist

- [ ] In-place: invoking checkout already on the PR branch → work path is that checkout;
      no dest created under `worktrees_root`.
- [ ] Add: branch free → `git worktree add` under
      `{worktrees_root}/{repo}-komori-worktree`; invoking `HEAD` unchanged.
- [ ] Foreign: another worktree holds the branch → fail and the error names that path.
- [ ] Lock: second `acquire` / preflight is Halted; release then acquire works.
- [ ] Draft: `is_draft == true` does not halt; no `gh pr ready`.
- [ ] `origin` parse fills `host` / `owner` / `repo` (HTTPS + SSH); ADR-0003 uses the
      six-section outline.
- [ ] No live `gh`, no CLI flags, no TUI, no yokai/tori src edits.
- [ ] Full verification bar exits 0 (language gates + repo gates).
- [ ] Backlog compacted (this phase `[done]`; carry-forward updated); committed per standing overrides.
