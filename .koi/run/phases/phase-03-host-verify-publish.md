# Phase 03 — Host verify + publish

Status: see this phase's heading in `BACKLOG.md` (source of truth; do not mirror tags here).

> **How-to contract** for one slice — not an essay, not a tutorial. Write it in step 3 of `next`
> (skip if the file already exists), or during `iterate` before `next`/yokai runs. Fill **Outcome** in
> `next` step 6. When the driver runs Plan → Build → Seal, this plan is the **spec** the self-correction
> loop converges against (Plan is skipped when this file is already on disk). **Explicitly out** is the
> scope guard.

## Outcome

`crates/komori` gained `host`: `verify` (clean tree → detached → HEAD vs `baseline_oid` / ancestor → optional check argv), `publish` (empty body Halted before push; `git push origin HEAD:refs/heads/<branch>` with no `--force`/`-f`/`--force-with-lease`; GraphQL `headRefOid` must contain `produced_commit`; then `addPullRequestReviewThreadReply`), and `verify_then_publish` which writes Replied / Parked / Halted onto `&mut ThreadRecord` without incrementing `attempt`. Parked: red check; HEAD did not move. Halted: dirty tree; detached; baseline not ancestor of HEAD; non-ff / push fail; remote OID does not contain our commit; `gh` fail; empty body; missing `baseline_oid`. `Gh.program` is injected; argv is `{program} api [--hostname <host>] graphql --input -` with JSON on stdin (`--hostname` after `api`; omit for `github.com`; no `-f`/`-F`). Never `resolveReviewThread`. Never reply on a local-only commit. Path-touch is not a gate. No `.koi/sensors/` scan (P5). Stub CLI unchanged. `tori` still unused. ADR-0004 accepted. Tests are temp git repos with a local bare `origin` plus a mock `gh` script — no live `gh`. Full bar green: `10-fmt.sh`, `20-clippy.sh`, `30-test.sh`.

## Goal & scope

**In scope:** Library functions in `crates/komori` that run the **host contract** after a
turn: verify, then publish (ff-push + remote OID + host thread reply). No agent. No
Watch loop. Reply text is an argument. `gh` is injected and mocked. Never auto-resolve.
Stub CLI stays stub.

Order is fixed. Any earlier miss skips the rest. The agent claiming "fixed" is not an
input.

