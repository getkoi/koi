# 0027 — Repo-owned sandbox image; kits retired

Status: accepted

> Driver ADR. Supersedes the provision path in [ADR-0020](0020-docker-sandbox-run-mode.md),
> [ADR-0021](0021-sandbox-toolchains.md), and the kit-oriented parts of
> [ADR-0024](0024-apple-container-sandbox-backend.md). Thin launcher + in-VM harness copy remain.
> Layout: durable sandbox lives in `.mugen/sandbox.yml` (framework [ADR-0004](../../../../docs/adr/0004-project-home-and-run-working-folder.md)).

## Decision

The **repository** owns the OCI image (coding agent + gate tools). Mugen owns only the
**sandbox launcher** and copying **Linux harness binaries** (`yokai` / `mugen`) into the VM.

Durable `.mugen/sandbox.yml` declares:

- `enabled`, `backend: docker | apple`
- `image` — **required when enabled** (both backends); missing image → fail closed
- optional `name`, apple-only `memory` / `cpus`

No `sandbox.tools`, no agent kits, no toolchain mixin kits. Optional `.mugen/sandbox-setup.sh`
remains a once-per-sandbox repo hook. Docs may show sample Dockerfiles; the framework does not
ship or install a kit catalog.

Launcher: ensure named sandbox from the declared image → copy harness binaries → run setup
script once if present → exec inner supervisor (`YOKAI_SANDBOX_INNER=1`). Escape: `yokai --host`.

## Why

Maintaining language- and agent-specific images/kits does not scale and fights a
technology-agnostic product. Finite agent *adapters* stay in host code; they are not a reason
to catalog images.

## Considered options

- **Keep a small agent-kit convenience layer** — rejected: still a catalog; repo image should
  already include the agent.
- **Stock default image when `image` omitted** — rejected: hides ownership; fail closed instead.

## Consequences

- `install.sh` stops installing kits under `~/.local/share/mugen/kits/`.
- `mugen init` writes `.mugen/sandbox.yml` (durable) and `.mugen/run/config.yml` (volatile).
- Doctor probes require `image` when sandbox is enabled.
