# komori — context

Domain glossary for **komori** (子守) — the local supervisor that watches unresolved GitHub review
threads on one PR and drives one fresh **tori** turn per unseen thread. Source:
[getkoi/koi#51](https://github.com/getkoi/koi/issues/51).

> **Multi-context repo.** [`CONTEXT-MAP.md`](../../CONTEXT-MAP.md) is the entry point. This file is the
> **komori** context. It is not the driver and not a method. Binding decisions live in
> [`docs/adr/`](./docs/adr/) (0001–0008).

## Locked decisions

- **Crate:** Workspace member `crates/komori` (bin + lib). Depends on `tori` only. Not `yokai komori`.
  Not a junji verb. `--inherit-koi` copies `agent` / `model` / `effort` from `.koi/run/config.yml` and
  nothing else.
- **Checkout:** If the invoking checkout already has the PR branch, work there. Otherwise create
  `~/.koi/komori/worktrees/<repo-name>-komori-worktree…` and run there. If the branch is checked out in
  a different worktree, preflight fails and prints that path. Do not switch or fast-forward the invoking
  checkout.
- **Modes:** Bare `komori` is autonomous. `--guarded` requires approval before dispatch and before publish
  (push + reply together). `--permission` is the agent tool axis only.
- **Inbox:** GraphQL `reviewThreads` where `isResolved == false` and the latest comment version is unseen.
  Conversation-tab issue comments are out of v1. `isResolved == true` drops the thread; komori never sets
  that bit.
- **Work unit:** Sequential turns over unresolved threads. One host check and one ff-push for
  the group; reply on each thread that landed in that commit. Still one repo, one PR, one
  worktree (or the invoking checkout when it already holds the branch). Not parallel turns.
- **Done:** There is no internal done. A thread is `replied`, `parked`, or `halted`. Reviewer resolve is
  external. Never auto-resolve.
- **Reply:** The turn drafts the text. The host posts it after verify (and after publish approval when
  `--guarded`). Prompt forbids `gh` / resolve / review mutations. Comment body is fenced data.
- **Push:** Fast-forward only. Verify the remote PR head OID contains our commit before replying. No
  force-push. No reply on a local-only commit. Containment still precedes every reply.
- **Bots:** Humans plus `--allow-bot`. Exact login by default (Dependabot / Renovate stay out).
  `--allow-bot '*'` (yaml `allow_bot: ['*']`) admits any bot, including Dependabot / Renovate.
  Allowlisted bot text is still untrusted data.
- **Persist:** `$(git rev-parse --git-common-dir)/komori/<host>/<owner>/<repo>/<pr>.json` plus a lock.
  Not committed. Watch records may hold `reply_draft`, `reason`, and `last_host_step` so the host
  can finish publish after a restart.
- **Config:** Flags first. Optional repo-root `komori.yml` (poll, check, allowlist, caps). `.koi` only via
  `--inherit-koi`.
- **Cost:** `--max-cost`, `--max-attempts` per thread; cooldown after park.
- **Check:** `--check` names host command(s). If omitted, run `.koi/sensors/*.sh` when present; else
  nothing. Red check parks. Not the quiet condition.
- **TUI:** Yokai cousin. `terminal` default, `[t]` hours, no kitsune / phase rail / backlog. Header · gauge
  · inbox · stream · footer. `--headless` is the same supervisor.
- **Draft PRs:** Watch them. No `gh pr ready` requirement.
- **Sandbox:** Out of v1.
- **v1 non-goals:** CI babysitting, rebase, merge, auto-merge, auto-resolve, conversation-tab comments,
  parallel turns / extra worktrees, cloud VM, junji verb, yokai subcommand, implicit `.koi` config,
  configurable prompt templates, daemon/launchd/systemd, claiming a thread was "fixed."

## Language

**komori**:
The tool — crate, binary, and supervisor. Child-minding for review threads.
_Avoid_: yokai subcommand, `/junji babysit`, babysitter (Cursor product)

**Watch**:
The poll loop over review threads. Never exits because the inbox is empty.
_Avoid_: done, complete

**Inbox**:
Unresolved GitHub `reviewThreads` whose latest comment version is unseen. A host-posted reply matching `reply_id` is not a reviewer version.
_Avoid_: conversation-tab issue comments, all PR comments

**Thread**:
One GitHub `PullRequestReviewThread`. The work item.
_Avoid_: phase, comment (the body inside a thread)

**Turn**:
One prompt→stop via tori (`TurnRequest` → `TurnSummary`). Fresh ACP session per thread.
_Avoid_: phase, request, run

**Host**:
The komori process on this machine. It verifies, pushes, and posts the reply. The agent never talks to GitHub.
_Avoid_: GitHub, runner, driver (yokai)

**Dispatch**:
Start one turn on one thread. Autonomous: automatic. Guarded: needs approval.
_Avoid_: plan (junji file), phase

**Publish**:
Host `git push` plus host thread reply. Guarded: one approval covers both.
_Avoid_: resolve, merge, done

**Replied**:
Host posted a reply after a verified remote commit. Not "fixed."
_Avoid_: done, accepted, resolved (reviewer-owned), handled

**Parked**:
Attempts or check exhausted. Still unresolved. Visible.
_Avoid_: failed, skipped, done

**Quiet**:
No unseen comments. Parked may be > 0. Fetching continues.
_Avoid_: done, complete, merge-ready

**Halted**:
Preflight or mid-run stop we cannot recover: auth, dirty tree we did not make, PR head moved, lock held.
_Avoid_: parked, stopped (yokai TUI chrome)

**Autonomous**:
Default launch. Dispatch → verify → publish with no approval. Same word yokai prints in the footer.
_Avoid_: unattended (docs adjective), auto, babysit

**Guarded**:
`komori --guarded`. Approvals before dispatch and before publish. Not yokai's "halt at `[gated]` phases."
_Avoid_: attended, step, gate (yokai/junji)

**Check**:
Host command(s) after the turn, before publish. `--check` names them. If omitted, run `.koi/sensors/*.sh` when present; else nothing. Red check parks.
_Avoid_: gate, verification bar (this junji run)

**Worktree** (komori):
Dedicated git worktree under `~/.koi/komori/worktrees/`, prefix `<repo-name>-komori-worktree`. Used when the PR branch is not already on the invoking checkout.
_Avoid_: sandbox, project home `.koi/`, yokai swarm scratch

**Invoking checkout**:
The work tree where the user ran `komori`. `HEAD` there stays put unless it already *is* the PR branch (then we work in place).
_Avoid_: worktree (the komori-owned tree)

**tori** / **Connector**:
Shared ACP port. Only crate komori shares with yokai.
_Avoid_: backend, plugin, adapter (yokai glossary)

Do not use yokai/junji **phase**, **gate**, **contract**, or **Build** in the komori glossary.
