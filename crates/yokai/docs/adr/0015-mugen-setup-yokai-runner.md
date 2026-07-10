# 0015 — Split setup into `mugen`; yokai is a fail-fast runner

Status: accepted

## Decision

- **`mugen`** is a separate crate/binary that owns project setup: `mugen init` (config wizard)
  and `mugen doctor` (preflight).
- **`yokai`** is a flat fail-fast runner with **no subcommands**. Bare `yokai` drives phases with
  🔒 gated phases **pre-authorized** (equivalent to the old `yokai run --allow-gated`).
  `yokai --guarded` restores the old halt-at-🔒 behavior.
- Yokai does **not** scaffold or write config. Missing `.mugen/` / required files → exit
  immediately with a pointer to `mugen init` / `/junji begin` / `mugen doctor`.

## Context

`yokai init` / `yokai doctor` / `yokai run` mixed product onboarding with the phase supervisor.
The product brand is **mugen**; the driver mythic name is **yokai**. Setup belongs on the
product CLI; the runner should be the shortest possible invocation for unattended work.

## Why

- **`mugen init` matches the brand** users install and the `.mugen/` folder it creates.
- **Bare `yokai` is the common path** for unattended runs (gated phases allowed once up front).
- **`--guarded` is the safer opt-in**, not the default — inverting the old `--allow-gated` flag
  so the short command does the unattended thing.
- **Fail-fast** keeps the runner honest: no silent scaffolding, no hanging wizard.

## CLI surface

| Command | Role |
|---------|------|
| `mugen init` | Write `.mugen/config.yml` (+ stub / tengu.yml) |
| `mugen doctor [--probe]` | Preflight |
| `yokai` | Run (allow gated) |
| `yokai --guarded` | Run (halt at 🔒) |
| `yokai --once` / `--headless` / … | Same per-run flags as before |

Removed from yokai: `init`, `run`, `doctor`, `--allow-gated`.

## Consequences

- `install.sh` installs both binaries.
- Init module and `inquire` live in `crates/mugen/`; yokai is a library + thin binary.
- Docs and skill text describe bare `yokai` as pre-authorizing gated phases.
