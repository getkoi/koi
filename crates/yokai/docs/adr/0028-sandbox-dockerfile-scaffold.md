# 0028 — Sandbox Dockerfile scaffold (primary agent path)

Status: accepted

> Driver ADR. Clarifies [ADR-0027](0027-repo-owned-sandbox-image.md): a stock base
> image without the coding agent is not enough. The project Dockerfile is the
> primary provision path.

## Decision

When sandbox is enabled, `mugen init` write-if-absent **`.mugen/Dockerfile.sandbox`**
in the project home — an agent-aware recipe (claude / cursor / opencode) that bakes
the agent (and basic tools) into an OCI image. Init steers `sandbox.yml` `image:`
toward a suggested local tag (e.g. `mugen-<repo>-sandbox`) and prints the build
command. It does **not** auto-build, does **not** publish a framework image catalog,
and does **not** always scaffold `sandbox-setup.sh`.

`.mugen/sandbox-setup.sh` remains an optional once-per-sandbox escape hatch for
extras the image does not cover. After rebuilding the image or changing the agent,
recreate the named sandbox.

Known agent-less stock tags (e.g. `node:22-bookworm`) are warned against at init
when used as the sole image without a project Dockerfile build.

## Why

Inner preflight requires the agent CLI on PATH in the VM. Pointing at a generic
base (Apple’s former default) fails with `opencode not found`. Baking the agent
into a project-owned Dockerfile matches ADR-0027 ownership without reintroducing
kits or a published catalog.

## Consequences

- Durable project home may include `Dockerfile.sandbox` beside `sandbox.yml` / `gate.sh`.
- Doctor warns (does not fail) when sandbox is enabled and `Dockerfile.sandbox` is missing.
- USAGE documents: build → set `image:` → recreate sandbox on change.
