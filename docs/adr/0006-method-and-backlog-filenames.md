# 0006 — METHOD.md and BACKLOG.md

Status: accepted — amends the working-folder file list in
[ADR-0004](0004-project-home-and-run-working-folder.md).

The working-folder how-to is **`METHOD.md`** (was `HOW-WE-WORK.md`). The living phase list is
**`BACKLOG.md`** (was `WORKLOG.md`). Glossaries use **Method** and **Backlog**; **worklog** is the old
name.

`begin` copies `METHOD.template.md` and `BACKLOG.template.md` verbatim into `.koi/run/`. Those templates
are begin-ready: METHOD has no project name; BACKLOG has `Next action: /junji plan` and an empty phase
list (no example headings yokai would parse). Yokai reads those paths only. `koi init`'s live-project
heuristic is `BACKLOG.md` present. Hard cut: no dual-read of the old names. In-flight trees `git mv`
the two files.

## Why

`HOW-WE-WORK.md` read as a process essay; the file is the per-phase how-to, so **METHOD**. The phase
list *is* the remaining work; **Backlog** is the term. The earlier glossary that avoided "backlog" is
reversed.
