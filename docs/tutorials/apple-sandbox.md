# Apple Container sandbox

Run yokai inside an **Apple Container** VM (`backend: apple`). You need
**macOS + Apple silicon** and the [`container`](https://github.com/apple/container) CLI.

Start from a repo that already has mugen (host-first tutorials work), or init
with sandbox on from scratch. Concepts: [mental model](mental-model.md).
Commands: [cheatsheet](cheatsheet.md).

> **Agent:** **opencode** baked into the image. Auth for Apple is **in-VM**, not
> only on the host.

## Prerequisites

- Apple Container installed; system service up
- Repo with git; `mugen` / `yokai` on the host ([USAGE](../USAGE.md#install))
- OpenCode install path for the **image** is via Dockerfile (below) — host CLI
  still useful for editing outside the VM

```bash
container system start
container --version
```

## 1. Enable sandbox (init)

```bash
cd /path/to/repo
mugen init
```

| Prompt | Choice |
|--------|--------|
| Agent | `opencode` |
| Sandbox | **Yes** |
| Backend | **apple** |
| Image tag | accept `mugen-<repo>-sandbox` (or your name) |

Init write-if-absent scaffolds `.mugen/Dockerfile.sandbox` and durable
`.mugen/sandbox.yml` with `backend: apple` and `image:`.

## 2. Build the image (no Docker Desktop)

Do **not** use `docker build` unless Docker is actually running. On Apple backend:

```bash
container build -f .mugen/Dockerfile.sandbox -t mugen-<repo>-sandbox .
```

Confirm `.mugen/sandbox.yml` `image:` matches that tag. The scaffolded Dockerfile
should install `opencode` (not a bare `node:22-bookworm` alone).

## 3. Doctor, first yokai, in-VM auth

```bash
mugen doctor --probe
yokai
```

First create uses default VM size (**8g / 4 cpus** unless overridden in
`sandbox.yml`). Then authenticate **inside** the named container once:

```bash
# default name: yokai-<repo-basename>
container exec -it yokai-<repo> opencode
# /connect — then exit
```

Re-run `yokai` / `mugen doctor --probe` after auth.

## 4. Recreate after image or agent changes

Limits and image layers are fixed at create time:

```bash
container stop yokai-<repo> && container rm yokai-<repo>
# rebuild if Dockerfile changed:
container build -f .mugen/Dockerfile.sandbox -t mugen-<repo>-sandbox .
yokai
# re-run in-VM /connect if the VM was wiped
```

Optional sizing in `.mugen/sandbox.yml`:

```yaml
memory: 8g
cpus: 4
```

## Escape hatches

```bash
yokai --host          # supervisor on the host despite sandbox.yml
```

Optional `.mugen/sandbox-setup.sh` runs once per sandbox for extras — **not** the
primary way to install the agent (bake it in the Dockerfile).

## Next

- [Docker sbx](docker-sbx.md) if you switch backends
- Host-only setup → [greenfield Node](greenfield-node.md) / [Rust](greenfield-rust.md)
- Reference → [USAGE → Sandboxes](../USAGE.md#sandboxes)

## Troubleshooting

| Symptom | Fix |
|---------|-----|
| `docker.sock` / docker API error | you ran `docker build`; use `container build` instead |
| `opencode not found` in-VM | image lacks the agent — fix Dockerfile, rebuild, **recreate** sandbox |
| auth fails inside yokai | run `opencode` + `/connect` via `container exec` |
| OOM / thrash | raise `memory`/`cpus`, recreate the container |
| doctor can’t see `container` | install CLI; `container system start` |
