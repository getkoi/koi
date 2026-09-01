# Backlog

**Reference — position.** Next action, phase list, carry-forward. Compacted as phases complete.

**Next action:** `/junji next`

See `.koi/run/CONTEXT.md` (facts / bar), `.koi/run/PLAN.md` (why), and `.koi/run/METHOD.md` (the
"do the next task" protocol).

Status tags (exactly one per heading): `[todo]` `[planning]` `[building]` `[sealing]` `[done]`.
Exactly one strategy tag after optional `[gated]` and before status: `[plain]` or `[swarm]` (`refine`
and `iterate` always name it). Optional `[gated]` prefix for a phase that must not auto-run (destructive,
irreversible, or needs a human decision).

## Carry-forward decisions

- Standing overrides: branch `feat/komori`; commit locally, never push.
- Crate: `crates/komori` is a workspace member (explicit `members` list in root `Cargo.toml`). Bin+lib, edition 2021, version `0.1.0`, MIT. Workspace-crate dep is `tori` only (`path = "../tori"`). Host crates: `clap` (derive) + `anyhow` + `serde` (`derive`) + `serde_json`. `tempfile` is a **dev-dependency**. Stub CLI is still `name` / `version` / `about` only — no positional PR, no flags.
- ADR-0001 (`crates/komori/docs/adr/0001-own-crate-tori-only.md`) is accepted: own crate, not `yokai komori`, not a junji verb. `--inherit-koi` copies `agent` / `model` / `effort` from `.koi/run/config.yml` and nothing else (flag lands in P4). Do not rewrite yokai ADR-0005 / ADR-0039 membership sentences (stale "tori, yokai, koi" stays).
- Glossary lives in `crates/komori/CONTEXT.md`. Do not use yokai/junji **phase**, **gate**, **contract**, or **Build**. `tori` path dep has no call sites yet (P4). Workspace does not enable `unused_crate_dependencies`.
- `host_linux_arch` in `crates/yokai/src/sandbox.rs` is `std::env::consts::ARCH` (clippy `needless_match`). No yokai/tori src in P0–P2. Do not add komori types to those crates beyond later `TurnRequest` use.
- `install.sh` installs `crates/komori` beside koi and yokai (PATH probe + `/usr/local/bin` copy note). Sandbox ELF scripts untouched. `.gitignore` ignores `.koi/` (HEAD `1941ae0`); phase plans under `.koi/run/phases/` are force-added.
- Inbox: parse `data.repository.pullRequest.reviewThreads.nodes`. Latest comment = last `comments.nodes` `(id, updatedAt)` (not max-`updatedAt`). Empty `comments.nodes` omitted. `isResolved == true` dropped; `isOutdated` kept. Sibling PR `comments` / `issueComments` ignored. Modules: `inbox` (`parse_review_threads`, `classify`, `is_quiet`, `ThreadState`) and `persist` (`WatchFile`, `ThreadRecord`, `watch_path`, `acquire` / `WatchLock` / `LockHeld`, `load` / `save`, `git_common_dir`). Re-exported from `lib.rs`. Author login is parsed; bot filter is P4. Fixtures: `crates/komori/tests/fixtures/graphql_{mixed,new_comment,edited_comment}.json` — no live `gh`.
- Thread states (serde snake_case): `unseen` / `working` / `replied` / `parked` / `halted`. Matching version keeps the persisted state (including `working`; this slice does not recover a stale `working`). `replied` / `parked` return to `unseen` when the last comment id or `updatedAt` changes. `halted` does not wake. Quiet is `is_quiet` (zero unseen among classified threads); parked may be `> 0`; quiet is not an exit (Watch loop is P5).
- Watch file: `{git-common-dir}/komori/{host}/{owner}/{repo}/{pr}.json` with sibling `{pr}.lock`. `{host}` is the GitHub hostname (`github.com` or GHES), not `uname -n`. `{pr}` has no `#`. Exclusive-create lock; Drop unlinks; second acquire is `LockHeld` (Halted: lock held). Do not steal. Persist helpers still take `host` / `owner` / `repo` / `pr` as arguments; `checkout::origin_remote` + `parse_origin_url` now fill them. `git_common_dir(cwd)` runs `git rev-parse --git-common-dir` and joins relative output to cwd.
- Watch JSON snake_case: top-level `host`, `owner`, `repo`, `pr`; thread map → `state`, `seen_comment_id`, `seen_updated_at`, `baseline_oid`, `attempt`, `produced_commit`, `reply_id`. OID / commit / reply stay `null` until P3. ADR-0002 (`crates/komori/docs/adr/0002-inbox-identity-and-watch-file.md`) is accepted.
- Checkout module `crates/komori/src/checkout.rs` (re-exported from `lib.rs`): `parse_origin_url`, `origin_remote`, `current_branch`, `dirty_paths`, `resolve`, `add_worktree`, `preflight`, `default_worktrees_root`, `dedicated_worktree_dest`. Types: `Remote { host, owner, repo }`, `Resolve::{InPlace, Add, Foreign { path }}`, `Prepared { path, lock, remote }`, `Halted { reason }` (anyhow-wrapped). `std::process::Command` only; no tokio; no new crates. Stub CLI still `name` / `version` / `about`. `tori` still unused. Branch name is an argument — no `gh pr view`.
- Resolve: `git rev-parse --abbrev-ref HEAD` (`HEAD` ⇒ detached, not the PR branch). Same as target ⇒ `InPlace`. Else `git worktree list --porcelain`; another entry with `branch refs/heads/<target>` that is not the invoking path ⇒ `Foreign { path }`. Else `Add`. Never `checkout` / `switch` / `pull` / `fetch` the invoking tree.
- Dedicated dest: `{worktrees_root}/{repo}-komori-worktree`. Default root `{HOME}/.koi/komori/worktrees` (`HOME` via `std::env::var_os("HOME")`). Callers and tests pass `worktrees_root` — tests must not write the real home path. Local `refs/heads/<branch>` ⇒ `git worktree add <dest> <branch>`; else `origin/<branch>` ⇒ `--track -b <branch> <dest> origin/<branch>`; neither ref ⇒ Halted. If dest already is a worktree on that branch, preflight reuses it (`Foreign` whose path is dest). Dest exists and is not that worktree ⇒ Halted; do not `rm -rf` leftovers.
- Preflight order: parse origin → `git_common_dir` + `persist::acquire` → resolve → add if needed. `LockHeld` ⇒ Halted (do not steal); caller holds `Prepared.lock`. In-place + non-empty `git status --porcelain` ⇒ Halted (`dirty_paths` skips two status chars + space). Add ignores invoking dirt. `is_draft` does not halt (no `gh pr ready`).
- Origin: `git remote get-url origin`. Accepted: `https://{host}/{owner}/{repo}.git`, `https://{host}/{owner}/{repo}`, `git@{host}:{owner}/{repo}.git`, `ssh://git@{host}/{owner}/{repo}.git`. Strip trailing `.git`. `{host}` is the GitHub hostname, not `uname -n`. Missing or unparseable origin ⇒ Halted. ADR-0003 (`crates/komori/docs/adr/0003-checkout-worktree-and-preflight.md`) is accepted.

