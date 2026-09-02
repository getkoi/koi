# 0028 — Sandbox Dockerfile scaffold (primary agent path)

Status: accepted (scaffold owner superseded by [0032](0032-koi-setup-owns-project-home.md):
`koi setup` scaffolds the Dockerfile, not `init`)

> Driver ADR. Clarifies [ADR-0027](0027-repo-owned-sandbox-image.md): a stock base
> image without the coding agent is not enough. The project Dockerfile is the
> primary provision path.

## Decision

When sandbox is enabled, `koi init` write-if-absent **`.koi/Dockerfile.sandbox`**
in the project home — an agent-aware recipe (claude / cursor / opencode / codex) that bakes
the agent (and basic tools) into an OCI image. Init steers `sandbox.yml` `image:`
toward a suggested local tag (e.g. `koi-<repo>-sandbox`) and prints the build
command. It does **not** auto-build, does **not** publish a framework image catalog,
and does **not** always scaffold `sandbox-setup.sh`.

`.koi/sandbox-setup.sh` remains an optional once-per-sandbox escape hatch for
extras the image does not cover. After rebuilding the image or changing the agent,
recreate the named sandbox.

Known agent-less stock tags (e.g. `node:22-bookworm`) are warned against at init
when used as the sole image without a project Dockerfile build.

## Why

Inner preflight requires the agent CLI on PATH in the VM. Pointing at a generic
base fails with `opencode not found`. Baking the agent into a project-owned
Dockerfile matches ADR-0027 ownership: the repo declares the image; the framework
does not publish one.

## Consequences

- Durable project home may include `Dockerfile.sandbox` beside `sandbox.yml` / `sensors/`.
- Doctor warns (does not fail) when sandbox is enabled and `Dockerfile.sandbox` is missing.
- USAGE documents: build → set `image:` → recreate sandbox on change.