1. **Clean tree.** `checkout::dirty_paths(work)` empty. Non-empty ⇒ **Halted** ("dirty
   tree we did not make"). Uncommitted / staged / untracked leftover is not a commit we
   expected.
2. **HEAD moved vs baseline.** `git rev-parse HEAD` compared to the thread's
   `baseline_oid` (OID stored when the turn started; this slice takes it as an
   argument). Detached (`checkout::current_branch` is `None`) ⇒ **Halted**. HEAD equals
   baseline ⇒ **Parked** (no commit; unactionable). Baseline is not an ancestor of HEAD
   (`git merge-base --is-ancestor <baseline> HEAD` fails) ⇒ **Halted** (history
   rewritten / head moved). Else `produced_commit = HEAD`.
3. **Check.** Optional argv (`Option<&[String]>` — one command + args, cwd = work
   path). `None` or empty ⇒ skip. Non-zero exit ⇒ **Parked** (red check). Do **not**
   scan `.koi/sensors/` here (P5). Do not push or reply on Parked.
4. **ff-push.** From the work path, `git push origin HEAD:refs/heads/<branch>` with
   **no** `--force`, `-f`, or `--force-with-lease`. Missing `origin` or non-zero push
   (non-ff, rejected, auth) ⇒ **Halted**. Never reply on a local-only commit.
5. **Remote OID.** Re-read PR head via injected `gh` GraphQL
   `repository.pullRequest.headRefOid` (`owner` / `name` / `number` from
   `checkout::Remote` + PR). CONTEXT wins: the remote OID **contains** our commit —
   `git merge-base --is-ancestor <produced_commit> <remote_oid>` (self counts). Fail or
   OID absent from the local object db ⇒ **Halted**. Do not reply.
6. **Host reply.** GraphQL `addPullRequestReviewThreadReply` with
   `pullRequestReviewThreadId` + `body` (the argument). Parse
   `data.addPullRequestReviewThreadReply.comment.id` into `reply_id`. Empty body ⇒
   **Halted**. Never `resolveReviewThread`, never `gh pr review`, never REST resolve.
   That reply is the **replied** transition.

- **Park vs Halt.** Parked: red check; HEAD did not move. Halted: dirty tree; detached;
  baseline not ancestor of HEAD; non-ff / push fail; remote OID does not contain our
  commit; `gh` fail; empty body. Reuse `checkout::Halted`. Park is a distinct outcome
  (not `Halted`).
- **Publish is one unit.** Push + remote OID + reply are `publish`. Verify is
  `verify`. A composing helper runs verify then publish and writes the
  `ThreadRecord`. P6 will wrap **publish** (not verify) with one approval.
- **Persist.** On Replied: `state = replied`, `produced_commit = Some(sha)`,
  `reply_id = Some(id)`; leave `baseline_oid` / `attempt` / seen-version as the caller
  passed them. On Parked: `state = parked` (do not increment `attempt` — caps are P5).
  On Halted: `state = halted`. Caller `persist::save`s; this slice mutates the record.
- **`gh` injection.** `Gh { program: PathBuf }` (or equivalent) runs
  `program api graphql …`. Tests pass a script, never the real `gh`. For
  `host != "github.com"`, pass `--hostname <host>`; for `github.com` omit it. No
  network.
- **Path-touch is not a gate.** Do not require the commit to change the thread path.
- **Command style.** `std::process::Command`. No tokio. No new crates. Reuse
  `checkout::dirty_paths` / `current_branch` / `Halted`. Do not reimplement porcelain.
- **ADR-0004** at `crates/komori/docs/adr/0004-host-verify-and-publish.md`: six-section
  outline from CONTEXT › Deliverable spec model. Decision facts: host-only GitHub
  writes; ff-push only; remote OID must contain `produced_commit` before reply; never
  auto-resolve; red check parks; dirty / detached / non-ff / missing remote containment
  halt. Considered: agent `gh`; auto-resolve; force-with-lease; path-touch as gate;
  reply before remote OID.
- **Deps.** No new crates. `tempfile` stays a **dev-dependency**. `tori` path dep stays
  unused.
- **Tests in the crate.** Temp git repos + a **local bare** `origin` (not GitHub).
  Mock `gh` script logs argv and prints fixture JSON. Gate of this slice: git-fixture
  verify/push + mocked reply with **no** resolve mutation (checklist below).

`.koi/run/DESIGN.md` is binding for later human-facing chrome; this phase ships none.
Do not print `host  ff-push` / `host  reply` stream lines (P7).

**Explicitly out:**

- Agent, `TurnRequest`, `crates/komori/prompts/`, fenced comment, `--inherit-koi`, bot
  allowlist, tori adapter-tool preflight (P4). Reply text is an argument, not drafted
  here. Do not call `tori`.
- Headless Watch loop, poll timer, `--check` CLI flag, `.koi/sensors/` fallback when
  `--check` is omitted, cost/attempt caps, `komori.yml`, flags-first CLI (P5). `attempt`
  is not incremented here.
- `--guarded` approvals before dispatch or publish (P6). This slice publishes when
  verify is Ready; it does not wait.
- TUI / watch cockpit, `SupervisorEvent`, glyphs, `[q]`/`[x]`/`[r]`/`[p]`/`[t]`, stream
  `host  ff-push` / `host  reply` lines. Do not implement DESIGN.md chrome here.
- Full clap surface (PR number, `--check`, `--headless`, `--guarded`, …).
  `src/main.rs` stays name/version/about only.
- Live `gh` / live GraphQL / `gh auth status` / `gh pr view` / `gh pr ready`.
- `resolveReviewThread` or any review mutation other than
  `addPullRequestReviewThreadReply`. Auto-resolve. Claiming a thread was "fixed."
- Force-push / `--force-with-lease`. Reply on a commit that never reached the remote
  PR head.
- Path-touch as evidence. Conversation-tab issue comments (`gh pr comment`).
- Checkout/resolve/worktree/lock changes. Do not `checkout` / `switch` / `pull` /
  `fetch` the invoking tree. Preflight stays P2.
- Inbox classify / GraphQL parse / watch-path / lock changes. Persist schema stays;
  this slice **fills** `produced_commit` / `reply_id` (and may read `baseline_oid`).
- Sensors fallback, CI, rebase, merge, auto-merge. Sandbox. Daemon/launchd/systemd.
- Types or modules in `crates/yokai` or `crates/tori`. Do not copy yokai
  `product_tree_fingerprint`, deliverable views, or `tokio::process::Command`.
- Rewriting yokai ADR-0005 / ADR-0039; site MDX; README "What ships".
- Using yokai/junji **phase**, **gate**, **contract**, or **Build** in komori crate docs or
  type names (this junji plan file may use them about *this* slice).

## Port from / change

- [getkoi/koi#51](https://github.com/getkoi/koi/issues/51) — **Host contract** (six
  steps in order); **Locked** Push / Who talks to GitHub / Auto-resolve; loop diagram
  HOST VERIFY → REPLY / PARK; Halted vs Parked; "Touches the thread path" is **not**
  the gate. Open question #4 is already locked in PLAN: turn drafts, host posts — this
  slice takes the body as an argument. Do not take the issue sentence "remote OID is an
  ancestor-or-self of what we pushed" literally; CONTEXT says the remote OID
  **contains** our commit (`produced` ancestor-or-self of remote).
- `.koi/run/CONTEXT.md` L36–49 (Host / Publish / Replied), L56 (Halted: dirty / PR
  head moved), L71–73 (Check: red parks), L97–98 (Reply / Push).
- `.koi/run/PLAN.md` L24, L55–58, L67 — host posts; push+reply are one publish unit;
  never auto-resolve; ff-push + remote OID before reply.
- `crates/komori/src/checkout.rs` — `dirty_paths`, `current_branch`, `Halted`,
  `git_output`/`Command` shape, temp-repo fixture style (`git init`, ident, local
  origin URL). Add a **bare** clone/remote for push tests; P2's origin is a dummy URL
  and cannot receive a push.
- `crates/komori/src/persist.rs` — `ThreadRecord` fields `baseline_oid` /
  `produced_commit` / `reply_id` (today null until this slice).
- `crates/komori/src/inbox.rs` — `ThreadState::{Replied, Parked, Halted}`.
- `crates/yokai/src/vcs.rs` L37–70 (`head` / inside-work-tree), L72–95 (`dirty_paths`
  porcelain — already in checkout; do not duplicate). Use `std::process::Command`,
  not `tokio::process::Command`. Do not port fingerprint / deliverable helpers.
- GraphQL: `headRefOid` on `pullRequest`; mutation `addPullRequestReviewThreadReply`
  (`pullRequestReviewThreadId`, `body` → `comment.id`).
- Exemplar ADR outline: `crates/komori/docs/adr/0003-checkout-worktree-and-preflight.md`.
  Next file is `0004-`.

Do not open `crates/yokai/src/tui.rs`, `supervisor.rs`, or `crates/tori/src/` for this slice.

## Approach

1. Read the Port-from files. Confirm: no `--force`; reply only after remote OID
   contains `produced_commit`; no `resolveReviewThread`; check-red is Park not Halt.
2. Add module `host` (verify, publish, compose, `Gh` program injection). Re-export
   from `lib.rs`. Leave `main.rs` unchanged. No new Cargo deps. No tokio.
3. `head(work) -> Result<String>` via `git rev-parse HEAD`. `is_ancestor(work, maybe_ancestor, oid)`
   via `git merge-base --is-ancestor`. Reuse `checkout::dirty_paths` / `current_branch`.
4. `verify(work, baseline_oid, check: Option<&[String]>) -> Result<Verify::{Ready { produced_commit }, Park { reason }}>`
   with Halted as `checkout::Halted` through anyhow. Order: dirty → detached → HEAD vs
   baseline / ancestor → check argv.
5. `publish(work, branch, produced_commit, remote, pr, thread_id, body, gh) -> Result<Published { reply_id, remote_oid }>`:
   ff-push; GraphQL `headRefOid`; ancestor check; `addPullRequestReviewThreadReply`.
   Halt and return before reply when push or OID fails.
6. Compose `verify_then_publish` that applies Replied / Parked / Halted onto
   `&mut ThreadRecord`. Do not increment `attempt`.
7. Write ADR-0004 with the six sections. Do not dump the decision into the glossary.
8. Tests (must-now): temp repo + local bare `origin` + mock `gh` script that logs argv
   and prints fixtures — happy path: commit past baseline, check `true`, push, mock
   `headRefOid` = produced, mock reply id, record is `replied` with both fields set,
   log has `addPullRequestReviewThreadReply` and **no** `resolve`; dirty Halted (no
   push, no reply); HEAD==baseline Parked (no push); red check (`false`) Parked (no
   push); diverged remote (non-ff) Halted and reply not invoked; mock `headRefOid` not
   containing produced Halted and no reply mutation; argv never includes `--force` /
   `-f` / `--force-with-lease`; empty body Halted after a successful push+OID (or
   refuse before push — pick one and test it; prefer halt before push so we do not
   publish a silent ff with no reply). Then the full bar.

## Risks & mitigations

- **Live `gh` or GitHub network** → `Gh.program` is a required argument in tests; a
  shell script on disk; `cargo test -p komori` must pass with `gh` missing from PATH.
- **Force-push sneaks in to "fix" non-ff** → push argv is exactly
  `push origin HEAD:refs/heads/<branch>`; non-ff test expects Halted, not success.
- **Reply on local-only commit** → publish calls reply only after OID containment;
  tests assert the mock log has no reply mutation when push or OID fails.
- **Auto-resolve** → the only mutation string in src is
  `addPullRequestReviewThreadReply`; tests grep the mock log (and the module source)
  for `resolveReviewThread` / `resolve`.
- **Issue OID sentence vs CONTEXT** → containment is
  `merge-base --is-ancestor produced remote_oid`, not the reverse.
- **Sensors run in P3** → `verify` never lists `.koi/sensors/`; only the argv argument.
- **Tokio because yokai vcs is async** → copy git *argv* only; keep
  `std::process::Command`.
- **Dummy HTTPS origin from P2 fixtures used for push** → push tests add a bare repo
  as `origin` (file path); dummy `https://github.com/...` cannot receive a push.
- **Glossary leak** → grep new crate files for `phase` / `gate` / `contract` / `Build` /
  `babysit` / `done` as a state name before sealing.
- **TUI stream lines** → return data from `publish`; do not print `host  ff-push`.

## Tests & parity gate

Passing means the slice tests above are green **and**:

- `bash .koi/sensors/10-fmt.sh` — `cargo fmt --all -- --check`
- `bash .koi/sensors/20-clippy.sh` — `cargo clippy --all-targets -- -D warnings`
- `bash .koi/sensors/30-test.sh` — `cargo test` (workspace, including new komori tests)

No live GitHub. `cargo test -p komori` must not require `gh` or network. Push tests
require `git` (already assumed by P1/P2).

## Acceptance checklist

- [ ] Verify: clean + HEAD moved vs baseline + optional check argv; dirty Halted; no
      commit Parked; red check Parked; no `.koi/sensors/` scan.
- [ ] Publish: ff-push to local bare origin; no `--force` / `-f` / `--force-with-lease`;
      non-ff Halted.
- [ ] Remote OID: mock `headRefOid` contains `produced_commit` before reply; missing
      containment Halted and no reply.
- [ ] Host posts `addPullRequestReviewThreadReply` with the body argument; mock log
      has no `resolveReviewThread` / resolve mutation; `ThreadRecord` gets
      `replied` + `produced_commit` + `reply_id`.
- [ ] ADR-0004 uses the six-section outline. No live `gh`, no CLI flags, no TUI, no
      yokai/tori src edits, `tori` still unused.
- [ ] Full verification bar exits 0 (language gates + repo gates).
- [ ] Backlog compacted (this phase `[done]`; carry-forward updated); committed per standing overrides.
