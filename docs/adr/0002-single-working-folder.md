# 0002 — Collapse the working folder to a single fixed `.junji/` per repo (supersedes 0001)

Status: accepted

> Framework-level ADR. Supersedes [ADR-0001](0001-working-folder-location.md), which placed the working
> folder at `.junji/<project>/` to allow several concurrent projects per repo.
>
> **Path name update:** [ADR-0003](0003-working-folder-mugen.md) renames the fixed folder from
> `.junji/` to `.mugen/`. The single-folder-at-repo-root decision here still holds.

## Decision

A repository hosts **one** junji project at a time, and its working folder is the fixed path **`.junji/`**
at the repo root — no `<project>` subfolder. The driver defaults `--working-folder` to `.junji` and assumes
the current repo (`--repo` already defaults to `.`), so `junji run` and `junji doctor` need **no path
arguments**. The folder still holds the skill-managed planning files (`CONTEXT.md`, `HOW-WE-WORK.md`,
`WORKLOG.md`, `phases/`) and the driver's machine artifacts (`gate.sh`, `ledger.jsonl`) flat at its top
level; `consolidate` still writes the deliverable to the repo's native spec home and `git rm -r`s `.junji/`.

## Context

ADR-0001 introduced the `<project>` subfolder specifically to run several junji efforts side by side in one
checkout. In practice a repo drives one effort at a time. That unused capability cost us a **required
`--working-folder` flag on every driver invocation** and **skill logic that infers "which project"** — it
scans `.junji/*/` for a `HOW-WE-WORK.md` and asks the human to disambiguate when more than one exists. The
simpler model — one repo, one `.junji/` — removes both, and makes the common invocation the
no-argument one.

## Why

- **Zero-config invocation.** `junji run` / `junji doctor` operate on `./.junji/` in the current repo with
  no flags. The common path is the no-argument path.
- **No "which project?" inference.** Exactly one fixed folder ⇒ the skill never scans `.junji/*/` and never
  asks the human to choose.
- **The dropped capability was unused.** Concurrent projects in a single checkout is rare; when genuinely
  needed, a separate checkout or git worktree gives each its own `.junji/` for free.

## Considered options

- **Keep `.junji/<project>/` (ADR-0001)** — rejected: the multi-project capability isn't used, and it forces
  a required path argument plus project inference on every run.
- **Single fixed `.junji/` (chosen)** — the option ADR-0001 explicitly rejected ("cannot hold more than one
  live project, which we require"). That requirement no longer holds, so the rejection is reversed here.

## Consequences

- **Lose concurrent projects in one checkout.** To run a second effort: `consolidate` the first, or use a
  separate checkout / git worktree (each gets its own `.junji/`). The `--working-folder` flag survives as an
  escape hatch (e.g. `--working-folder .junji-2`) for the rare case.
- **`.junji/` stays committed, NOT git-ignored** (carried over from 0001) — it *is* the durable, versioned
  memory the framework rests on. No `.gitignore` entry is added.
- **Gate + ledger stay flat** at `.junji/{gate.sh,ledger.jsonl}` (unchanged from 0001).
- **`consolidate` now removes `.junji/`** (was `.junji/<project>/`); the deliverable still lands in the
  repo's native spec home, never inside `.junji/`.
- **Migration for an existing `.junji/<project>/`:** `git mv .junji/<project>/* .junji/` (then drop the empty
  subdir), or keep passing `--working-folder .junji/<project>` — the defaulted flag means old layouts still
  run.
- **Driver change is one line** (`--working-folder` gains `default_value = ".junji"`); `--repo` already
  defaulted to `.`. The rest is a convention + docs change across the skill and the driver docs.
