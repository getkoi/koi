# 0029 — Sensors folder: discover, fail-fast, N tengu sensors

Status: accepted

> Driver ADR. Implements framework [ADR-0005](../../../../docs/adr/0005-atomic-sensors-folder.md).

## Decision

Yokai reads the verification bar from **`.koi/sensors/*.sh`** (project home):

- Discover regular files ending in `.sh`, sort by filename, run each with `bash <path>` in the repo.
- **Fail-fast**: stop at the first non-zero exit; `GateOutcome.passed` is the aggregate; record
  `failed_sensor` (basename) when red.
- Missing folder or zero `*.sh` ⇒ halt before any agent turn (fail closed).
- Tengu flow passes **one authoritative ComputationalSensor per script** (name = filename stem) so
  feedback and the TUI name which sensor is red.

## Why

Atomic scripts only pay off if the supervisor and tengu can attribute failures. Sequential fail-fast
keeps red-run cost proportional to the first failing check.

## Consequences

- `config.sensors_dir()` is the sensors path; `gate.rs` is the sensors runner.
- Preflight/doctor check for ≥1 `*.sh`.
