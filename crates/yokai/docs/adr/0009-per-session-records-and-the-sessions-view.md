# 0009 — Per-session run records; the sessions view shows every turn

Amended by [0050](0050-token-savings.md): opt-in token savings reuses completed
conversations within each phase; records remain per turn and counts use distinct sessions.

Status: accepted — builds on [0008](0008-attributed-tui-stream-and-effects.md) (the `[w]` sessions view) and
[0004](0004-autonomous-by-default.md) (the read-only cockpit); adds the glossary term **Session** to
[`CONTEXT.md`](../../CONTEXT.md). Amended by [0041](0041-tui-resume-after-abort.md): never resume
**completed** turns; an interrupted mid-turn may reattach via `session/resume` / `session/load`.
Amended by [0045](0045-swarm-inside-build.md): each swarm worker turn is an extra `SessionRecord`
under the phase (`role` split / worker / merge / judge-split / judge-worker / judge-merge).
Amended by [0046](0046-swarm-cockpit-roster.md): worker records persist `work_item` / `work_title`;
the live Sessions view shows one in-flight row per work item during fan-out.

## Decision

Each **completed** agent turn is **its own ACP session** — the connector calls `session/new` for a
finished conversation and does not resume it — so a phase fans out into many sessions: Plan + every
Build iteration (a **coder** turn *and* an advisory **judge** turn) + Seal, i.e. up to
`2·max_iters + 2` sessions. An **interrupted** turn may reattach the in-flight session
([0041](0041-tui-resume-after-abort.md)); that is not a resume of a completed record.

The run ledger rolls a whole phase into **one** `RunRecord` (keeping only Seal's `session_id`, the rest
summed). The `[w]` sessions view draws **one row per phase** unless enriched — which hides the per-turn
shape a watcher reasons about.

**Every turn is recorded as a `SessionRecord`**, appended to `.koi/run/sessions.jsonl` the moment it
completes — the per-turn counterpart to the per-phase ledger, which is **unchanged** (the "one line per
phase" contract holds; the session log is additive). The path to it: tengu surfaces each Build turn via a
`LoopEvent::TurnCompleted { iter, role, summary }` (role = coder | judge); the flow records Plan and Seal
directly and maps each Build turn in its forwarder; the supervisor persists each as
`SupervisorEvent::SessionRecorded(record)` — which both **persists** (already appended) and feeds the
**live** TUI. The sessions view **groups records under a phase header** (outcome · age · session count ·
rolled-up cost) with each turn nested beneath — Plan, every Build coder/judge iteration, Seal — carrying its
own model and a **coherent** context bar (a fresh session is a fresh window, so `used`/`size` pair
honestly). The running phase's rows fill in live as each turn completes, capped by a `● … (running)`
in-flight row. **Judge turns get their own rows** — a real spawned session, often on `judge_model`. The
cockpit stays **read-only** (0004 upheld); this only enriches what the view records and shows.

## Why

- **A phase is many sessions; collapsing to one row hides them.** Under tengu the bulk of a run's turns (and
  cost) are Build iterations; rolling them into one phase line erases the per-turn shape a watcher reasons
  about — which iteration ran the window hot, what the judge spent on its own model. "Show every session
  spawned" is the whole point of the view.
- **Per-session bars are honest; the phase rollup's bar was not.** Each **completed** turn is a *fresh*
  ACP session, so its context window resets to zero and its `used`/`size` pair coherently. The old phase
  row paired *summed* tokens (across sessions) with *one* session's window — a meaningless ratio.
  Recording per session makes every bar a true occupancy. (An interrupted turn may reattach; that
  occupancy continues until the turn finishes — 0041.)
- **A separate log keeps the ledger contract intact, and per-turn append is durable.** The run ledger stays
  one line per phase (its audit role is unchanged, 0008); the session log is a new sibling, not a rewrite.
  Appending the moment a turn ends means a phase that aborts or crashes mid-run still leaves its completed
  sessions on disk, and the same `SessionRecord` shape feeds both the persisted history and the live view.
- **Surface per-turn via an event, persist in yokai.** Tengu is a standalone crate that runs on any repo, so
  it must not know about yokai's `sessions.jsonl`; it *emits* `TurnCompleted` and yokai writes the file.
  This mirrors the lifecycle/connector split 0008 already draws — the turn summary is connector-shaped data;
  recording it is the flow's job.
- **Live and history from one shape.** The TUI seeds its session list from `sessions.jsonl` at startup (prior
  runs) and appends each `SessionRecorded` during the run — no re-reads, no double-counting, one record type
  everywhere.

## Considered options

- **Nest the sessions inside each `RunRecord`** (one file, a `sessions[]` array) — rejected: a phase's record
  is written once, at phase end, so a phase that aborts or crashes mid-run would persist *none* of its
  sessions, and there'd be no per-turn durability. A separate append-per-turn log is crash-safe.
- **Replace the ledger with per-session rows** — rejected: it breaks the documented "one line per phase run"
  audit contract (0008, README, CONTEXT) and forces the recent-runs pane to re-aggregate phases from turns.
  Keeping two records — per-phase ledger, per-turn session log — preserves both boundaries.
- **Live-only synthesized rows** (build session rows for the running phase from `ActStarted`/`IterationStarted`,
  persist nothing) — rejected: no durable history, and the view would be inconsistent (the live phase shows
  many rows, past phases one each), with the detail vanishing on restart.
- **Hide judge turns / fold them into the iteration** — rejected: a judge turn is a real spawned ACP session
  that spends tokens, often on a different model; omitting it under-reports "every session" and hides the
  judge's cost. It gets its own row.
- **A per-turn *start* event for coder-vs-judge precision on the live row** — deferred, not rejected: without
  it the in-flight row reads at iteration granularity (`Build · iter 2 (running)`) until each turn completes
  and records, which is a momentary imprecision on a single row — not worth a new event. The completion
  records resolve coder vs judge a few seconds later.
