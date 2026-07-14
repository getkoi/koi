# 0004 — Project home vs run working folder under `.mugen/`

Status: accepted

> Framework-level ADR. Revises the wipe semantics of [ADR-0002](0002-single-working-folder.md) and
> [ADR-0003](0003-working-folder-mugen.md). The single fixed `.mugen/` path at the repo root still
> holds; what changes is that `.mugen/` is no longer wholly disposable.

## Decision

**`.mugen/`** is the **project home**: durable repo infrastructure that survives `consolidate`.
**`.mugen/run/`** is the **working folder**: volatile junji/driver scaffolding for one effort;
`consolidate` removes only `run/` (`git rm -r .mugen/run/`), never the durable siblings.

Durable (project home root):

- `gate.sh` — verification bar in runnable form (source of truth)
- `sandbox.yml` — isolation declaration (when used)
- optional `sandbox-setup.sh`

Volatile (working folder `.mugen/run/`):

- skill markdown (`PLAN.md`, `CONTEXT.md`, `HOW-WE-WORK.md`, `WORKLOG.md`, `phases/`)
- driver run prefs (`config.yml`, optional `tengu.yml`)
- audit/recovery artifacts (`ledger.jsonl`, `sessions.jsonl`, `RECOVERY.md`, `FEEDBACK.md`)

One junji project per repo still holds. Escape hatch `--working-folder` still points at the
*volatile* working folder (default `.mugen/run`).

## Why

Gate scripts and sandbox/VM setup do not change from run to run; treating them as consolidate
fodder forced every new effort to re-invent the same verification and isolation. Splitting
durable infrastructure from run scaffolding keeps the method technology-agnostic while letting
the repository own how it verifies and isolates.

## Considered options

- **Sibling durable directory** (e.g. `.mugen-infra/`) — rejected: two top-level folders for one
  product contract; nested under `.mugen/` keeps one recognizable root.
- **Carve-out allowlist inside a flat `.mugen/`** — rejected: consolidate must know what to spare;
  nesting volatile under `run/` makes the wipe rule one path.

## Consequences

- Skill and driver paths for planning files move under `.mugen/run/`.
- `gate.sh` stays at `.mugen/gate.sh`; durable gate is source of truth for verification-bar prose
  in a new run's `CONTEXT.md`.
- Migration: move flat `.mugen/` skill/driver files into `.mugen/run/`; leave or split sandbox
  keys into `.mugen/sandbox.yml`.
