# Cheatsheet

Commands only. Concepts: [mental model](mental-model.md). Detail: [USAGE](../USAGE.md).

## Install (once)

```bash
# from a mugen checkout
./install.sh
# ensures mugen + yokai on PATH (~/.cargo/bin)
```

```bash
# OpenCode on the host
npm install -g opencode-ai@latest
opencode    # then /connect
```

## Project init (host-first)

```bash
cd /path/to/repo
mugen init
# agent: opencode
# sandbox: No
```

```bash
# in the coding agent
/junji begin
```

```bash
mugen doctor --probe
yokai          # or: yokai --once
yokai --guarded
yokai --host   # force host even if sandbox enabled
```

## Gate sketches

```bash
# Node — .mugen/gate.sh
#!/usr/bin/env bash
set -euo pipefail
npm test
```

```bash
# Rust — .mugen/gate.sh
#!/usr/bin/env bash
set -euo pipefail
cargo fmt --check
cargo clippy -- -D warnings
cargo test
```

```bash
chmod +x .mugen/gate.sh   # optional; driver runs via bash
bash .mugen/gate.sh       # smoke-test by hand
```

## Sandbox — Apple

```bash
container system start
mugen init                # sandbox Yes, backend apple, agent opencode
container build -f .mugen/Dockerfile.sandbox -t mugen-<repo>-sandbox .
# ensure .mugen/sandbox.yml image: matches
mugen doctor --probe
yokai
# first time: auth inside the VM
container exec -it yokai-<repo> opencode   # then /connect
```

```bash
# recreate after image rebuild / agent change
container stop yokai-<repo> && container rm yokai-<repo>
yokai
```

## Sandbox — Docker sbx

```bash
# Docker Desktop must be running (docker.sock present)
sbx login
mugen init                # sandbox Yes, backend docker, agent opencode
docker build -f .mugen/Dockerfile.sandbox -t mugen-<repo>-sandbox .
# ensure .mugen/sandbox.yml image: matches
# optional: sbx secret set -g openai   # or anthropic / openrouter / …
mugen doctor --probe
yokai
```

```bash
# recreate after image rebuild
sbx rm yokai-<repo>       # exact flag/name: see sbx --help
yokai
```

## Durable config snippets

```yaml
# .mugen/sandbox.yml
enabled: true
backend: apple            # or docker
image: mugen-myproj-sandbox
# name: yokai-myproj
# memory: 8g              # apple only
# cpus: 4                 # apple only
```

```yaml
# .mugen/run/config.yml — no sandbox: block
agent: opencode
flow: tengu
```

## Doctor & consolidate

```bash
mugen doctor
mugen doctor --probe
# consolidate (in agent): /junji consolidate
# removes only .mugen/run/ — gate + sandbox.yml + Dockerfile.sandbox stay
```
