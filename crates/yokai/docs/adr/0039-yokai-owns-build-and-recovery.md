# 0039 — yokai owns the Build loop and recovery

Status: accepted — supersedes [0006](0006-tengu-self-correction-harness.md),
[0016](0016-harness-owned-turn-prompts.md), [0017](0017-amabie-recovery-harness.md),
[0031](0031-tengu-only-implementation.md). [0005](0005-workspace-split-extract-acp-connector.md)
still holds for **tori**; the workspace is now `tori`, `yokai`, `koi`.

Yokai inlines the former tengu Build loop and amabie recovery as modules
(`crates/yokai/src/build/`, `crates/yokai/src/recovery/`). Turn prompts live in
`crates/yokai/prompts/`. Tuning is `config.yml` `build:` (`max_iters`, `judge`, `guides`),
not a second file. Standalone `tengu` / `amabie` binaries are gone.

The extra crates, `tengu.yml`, and a second docs context made the system harder to follow than
the split was worth. Yokai was already the only in-tree caller. The loop still does not know
phases, commits, or the backlog; the supervisor still owns the contract; recovery still cannot
declare done. Product names tengu and amabie are retired. Loop vocabulary (iteration, verdict,
judge, guides, `FEEDBACK.md`) stays in the yokai glossary.

Considered: keep library crates without documenting them (the crate boundary was the confusion);
melt the loop into the supervisor (mixes converge-this-spec with mark-BACKLOG). Rejected both.
