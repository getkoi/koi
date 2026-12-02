# 0027 — Repo-owned sandbox image

Amended by [ADR-0053](0053-owned-onboarding-and-reviewed-gate.md): Sandbox preferences now live in the `sandbox` mapping of `.koi/yokai.yml`, with optional effort overrides. The launcher copies only Yokai.

Amended by [ADR-0064](0064-download-release-linux-yokai.md): the launcher downloads the release Linux `yokai` for its own version instead of building it from a checkout.

Status: accepted

> Driver ADR. Thin launcher + in-VM harness copy. Durable sandbox lives in `.koi/sandbox.yml`
> (framework [ADR-0004](../../../../docs/adr/0004-project-home-and-run-working-folder.md)).

## Decision

The **repository** owns the OCI image (coding agent + gate tools). Koi owns only the
**sandbox launcher** and copying **Linux harness binaries** (`yokai` / `koi`) into the VM.

Durable `.koi/sandbox.yml` declares:

- `enabled`, `backend: docker | apple`
- `image` — **required when enabled** (both backends); missing image → fail closed
- optional `name`, apple-only `memory` / `cpus`

No framework-owned image catalog. Optional `.koi/sandbox-setup.sh` remains a
once-per-sandbox repo hook. Docs may show sample Dockerfiles; the framework does not
ship or install images.

Launcher: ensure named sandbox from the declared image → copy harness binaries → run setup
script once if present → exec inner supervisor (`YOKAI_SANDBOX_INNER=1`). Escape: `yokai --host`.

## Why

Maintaining language- and agent-specific images does not scale and fights a
technology-agnostic product. Finite agent *adapters* stay in host code; they are not a reason
to catalog images.

## Considered options

- **Ship a small agent-kit convenience layer** — rejected: still a catalog; repo image should
  already include the agent.
- **Stock default image when `image` omitted** — rejected: hides ownership; fail closed instead.

## Consequences

- `koi init` writes `.koi/sandbox.yml` (durable) and `.koi/run/config.yml` (volatile).
- Doctor probes require `image` when sandbox is enabled.
