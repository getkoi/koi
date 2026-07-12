# 0020 — Docker Sandbox run mode (thin host launcher)

Status: accepted — builds on [0007](0007-init-config-wizard-and-begin-reconnaissance.md) (config
wizard + file surface) and the co-located topology validated in the Docker Sandboxes spike
([USAGE](../../../../docs/USAGE.md)). Glossary: **Sandbox mode** / **Sandbox launcher** in
[`CONTEXT.md`](../../CONTEXT.md).

## Decision

When `.mugen/config.yml` has `sandbox.enabled: true`, host `yokai` is a **thin launcher**: it
ensures a named Docker Sandbox (lazy `sbx create` with a per-agent kit), copies Linux `yokai` /
`mugen` into the VM via `sbx cp`, then `sbx exec`s the same argv with `YOKAI_SANDBOX_INNER=1`. The
supervisor, ACP spawn, git, and gate all run **inside** the sandbox against a **direct** workspace
mount. `yokai --host` forces the local supervisor; the inner process never re-launches.

Config shape (optional `name`; kit derived from `agent`):

```yaml
sandbox:
  enabled: true
  name: yokai-myproj   # optional — default yokai-<repo-basename>
```

`mugen init` asks whether to use a sandbox; **default No**. Kits live under
`crates/yokai/sandbox/kits/` and are installed to `~/.local/share/mugen/kits/`. Linux
binaries land at `~/.local/share/mugen/bin/yokai-linux-<arch>` (and `mugen-…`); the
launcher `sbx cp`s them on ensure. On non-Linux hosts they are built
**automatically via Docker** (`scripts/build-linux-artifacts.sh` — same daemon
`sbx` needs); `./install.sh` runs that script, and the launcher re-runs it if the
artifacts are missing.

## Why

- **Co-location matches the contract.** Verification trusts on-disk git + gate; remote agent / host
  supervisor splits those worlds.
- **Init stays a config wizard.** Provisioning needs `sbx` + network; lazy create on first `yokai`
  keeps ADR-0007’s “write config, don’t hang” posture.
- **Docker-built Linux ELFs on macOS.** Prefer the `docker` CLI when present; otherwise
  build inside a throwaway `sbx` shell sandbox (`scripts/build-linux-artifacts.sh`). Either
  path avoids a cross-linker. GitHub Releases can still replace the build step later.

## Later — GitHub Release assets

Graduate binary provision without changing the launcher/inner split: publish
`yokai-*-unknown-linux-gnu` (and `mugen-…`) on GitHub Releases; kit install or the host launcher
fetches by version into `~/.local/share/mugen/bin/` (or the kit installs into the image). Kits may
move to OCI later. Until then, Docker build + `sbx cp` remain authoritative.

## Considered options

- **Host supervisor, sandboxed agent only** — rejected: no remote ACP connector; FS/git diverge.
- **Eager sandbox create in `mugen init`** — rejected: blocks config write on missing `sbx`.
- **Build yokai inside the VM each run** — rejected: too slow/fragile for product path.
- **Manual / cross-linker ELFs on macOS** — rejected: friction; Docker is already required for `sbx`.
- **OCI / release-download for v1** — deferred (see Later); needs publish pipeline first.
