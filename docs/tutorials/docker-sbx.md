# Docker Sandboxes (sbx)

Run yokai inside a **Docker Sandbox** (`backend: docker`): Docker Desktop + the
`sbx` CLI. The repository still owns the OCI image via `.mugen/Dockerfile.sandbox`.

Concepts: [mental model](mental-model.md). Commands: [cheatsheet](cheatsheet.md).

> **Agent:** **opencode** in the image. Credentials typically stay on the host via
> `sbx secret` / the sandbox proxy (see Docker’s credentials docs).

## Prerequisites

- **Docker Desktop running** (so `unix://…/docker.sock` exists)
- Docker Sandboxes / `sbx` available and logged in
- Repo with git; `mugen` / `yokai` on the host ([USAGE](../USAGE.md#install))

```bash
docker version          # daemon must respond
sbx login               # once
```

If you see `failed to connect to the docker API` / `docker.sock: no such file`,
start Docker Desktop (or use the [Apple](apple-sandbox.md) backend instead).

## 1. Enable sandbox (init)

```bash
cd /path/to/repo
mugen init
```

| Prompt | Choice |
|--------|--------|
| Agent | `opencode` |
| Sandbox | **Yes** |
| Backend | **docker** |
| Image tag | accept `mugen-<repo>-sandbox` (or your name) |

Init scaffolds `.mugen/Dockerfile.sandbox` (often from a sandbox template base)
and `.mugen/sandbox.yml` with `backend: docker`.

## 2. Build the image

```bash
docker build -f .mugen/Dockerfile.sandbox -t mugen-<repo>-sandbox .
```

Point `image:` in `.mugen/sandbox.yml` at that tag. Bake `opencode` (and gate
tools) into the Dockerfile — stock bases without the agent fail preflight.

Optional secrets (provider-dependent):

```bash
# examples — see current sbx docs for flags
sbx secret set -g openai
# sbx secret set -g anthropic
# sbx secret set -g openrouter
```

## 3. Doctor and yokai

```bash
mugen doctor --probe
yokai
```

The launcher creates/reconnects the named sandbox from your `image:` — it does
not assemble kits. Workspace mounts read-write at the same absolute path.

## 4. Recreate after rebuilds

```bash
# remove the named sandbox (see `sbx --help` for exact syntax)
sbx rm yokai-<repo>
docker build -f .mugen/Dockerfile.sandbox -t mugen-<repo>-sandbox .
yokai
```

## Escape hatches

```bash
yokai --host
```

`.mugen/sandbox-setup.sh` is optional and once-per-sandbox — agent install belongs
in the Dockerfile.

## Next

- [Apple sandbox](apple-sandbox.md) on Mac without Docker Desktop for builds
- Host-first → [existing project](existing-project.md)
- Reference → [USAGE → Sandboxes](../USAGE.md#sandboxes)

## Troubleshooting

| Symptom | Fix |
|---------|-----|
| `docker.sock` missing | start Docker Desktop; retry `docker build` |
| `opencode not found` inside sandbox | rebuild image with agent; recreate named sandbox |
| `sbx` auth / secret errors | `sbx login`; set provider secrets; see Docker credentials guide |
| wrong image | `image:` in `.mugen/sandbox.yml` must match the tag you built |
| kits / `sandbox.tools` | removed — repo owns the image ([ADR-0027](../../crates/yokai/docs/adr/0027-repo-owned-sandbox-image.md)) |
