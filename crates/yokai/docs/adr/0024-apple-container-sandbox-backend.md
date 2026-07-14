# 0024 — Apple Container as a second sandbox backend (MVP)

Status: accepted for the Apple backend choice; kit/provision path superseded by
[ADR-0027](0027-repo-owned-sandbox-image.md). Builds on [0020](0020-docker-sandbox-run-mode.md).
Glossary: **Sandbox backend** in [`CONTEXT.md`](../../CONTEXT.md).

## Decision

Sandbox mode stays one product path (`sandbox.enabled` + thin host launcher + inner
`YOKAI_SANDBOX_INNER=1`). The host engine is selectable via `sandbox.backend`:

- `docker` (default) — existing Docker Sandboxes / `sbx` path (kits, toolchains, `sbx secret`)
- `apple` — Apple Container (`container` CLI) MVP: named persistent Linux VM, bind-mount the
  repo at the **same absolute path**, copy Linux ELFs, exec inner yokai; default image
  `node:22-bookworm` (overridable as `sandbox.image`)

Apple MVP deliberately skips agent kits, toolchain kit stacking, and host secret proxy.
On ensure it still **bootstraps** what inner preflight needs when possible: `git`
plus a per-agent recipe (`opencode` → `npm install -g opencode-ai`; `claude` →
verify node/npx; `cursor` → fail with guidance). That is not kit parity — just
enough for day-1 runs on the default Node image. Agent auth remains **in-VM**
(login once inside the named container). A non-empty `sandbox.tools` with
`backend: apple` fails fast. `mugen init` asks docker vs apple when sandbox is
enabled (toolchain multiselect only for docker). Linux artifact builds prefer
docker → sbx → `container` (`scripts/build-linux-artifacts.sh`).

## Why

- Co-location (ADR-0020) is backend-agnostic; users on macOS 26 + Apple silicon may prefer
  Apple Container over Docker Desktop / `sbx`.
- Keeping `docker` as default and both backends avoids breaking existing sandbox installs.
- Full kit/secret parity on Apple is a later pass — MVP proves the launcher split first.

## Considered options

- **Replace Docker Sandboxes** — rejected: macOS 26 gate; existing `sbx` users.
- **Full parity in v1** — deferred: kits and credentials are the hard Apple-specific work.
- **Mount host credential dirs / invent a secret store** — rejected for MVP; in-VM auth is enough.
- **Auto-pick backend from which CLI is installed** — rejected: surprising; config stays explicit.
