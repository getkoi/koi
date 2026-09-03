# Shinju home is not a junji project home

**`.koi/`** remains the junji **project home** (framework ADR-0004): one per
repo, sensors and sandbox, working folder `.koi/run/`. **`~/shinju`** is a
different directory — shinju's machine-wide **home** of bare Git caches and
linked worktrees. It is not a project home, does not replace `.koi/`, and does
not make yokai or junji multi-repo. A koi run attached by shinju is still
`.koi/` inside one worktree.
