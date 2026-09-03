# shinju — context

Domain glossary for **shinju** — the CLI that owns a machine-wide **home** of Git
**caches** and linked **worktrees**. It inventories those trees, creates and
removes them, and can attach a per-worktree **koi run**. It is not a junji
method, not a yokai driver, and not a hive spanning many repositories.

> **Multi-context repo.** [`CONTEXT-MAP.md`](../../CONTEXT-MAP.md) is the entry
> point. This file is the **shinju** context. Junji's **project** (one `.koi/`
> per repo) is a different word; do not call a cache a project.

## Language

**Shinju**:
The crate and CLI (`shinju` / `sj`) that owns the home and inventories caches
and worktrees.
_Avoid_: hive, driver, method, project manager

**Home**:
The on-disk root shinju owns (`~/shinju` by default). It holds `repos/` and
`trees/`. It is not a Git repository and not a junji project home.
_Avoid_: project home (that is `.koi/`), workspace, `~/.shinju`

**Cache**:
A bare clone at `<home>/repos/<name>.git`. `<name>` is a GitHub-style
`owner/repo` (`getkoi/koi`) or a single slug. It holds objects and remote-tracking
refs. It is not a place you work.
_Avoid_: project, repository (when meaning this directory), clone, checkout, main

**Worktree**:
A linked working tree at `<home>/trees/<cache>/<task>/`, attached to a cache
(`trees/getkoi/koi/prd` when the cache is `getkoi/koi`).
_Avoid_: clone, checkout (when meaning this directory), project, working folder

**Task**:
The worktree's directory name and its Git branch name — the same slug.
_Avoid_: phase, ticket, feature (when meaning this slug)

**Koi run**:
A junji/yokai project home inside a worktree (`.koi/`, with `.koi/run/` as the
working folder). One worktree, one run. Not a hive.
_Avoid_: hive, yokai run (the driver process), project (unqualified)

**Status**:
A worktree's reported Git state: dirty, unpushed, merged, or open.
_Avoid_: clean (the command), healthy, synced
