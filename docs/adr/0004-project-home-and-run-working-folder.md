# 0004 — Project home vs run working folder under `.koi/`

Status: accepted; configuration ownership amended by [ADR-0007](0007-independent-junji-and-yokai-setup.md)

> Framework-level ADR. The single fixed `.koi/` path at the repo root holds; `.koi/` is not wholly disposable.

## Decision

**`.koi/`** is the **project home**: durable repo infrastructure that survives `consolidate`.
**`.koi/run/`** is the **working folder**: volatile junji/driver scaffolding for one effort;
`consolidate` removes only `run/` (`git rm -r .koi/run/`), never the durable siblings.

Durable (project home root):

- `sensors/` — verification bar as atomic `*.sh` scripts (source of truth; ADR-0005)
- `sandbox.yml` — isolation declaration (when used)
- optional `sandbox-setup.sh`

Volatile (working folder `.koi/run/`):

- skill markdown (`PLAN.md`, `CONTEXT.md`, `METHOD.md`, `BACKLOG.md`, `phases/`)
- optional design artifacts (`DESIGN.md`, `designs/`) — binding visual/experiential contract for a run
  (method ADR-0003); created on first `design` use
- optional research notes (`researches/`) — created on first `research` use
- driver run prefs (`config.yml`, optional `tengu.yml`)
- audit/recovery artifacts (`ledger.jsonl`, `sessions.jsonl`, `RECOVERY.md`, `saves/`, `FEEDBACK.md`)

One junji project per repo still holds. Escape hatch `--working-folder` still points at the
*volatile* working folder (default `.koi/run`).

## Why

Sensor scripts and sandbox/VM setup do not change from run to run; treating them as consolidate
fodder forces every new effort to re-invent the same verification and isolation. Splitting
durable infrastructure from run scaffolding keeps the method technology-agnostic while letting
the repository own how it verifies and isolates.

## Considered options

- **Sibling durable directory** (e.g. `.koi-infra/`) — rejected: two top-level folders for one
  product contract; nested under `.koi/` keeps one recognizable root.
- **Carve-out allowlist inside a flat `.koi/`** — rejected: consolidate must know what to spare;
  nesting volatile under `run/` makes the wipe rule one path.

## Consequences

- Skill and driver paths for planning files live under `.koi/run/`.
- `sensors/` stays at `.koi/sensors/`; durable sensors are source of truth for verification-bar
  prose in a new run's `CONTEXT.md` (ADR-0005).
