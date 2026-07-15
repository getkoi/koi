# Greenfield Rust (host-first)

Spin up mugen on a **new Rust** git repo and run yokai on the **host** (no sandbox).
For isolation later, see [Apple](apple-sandbox.md) or [Docker sbx](docker-sbx.md).
Concepts: [mental model](mental-model.md).

> **Agent:** this walkthrough uses **opencode**. For claude/cursor, choose that agent
> in `mugen init` and use its login (USAGE → Logging in).

## Prerequisites

- git, Rust toolchain (`cargo`, `rustfmt`, `clippy`)
- OpenCode CLI on PATH (`npm install -g opencode-ai@latest` — Node needed only for the CLI install)
- `mugen` + `yokai` installed ([USAGE → Install](../USAGE.md#install))
- junji skill available in your coding agent (`npx skills add matheusps/mugen`)

## 1. Empty repo + crate

```bash
cargo new my-rust-app
cd my-rust-app
git add -A && git commit -m "chore: cargo new"
```

## 2. Log the agent in (host)

```bash
opencode
# /connect — configure a provider, then exit
```

## 3. `mugen init` (sandbox off)

```bash
mugen init
```

| Prompt | Choice |
|--------|--------|
| Agent | `opencode` |
| Flow | `tengu` (default) or `oni` |
| Sandbox | **No** |

## 4. Gate

Minimal durable gate at project-home root:

```bash
cat > .mugen/gate.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
cargo fmt --check
cargo clippy -- -D warnings
cargo test
EOF
bash .mugen/gate.sh
```

`/junji plan` scaffolds a gate when absent and otherwise mirrors existing commands into
CONTEXT — keep this file as the source of truth.

## 5. Begin the junji effort

```text
/junji begin
```

Working folder lands under `.mugen/run/`. Verbs: [junji GUIDE](../../skills/junji/GUIDE.md).

## 6. Doctor, then yokai

```bash
mugen doctor --probe
yokai --once
# or: yokai
```

## Next

- Method → [GUIDE](../../skills/junji/GUIDE.md)
- Sandbox → [Apple](apple-sandbox.md) / [Docker sbx](docker-sbx.md)
- Concepts → [mental model](mental-model.md)

## Troubleshooting

| Symptom | Fix |
|---------|-----|
| clippy/fmt missing | `rustup component add rustfmt clippy` |
| doctor fails on agent | install `opencode`; `/connect` on the host |
| gate red | run `bash .mugen/gate.sh` locally until green |
| sandbox later | follow Apple or Docker tutorial; bake `cargo` + agent into `Dockerfile.sandbox` |
