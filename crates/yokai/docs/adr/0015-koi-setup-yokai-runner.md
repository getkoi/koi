# 0015 — Split setup into `koi`; yokai is a fail-fast runner

Status: superseded by [ADR-0053](0053-owned-onboarding-and-reviewed-gate.md).

Historical decision below; current ownership and commands are in ADR-0053.

## Decision

- **`koi`** is a separate crate/binary that owns project setup: `koi init` (config wizard)
  and `koi doctor` (preflight).
- **`yokai`** is a flat fail-fast runner with **no subcommands**. Bare `yokai` drives phases with
  `[gated]` phases **pre-authorized** (gated phases proceed without per-phase approval).
  `yokai --guarded` halts at `[gated]`.
- Yokai does **not** scaffold or write config. Missing `.koi/` / required files → exit
  immediately with a pointer to `koi init` / `/junji begin` / `koi doctor`.

## Context

Setup and the phase supervisor were separate concerns on different CLIs. The product brand is
**koi**; the driver mythic name is **yokai**. Setup belongs on the product CLI; the runner
should be the shortest possible invocation for unattended work.

## Why

- **`koi init` matches the brand** users install and the `.koi/` folder it creates.
- **Bare `yokai` is the common path** for unattended runs (gated phases allowed once up front).
- **`--guarded` is the safer opt-in**, not the default — bare `yokai` is the unattended path.
- **Fail-fast** keeps the runner honest: no silent scaffolding, no hanging wizard.

## CLI surface

| Command | Role |
|---------|------|
| `koi init` | Write `.koi/run/config.yml` (+ stub / tengu.yml) |
| `koi doctor [--probe]` | Preflight |
| `yokai` | Run (allow gated) |
| `yokai --guarded` | Run (halt at `[gated]`) |
| `yokai --once` / `--headless` / … | Same per-run flags as before |

Removed from yokai: subcommands and per-run `--allow-gated` (replaced by bare `yokai` + `--guarded`).

## Consequences

- `install.sh` installs both binaries.
- Init module and ratatui step-strip wizard live in `crates/koi/`; yokai is a library + thin binary.
- Docs and skill text describe bare `yokai` as pre-authorizing gated phases.
