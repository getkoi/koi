# 0001 — The working folder lives at `.junji/<project>/`, git-committed; consolidate materializes the deliverable into the repo's native spec home

Status: superseded by [ADR-0002](0002-single-working-folder.md)

> Framework-level ADR. The driver has its own context-scoped ADRs under
> [`crates/junji/docs/adr/`](../../crates/junji/docs/adr); this one governs the on-disk convention both the
> skill and the driver share.

## Decision

A junji project's **working folder** lives at **`.junji/<project>/`** — one subfolder per concurrent
project, **committed to git**. It holds the skill-managed planning files (`CONTEXT.md`, `HOW-WE-WORK.md`,
`WORKLOG.md`, `phases/`) and the driver's machine artifacts (`gate.sh`, `ledger.jsonl`) **flat at its top
level**. At the end, `consolidate` writes the single deliverable into the repo's **native** spec home
(`specs/`, `docs/adr/`, `rfcs/`, …, detected at bootstrap) and `git rm -r`s the project's `.junji/` folder.

## Context

The working folder is the framework's whole premise — *the filesystem is durable memory; the context window
is a disposable cache.* It used to live at `specs/<project>/`. That conflated two roles under one roof:

- **ephemeral build-log scaffolding** (worklog, phase plans, gate, ledger) — read+rewritten every phase,
  meant to be thrown away once the work lands; and
- **the permanent deliverable** — the spec a future reader actually wants.

Putting both under `specs/` meant a transient `specs/myproject/` folder polluted the same `specs/` that
holds shipped docs, and the driver/skill had to *infer* which `specs/*/` was the active project.

## Why

- **Scaffolding hidden, product visible.** `.junji/` is build machinery (like `.github/`); the deliverable
  lands in the repo's real spec home. The two no longer share a namespace.
- **One fixed, well-known path.** No more inferring which `specs/*/` is live — tools look under `.junji/`.
- **`<project>` subdir → multiple concurrent projects.** A single top-level `.junji/` would force
  one-at-a-time; `.junji/<project>/` lets several run side by side, each its own durable-memory subtree.

## Considered options

- **`specs/<project>/` (the original)** — rejected: mixes scaffolding with shipped specs; requires inferring
  the active project; the working folder squats in the deliverable's neighborhood for the whole run.
- **Single top-level `.junji/` (no project level)** — rejected: clean for one project, but cannot hold more
  than one live project, which we require.
- **`.junji/<project>/` (chosen).**

## Consequences

- **`.junji/` is committed, NOT git-ignored.** This is unusual for a dotfolder (most signal "disposable /
  ignored") and must be stated loudly: it *is* the durable, versioned memory the framework rests on. No
  `.gitignore` entry is added for it.
- **Gate + ledger flatten.** They move from a nested `<wf>/.junji/{gate.sh,ledger.jsonl}` to the top of the
  working folder (`<wf>/gate.sh`, `<wf>/ledger.jsonl`); the driver's `config.rs` drops the extra
  `.join(".junji")`. No nested `.junji/.junji/`.
- **`consolidate` is unchanged in spirit** — it already wrote the deliverable to the repo's native home; it
  now removes `.junji/<project>/` instead of `specs/<project>/`. The deliverable still goes to `specs/`,
  `docs/adr/`, etc. — never inside `.junji/`.
- **The ledger is removed at consolidate** (it lives in the working folder). Copy `.junji/<project>/ledger.jsonl`
  out first if the audit trail must outlive git history.
- **The driver points `--working-folder` at `.junji/<project>`** (e.g. `--working-folder ../.junji/myproject
  --repo ..`). The driver hardcodes no `specs/` or `.junji/` prefix — the path is always supplied — so this
  is a convention + docs change, plus the flattened gate/ledger sub-paths.
