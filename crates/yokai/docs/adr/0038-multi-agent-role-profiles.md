# Multi-agent / multi-model role profiles

Status: accepted — extends run config in
[0007](0007-init-config-wizard-and-begin-reconnaissance.md); glossary **Role profile** in
[`CONTEXT.md`](../../CONTEXT.md). Closes [getkoi/koi#31](https://github.com/getkoi/koi/issues/31).
Amended by [0049](0049-model-tiers.md): roles become optional `tier` lifts, not
per-role agent/model/effort.

## Decision

`.koi/run/config.yml` gains a `roles:` map for first-class turn profiles — `plan`, `coder`,
`judge`, `seal`, `triage` — each optionally setting `agent`, `model`, and `effort`. Top-level
`agent` / `model` / `effort` remain the **inheritance root**. Same-agent omissions inherit;
cross-agent omissions use that agent's defaults (`None`) and do **not** carry the previous
agent's model or effort. Unknown role keys hard-fail (`deny_unknown_fields`).

**Not v1 slots:** `repair` (inherits run defaults), sensors (non-agent). Permission, timeouts,
and full `session_options` stay run-global. No per-role CLI flags — `--agent` / `--model` /
`--effort` override defaults only; file roles still apply on top.

Yokai resolves profiles at `resolve()` into `RoleProfiles`. Tengu/amabie receive concrete
agent/model/effort per turn. Legacy `tengu.yml` `judge_model` and `recovery.model` still fold
into judge/triage when the role omits `model` (roles win when both set). Sandbox Dockerfile
scaffold and doctor/preflight probe the **union** of distinct agents in use and fail closed.

## Why

A single agent+model for the whole phase path blocks the common cost/quality split (strong
models for plan/judge, cheap ones for coder/seal) and blocks mixing providers in one run.
Each turn already opens a fresh ACP session, so multi-agent is a config + preflight problem,
not a session-lifetime one.

## Consequences

- `koi init` keeps a simple default path; advanced per-role overrides are opt-in.
- TUI header and session log show the **active** agent · model for the current turn.
- Multi-agent images are first-class when more than one agent is configured; single-agent
  scaffolds remain the default experience.
