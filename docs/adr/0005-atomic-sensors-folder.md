# 0005 — Atomic sensors folder is the verification bar

Status: accepted

> Framework-level ADR. Defines the durable verification artifact in
> [ADR-0004](0004-project-home-and-run-working-folder.md).

## Decision

The project-home verification bar is **`.koi/sensors/`**: a folder of atomic `*.sh` scripts.
Each script is one concern (exit 0 ⇒ pass). The **gate** is the aggregate verdict — green iff every
discovered script passes.

`plan` scaffolds sensors once when the folder has no `*.sh`; if scripts already exist, it mirrors
them into CONTEXT prose and does not overwrite. Scripts survive `consolidate`.

## Why

A monolithic gate script hides which check failed and encourages multi-concern scripts. Atomic files keep
the bar composable, nameable in the driver/TUI, and independently editable across stacks.

## Consequences

- Durable project home lists `sensors/` (ADR-0004).
- Driver discovery and fail-fast semantics: yokai ADR-0029.
