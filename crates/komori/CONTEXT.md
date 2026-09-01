# komori — context

Domain glossary for **komori** — the local supervisor that watches unresolved GitHub review
threads on one PR and drives one fresh **tori** turn per unseen thread.

> **Multi-context repo.** [`CONTEXT-MAP.md`](../../CONTEXT-MAP.md) is the entry point. This file is the
> **komori** context. It is not the driver and not a method.

## Language

**komori**:
The tool — crate, binary, and supervisor. Child-minding for review threads.
_Avoid_: yokai subcommand, `/junji babysit`, babysitter (Cursor product)

**Watch**:
The poll loop over review threads. Never exits because the inbox is empty.
_Avoid_: done, complete

**Inbox**:
Unresolved GitHub `reviewThreads` whose latest comment version is unseen.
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
