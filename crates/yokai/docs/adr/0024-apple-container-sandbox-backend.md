# 0024 — Apple Container as a second sandbox backend

Status: accepted — see [0027](0027-repo-owned-sandbox-image.md) for repo-owned image provision.
Amended by [0064](0064-download-release-linux-yokai.md): Linux artifacts come from the release; the build script is for dev builds only.
Glossary: **Sandbox backend** in [`CONTEXT.md`](../../CONTEXT.md).

## Decision

Sandbox mode stays one product path (`sandbox.enabled` + thin host launcher + inner
`YOKAI_SANDBOX_INNER=1`). The host engine is selectable via `sandbox.backend`:

- `docker` (default) — Docker Sandboxes / `sbx`: named sandbox from the repo-owned
  `image`, bind-mount the repo, copy Linux ELFs, exec inner yokai; host credentials via
  `sbx secret` when configured
- `apple` — Apple Container (`container` CLI): named persistent Linux VM, bind-mount the
  repo at the **same absolute path**, copy Linux ELFs, exec inner yokai; `image` required
  when enabled (ADR-0027)

Both backends use the repo-owned OCI image (ADR-0027 / ADR-0028). Agent auth for Apple
stays **in-VM** (login once inside the named container). `koi init` asks docker vs apple
when sandbox is enabled. Linux artifact builds prefer docker → sbx → `container`
(`scripts/build-linux-artifacts.sh`).

## Why

- Co-location is backend-agnostic; users on macOS 26 + Apple silicon may prefer
  Apple Container over Docker Desktop / `sbx`.
- Keeping `docker` as default and both backends keeps one product path with an explicit
  config choice.
- Full credential-proxy parity on Apple is a later pass — MVP proves the launcher split first.

## Considered options

- **Replace Docker Sandboxes** — rejected: macOS 26 gate; existing `sbx` users.
- **Full credential-proxy parity in v1** — deferred: Apple-specific work.
- **Mount host credential dirs / invent a secret store** — rejected for MVP; in-VM auth is enough.
- **Auto-pick backend from which CLI is installed** — rejected: surprising; config stays explicit.
