# Junji lives in its own repository

Status: accepted.

The method skill's source is [getkoi/junji](https://github.com/getkoi/junji). This repository keeps
the shared `.koi/` convention and the Yokai driver. Yokai still does not embed the skill; it reads
the repository files under `.koi/run/`.

The new repository holds the current skill tree in one commit. Monorepo history stayed here because
commits that touched the skill also describe driver work. A submodule or a vendored copy would keep
two sources for a tree the driver does not execute.

Install the method with `npx skills add getkoi/junji`. The repository stays private until a separate
publish decision. Package checks that quoted template spans match, and that `BACKLOG.template.md`
contains no phase heading, run in the Junji repository.
