# 0003 — Rename the working folder to `.mugen/` (supersedes 0002's path name)

Status: accepted

> Framework-level ADR. Supersedes the **path name** in
> [ADR-0002](0002-single-working-folder.md). The single-fixed-folder-at-repo-root
> decision stands; only the directory name changes.

## Decision

A repository hosts **one** junji project at a time, and its working folder is the fixed path
**`.mugen/`** at the repo root. The setup CLI (`mugen`) and the runner (`yokai`) default
`--working-folder` to `.mugen`. The method skill remains **junji**; the on-disk folder aligns
with the product brand **mugen**.

`consolidate` still writes the deliverable to the repo's native spec home and
`git rm -r`s `.mugen/`. Escape hatch: `--working-folder .mugen-2` (or any path).

## Context

ADR-0002 fixed the layout at `.junji/` while the product brand became **mugen** (driver
ADR-0013). That left a split: marketing and GitHub say mugen; the durable memory folder
said junji. Renaming the folder to `.mugen/` closes the split without renaming the method
skill or its verbs.

## Why

- **Product alignment.** The committed durable memory folder matches the product name users
  install (`mugen init`).
- **Method stays junji.** `/junji begin` and the skill path are unchanged; only the folder
  contract moves.
- **Same layout.** One fixed folder, no project subfolder — ADR-0002's structure is intact.

## Migration

Existing projects: `git mv .junji .mugen` (or pass `--working-folder .junji` until migrated).
Historical ADRs that mention `.junji/` remain archaeology.

## Consequences

- Skill text, driver defaults, prompts, and live docs say `.mugen/`.
- `DEFAULT_WORKING_FOLDER` in the yokai library is the single source of truth for CLI defaults.