## Tasks

### [plain] [done] P0 - Scaffold crates/komori + glossary
Workspace member `crates/komori` (bin+lib, tori-only) with glossary, ADR-0001, map/install/orientation rows. Clippy one-liner on yokai `host_linux_arch`. Bar green.

### [plain] [done] P1 - Inbox identity, persist, thread states
Unresolved+unseen `reviewThreads` (last-comment version), watch file + sibling lock under git-common-dir, wake/quiet/halted rules. ADR-0002. Fixture tests; no live `gh`. Bar green.

### [plain] [done] P2 - Checkout, worktree, lock, preflight
In-place if invoking checkout already has the PR branch; else one dedicated `{worktrees_root}/{repo}-komori-worktree`. Foreign worktree fail names the path. Origin parse fills persist keys; lock before add. Draft PRs allowed. ADR-0003. Temp-repo tests; no live `gh`. Bar green.

### [plain] [todo] P3 - Host verify + publish
depends_on: P1, P2. Clean tree, HEAD moved, check, ff-push, remote OID, host posts drafted reply. Never auto-resolve. No tori turn yet — reply text is an argument. Read #51 host contract; yokai `vcs.rs`. Gate: git-fixture tests; mocked `gh` reply; no resolve mutation.

### [plain] [todo] P4 - Dispatch one turn
depends_on: P1. `crates/komori/prompts/`, fenced comment, forbid `gh`/resolve, `--inherit-koi`, bot allowlist. Fresh `TurnRequest` via tori. Read `crates/tori/src/lib.rs`, `crates/yokai/prompts/`. Gate: prompt-assembly tests; inherit copies only agent/model/effort.

### [plain] [todo] P5 - Headless supervisor loop
depends_on: P2, P3, P4. Watch → dispatch → verify → publish. `--headless`, `--check` / sensors fallback, cost/attempt caps, `komori.yml`, flags first. Quiet does not exit. Gate: loop tests — same body not re-dispatched; park on red check; quiet-with-parked stays watching.

### [plain] [todo] P6 - Guarded dispatch + publish
depends_on: P5. `--guarded`: approve before dispatch and before publish (push+reply one stop). Headless reads stdin or fails closed if no TTY. Gate: tests that skip publish on deny; autonomous path unchanged.

### [plain] [todo] P7 - Watch cockpit TUI
depends_on: P5, P6. Yokai cousin per `.koi/run/DESIGN.md`: header · gauge · inbox · stream · footer. No kitsune/rail/backlog. Keys `[q]` `[x]` `[r]` `[p]` `[t]`. Read `crates/yokai/src/tui.rs` (shape only), DESIGN.md. Gate: crate tests + bar; TUI is a `SupervisorEvent` view.

