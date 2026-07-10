# Shinju

A supporting utility that creates a fresh git worktree from `main` and hands back
its path so a shell wrapper can move you there. Not part of the driver or method.

## Language

**Shinju**:
The worktree CLI (`shinju` / `sj`): fetch `main`, create a new branch worktree, print
the absolute path.
_Avoid_: driver, harness, checkout helper.

**Worktree**:
A linked working directory for one branch, sharing the repository's object store.
_Avoid_: clone, checkout, folder.

**Bare store**:
The object-only git directory (`.bare`) that owns worktrees in clone mode.
_Avoid_: bare clone (as the thing you work in), mirror.

**Branch name**:
The new local branch created from `origin/main` for the worktree.
_Avoid_: ref, tip, feature.

**In-repo mode**:
One argument: create a worktree for an existing local repository.
_Avoid_: local mode, inside mode.

**Clone mode**:
Two arguments: ensure a bare store via `gh`, then create a worktree under it.
_Avoid_: remote mode, bootstrap mode.
