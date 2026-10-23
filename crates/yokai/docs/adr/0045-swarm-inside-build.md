# 0045 — Swarm: optional partition-and-merge fan-out inside one Build act

Status: superseded by [0062](0062-remove-swarms.md). Previously accepted — amends [0009](0009-per-session-records-and-the-sessions-view.md),
[0022](0022-repair-clean-tree-and-gate-dirty-attribution.md),
[0037](0037-phase-rail.md), and [0041](0041-tui-resume-after-abort.md).
Amended by [0047](0047-per-phase-build-strategy.md) and
[0048](0048-swarm-every-iteration.md).
Glossary: **Swarm**, **split turn**, **work item**, **worker turn**, **merge turn**.

Optional `config.yml` `swarm:` (off when omitted). Amended by
[0047](0047-per-phase-build-strategy.md): `enabled` is the run kill-switch;
fan-out also requires the live phase to be tagged `[swarm]`. When both hold, the supervisor stays the waiter:
a **split turn** (plan role) writes a machine-readable work-item list; yokai fans out concurrent
**worker turns** (each on its own ACP connector, live-session file under that scratch); a **merge
turn** is the only product-tree writer (implement) or the only JudgeReport writer (judge). BACKLOG
stays one in-flight phase. `/junji next` does not swarm. One work item skips the fan-out and uses
today's coder or judge path. Cap `max_workers` (default 8) is item count and concurrency; over-cap,
unreadable JSON, empty list, or any worker error is a **Build miss** (no partial merge, no
per-worker retry, abort cancels siblings). Recovery may Diagnose. Workers write under
`.koi/run/swarm/` which is excluded from dirty-tree. Yokai wipes that kind's tree when starting a
**new** split. A valid in-flight `items.json` is **pickup** only at loop-entry resume (not a later
in-process iteration): skip workers that already have a successful session record, re-run the rest,
then merge. Abort cancels the JoinSet; the next continue is pickup.
Successful merge or one-item skip still deletes the kind dir (a miss keeps it). Nested swarm is
forbidden.

Work-item file `{ "items": [ { "id": "<slug>", "title": "..." } ] }` at
`swarm/implement/items.json` or `swarm/judge/items.json`. `id` is the scratch directory name:
non-empty, no `/` or `..`, `[A-Za-z0-9._-]+`.

Each Build iteration fans out implement; judge swarm (same flag, same heading tag) runs after
authoritative sensors are green on that iteration. Amended by [0046](0046-swarm-cockpit-roster.md):
the Cockpit morphs a swarm roster plus focused stream during worker turns.
