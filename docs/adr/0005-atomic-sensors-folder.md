# 0005 — Atomic sensors folder is the verification bar

Status: amended by [ADR-0007](0007-independent-junji-and-yokai-setup.md)

> Framework-level ADR. Defines the durable verification artifact in
> [ADR-0004](0004-project-home-and-run-working-folder.md).

## Decision

Yokai’s executable verification gate is **`.koi/sensors/`**: a folder of atomic `*.sh` scripts.
Each script is one concern (exit 0 ⇒ pass). The **gate** is the aggregate verdict — green iff every
discovered script passes.

Junji defines runnable commands in CONTEXT; scripts are optional for manual execution. Yokai owns
its executable gate and proposes scripts through its configured agent for human review. It records
the reviewed bar and script contents and refuses unattended execution after either changes. Existing
scripts may be reused. Valid failing checks are preserved and reported. Scripts survive consolidation.

## Why

A monolithic gate script hides which check failed and encourages multi-concern scripts. Atomic files keep
the bar composable, nameable in the driver/TUI, and independently editable across stacks.

## Consequences

- Durable project home lists `sensors/` (ADR-0004).
- Driver discovery and fail-fast semantics: yokai ADR-0029.
