# Handoff — komori watch mapping (2026-09-02)

Status: **mapping only. Do not treat this as a build brief until the next session
decides cuts.** Evidence from live run on
[vtex/faststore-ai-native#757](https://github.com/vtex/faststore-ai-native/pull/757)
plus `crates/komori` as of `feat/komori`.

Next session: orchestrate fixes/improvements from this list. Read
[`CONTEXT.md`](../CONTEXT.md) and ADRs 0002–0008 before changing behavior.

---

## What komori is (one screen)

One PR, one watch loop. **Host** = the komori process (verify, ff-push, GraphQL
reply). **Agent** = one fresh ACP turn per thread (edit, commit, draft a fenced
`reply` block). Agent never `gh` / push / resolve.

```
HOST poll reviewThreads → pick unseen
HOST snapshot baseline HEAD, persist working, fresh ACP session
AGENT edit + commit + ```reply draft``` → EndTurn
HOST verify (dirty / no-commit / check) → ff-push → headRefOid contains commit
     → addPullRequestReviewThreadReply
HOST never resolveReviewThread
```

Work unit today: **one thread → one turn → one check → one push → one reply**.

States: `unseen` | `working` | `replied` | `parked` | `halted`. Quiet ≠ done.

---

## Where to look

| What | Path |
|---|---|
| Watch JSON (this PR) | `/Users/marcosoliveira/projects/vtex/faststore-ai-native/.git/komori/github.com/vtex/faststore-ai-native/757.json` |
| Checkout used | `/Users/marcosoliveira/.worktrees/faststore-ai-native-wt-docs-planning-vtex-studio-ui` |
| Branch | `feat/vtex-studio-m2-ui` |
| GitHub HEAD at map time | `19839bf` (`fix(studio): restore Icon type on checkout-v7 remove control`) |
| Local HEAD at map time | `c45b3ea` (**ahead 2**, unpushed) |
| Komori source | `crates/komori/` |

No `.lock` at map time (process not running). Park **reason is not in the JSON**.

All 12 Copilot threads are `__typename: Bot`, login
`copilot-pull-request-reviewer`. Dispatch requires exact `--allow-bot` that
login (or yaml). There is no `*`.

---

## Item map (PR #757)

Zero GitHub replies from komori. `produced_commit` / `reply_id` null on every
record.

| # | Path / ask | GitHub | Watch | Git | Call |
|---|---|---|---|---|---|
| 1 | `storefronts.ts` favicon `..` escape | open, no reply | **working**, attempt 1, baseline `61af48a` | **no change** | Abandoned first turn. Resume prefers other unseen → this rots. |
| 2 | checkout-v7 restore `Icon` | **resolved** (outdated) | **halted**, baseline `61af48a` | **`19839bf` on origin** — matches | Push landed, no reply. GitHub closed because the line went outdated, not because komori replied. Halted **does not wake**. |
| 3 | `.koi/sensors/50-e2e.sh` extra Vivara `pnpm test:e2e` | open, no reply | **parked**, baseline `19839bf` | **`ab33986` local only** — matches | Agent did the work. Host never published. |
| 4 | `sessions/gateway.ts` delete-live resets to workspace | open, no reply | **parked**, baseline `ab33986` | **`c45b3ea` local only** — matches | Screenshot: `EndTurn` + ` ```reply ` then freeze. Silent host after turn. |
| 5 | `markdown.tsx` links as `<span>` | open, no reply | **parked**, baseline `c45b3ea` (= HEAD) | **no change** | Turn ran, HEAD did not move → almost certainly `no commit`. |
| 6 | `switch-confirm-dialog.tsx` focus trap | open, no reply | **parked**, baseline `c45b3ea` | **no change** | Same as #5. |
| 7 | `use-chat-sessions.ts` `sessions.error` not rendered | open, no reply | **working**, baseline `c45b3ea` | **no change** | Leftover turn; same rot as #1 on restart. |
| 8 | `session-history.tsx` focus trap | open, no reply | **unseen**, attempt 0 | no change | Never dispatched (bot-park → `[r]` leftover). |
| 9 | `session-rename-dialog.tsx` tab trap | open, no reply | **unseen**, attempt 0 | no change | Never dispatched. |
| 10 | `protocol.ts` L14 clear-selection | open, no reply | **unseen**, attempt 0 | no change | Never dispatched. |
| 11 | `protocol.ts` L53 Escape/inspect off | open, no reply | **unseen**, attempt 0 | no change | Never dispatched. |
| 12 | `scripts/pre-push-e2e.sh` still `pnpm test:e2e` L79 | open, no reply | **unseen**, attempt 0 | **still wrong** | Never dispatched. #3 sensor fixed locally; this hook was not. |

Addressed in git: **3/12** (1 on GitHub, 2 only local). Replied: **0/12**.

Likely sequence: start #1 at `61af48a` → abandon `working` → #2 commit+push
`19839bf` → stale OID **halt** (watch dies) → restart with allow-bot → #3
commit `ab33986` park unpublished → #4 commit `c45b3ea` park unpublished
(silent check/push) → #5/#6 park `no commit` → #7 left `working`.

Restart `komori 757` now will **not** push `ab33986`/`c45b3ea` or reply on
those threads. New turns, new baseline at current HEAD.

---

## Mapped problems (product)

Numbered for the next session. Not priority-ranked.

### A. Host publish

1. **Stale GraphQL `headRefOid` after a successful ff-push** → halt
   `remote OID does not contain produced commit`, no reply, commit may already
   be on the PR. `is_ancestor(produced, stale_old_oid)` is false because
   produced is a descendant. Partial mitigation landed on `feat/komori`: poll
   `headRefOid` (~18s backoff) in `host.rs`. **Still unproven on this PR.**
   Halted threads still never wake; this PR’s #2 stays halted.

2. **Host steps are silent.** After `EndTurn` / `adapter session closed`,
   verify → sensors/check → `git push` (pre-push hooks) → OID wait → reply
   emit nothing until success. `host  ff-push` / `host  reply` paint **after**
   the fact. `[x]` is unarmed (`TurnLive` is false). Looks frozen.
   This repo’s check is `.koi/sensors/*.sh` including Playwright e2e.

3. **One thread = one check + one push.** Ten Copilot nits = ten e2e/pre-push
   runs. Want: work a **group** of inbox items, **one** host push, then reply
   on the threads that landed in that commit.

4. **Publish is not a resumable step.** Stop between `EndTurn` and “reply
   posted” and the ` ```reply ` draft is gone (memory only). Watch stays
   `working` or becomes `parked`/`halted`. Restart = new ACP turn, new
   `baseline_oid` at current HEAD. Host will not “just push + reply.”

5. **Park reason is not persisted.** JSON has `state` only. Cannot tell
   `no commit` vs `red check` vs `empty reply` from disk. #3/#4 park cause is
   **inferred** (red check fits #4 better than push-fail, which is halt).

### B. Resume / restart

What **does** resume: watch JSON. Replied skipped; unseen / new comment
version → new turn; parked stay parked until `[r]`.

| After | Next launch |
|---|---|
| Clean quiet | Works |
| `[q]` mid-turn (`working`) | New ACP turn, not continue. Draft gone. |
| Killed during check/push | Same. Local commit may sit unpushed. |
| Push landed, reply/OID halt | **Halted never wakes**, even on a new comment (`classify` short-circuits). |
| Committed, no ` ```reply ` | `parked`; no auto-publish |
| Drafted reply, no commit | `parked` (`no commit`); host will not commit |
| `[x]` / 30m turn timeout | `parked`; no finish-the-host-side |
| Dirty / detached / non-ff / lock | `halted`; leftover `.lock` from `kill` is Halted until deleted |
| PR head moved | Halt; no rebase (v1 non-goal) |
| Cost ceiling | `$` is in-memory, **resets**; `attempt` persists |
| Other clone | Watch file is this git-common-dir only |
| ACP `session_id` | Never stored. ADR-0005 rejected resume. |
| Worktree behind origin | Reused as-is; no fetch/ff on start |
| Several threads, one commit | Reply only on the live thread |

Host will not commit/amend/rebase for the agent. Will not resolve GitHub
threads. Conversation-tab issue comments are out of v1. Sequential only.

### C. Bots — `--allow-bot '*'`

Today (`dispatch.rs` `eligible_for_dispatch`, ADR-0005): humans go; bots go
only when `--allow-bot <login>` **exact-match**es `author.login`. Repeatable.
Yaml `allow_bot:` same. `__typename == Bot` counts even without a `[bot]`
suffix (`copilot-pull-request-reviewer`). Dependabot / Renovate out by
default. Allowlisted text is still untrusted data.

**Wanted:** `--allow-bot '*'` and yaml `allow_bot: ['*']` = any bot.
No glob besides `*`. Decide in the fix session whether `*` also admits
Dependabot/Renovate (today there is no deny list).

### D. Parked (complete list)

Parked = still unresolved, watch continues, **no GitHub reply**. `[r]` or a
new comment version can wake it (not halted).

| reason | when |
|---|---|
| `bot` | bot author, login not allowlisted — no turn |
| `attempt cap` | `--max-attempts` |
| `denied dispatch` | `--guarded` n before turn |
| `aborted` | `[x]` during `run_turn` |
| `turn error` | connector fail / `is_error` / 30m timeout |
| `empty reply` | no ` ```reply ` fence (even if committed) |
| `no commit` | HEAD == baseline (even if drafted a reply) |
| `red check` | `--check` / `.koi/sensors/*.sh` non-zero |
| `denied publish` | `--guarded` n after verify, before push |

Else (dirty, non-ff, OID, lock, auth, detached, empty body once publish
started) = **halted**.

### E. Footer keys (small, already shipped on `feat/komori`)

`[q]` quit · `[x]` abort in-flight turn only · `[r]` retry parked · `[p]` poll
now · `[t]` theme. Cheat sheet on the right:
`q quit  x abort  r retry  p poll  t theme`.

---

## Confidence

| Claim | Confidence |
|---|---|
| #2 = stale OID halt after landed push, no reply | **high** — origin SHA, watch `halted`, null reply_id, GraphQL no replies |
| #3/#4 commits local only, never published | **high** — `ahead 2`, GitHub still `19839bf` |
| Silent host after `EndTurn` | **high** — code |
| One thread = one push | **high** — design |
| Leftover `working` is not resume | **high** |
| Park reason not on disk | **high** |
| `--allow-bot` exact match, no `*` | **high** |
| #4 freeze = **red check** (e2e) not failed push | **medium** — push fail is halt; parked + local commit + freeze after a reply fence fits check. Could still be `extract_reply` miss |
| #3 parked for the same reason | **medium** |
| Order: abandon #1, then #2 halt | **medium-high** — shared baseline `61af48a` |

Symptoms (git vs GitHub vs watch file): sure. Exact park reason for #3/#4:
do not write a postmortem as fact until reason is persisted or seen in the
stream.

---

## Code anchors

- Host verify/publish: `crates/komori/src/host.rs` (OID poll, `ff_push` via
  `Command::output`, no live logs)
- Watch: `crates/komori/src/watch.rs` (`verify_then_maybe_publish` emits
  `HostFfPush`/`HostReply` **after** success; check from `resolve_check`)
- Classify / halt never wakes: `crates/komori/src/inbox.rs` `classify`
- Bot exact match: `crates/komori/src/dispatch.rs` `eligible_for_dispatch`
- Persist shape: `crates/komori/src/persist.rs` `ThreadRecord` (no park reason)
- ADRs: 0002 inbox/watch, 0004 verify/publish, 0005 dispatch/bots, 0006
  watch/config, 0007 guarded, 0008 TUI

---

## Suggested cuts for the next session (not decided)

Order is a suggestion so work does not tangle. Re-grill before locking.

1. **Visibility** — emit host steps (verify / check / ff-push / OID / reply)
   and stream check + `git push` stderr before they finish. Arm abort or say
   plainly that publish is uncancellable.
2. **`--allow-bot '*'`** — small, unblocks Copilot PRs without memorizing
   logins. ADR-0005 amendment.
3. **Persist park/halt reason** on the record (and maybe last host step).
4. **OID lag** — confirm the poll; consider `git ls-remote` vs GraphQL; do
   not halt-forever a thread whose commit is already on the PR.
5. **Resume publish** — if `HEAD` moved vs baseline and a draft (or a
   persisted draft) exists, finish push+reply instead of a new turn. Harder;
   needs a stored draft and a clear rule vs leftover `working`.
6. **Batch then one push** — changes the work unit (ADR-0004 / CONTEXT).
   Biggest product cut; do not sneak it into (1).

Do not auto-resolve GitHub threads. Do not force-push. Do not make the agent
talk to GitHub.
