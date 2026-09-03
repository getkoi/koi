# Bare cache home under ~/shinju

Shinju's home is `~/shinju` (override `SHINJU_HOME`), not XDG and not a hidden
`~/.shinju`. Caches are **bare** clones at `repos/<name>.git` where `<name>` is
`owner/repo` (like `gh`) or a single slug; worktrees live at
`trees/<name>/<task>/`. `sj add getkoi/koi` uses `gh repo clone` (ADR-0002). The crate
does not depend on yokai, koi, or tori; `sj koi` shells out to the `koi` binary so
attaching a run stays the setup CLI's job. Hive / cross-repo yokai is out of
this crate.
