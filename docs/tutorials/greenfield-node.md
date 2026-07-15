# Greenfield Node (host-first)

Spin up mugen on a **new Node** git repo and run yokai on the **host** (no sandbox).
For isolation later, see [Apple](apple-sandbox.md) or [Docker sbx](docker-sbx.md).
Concepts: [mental model](mental-model.md).

> **Agent:** this walkthrough uses **opencode**. For claude/cursor, choose that agent
> in `mugen init` and use its login (USAGE → Logging in).

## Prerequisites

- git, Node.js 18+, npm
- OpenCode CLI on PATH (`npm install -g opencode-ai@latest`)
- `mugen` + `yokai` installed ([USAGE → Install](../USAGE.md#install))
- junji skill available in your coding agent (`npx skills add matheusps/mugen`)

## 1. Empty repo + tiny package

```bash
mkdir my-node-app && cd my-node-app
git init
npm init -y
# add a trivial test script your gate will run, e.g. "test": "node -e \"process.exit(0)\""
git add -A && git commit -m "chore: empty node package"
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

Suggested answers for this tutorial:

| Prompt | Choice |
|--------|--------|
| Agent | `opencode` |
| Flow | `tengu` (default) or `oni` |
| Sandbox | **No** |

Init writes `.mugen/run/config.yml` and `.mugen/sandbox.yml` (`enabled: false`).
It does **not** scaffold `Dockerfile.sandbox` when sandbox is off.

## 4. Gate

`/junji plan` can scaffold `.mugen/gate.sh` when absent. For a minimal host gate now:

```bash
cat > .mugen/gate.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
npm test
EOF
bash .mugen/gate.sh
```

## 5. Begin the junji effort

In your coding agent (OpenCode, Claude Code, …):

```text
/junji begin
```

That scaffolds the **working folder** under `.mugen/run/` (CONTEXT, WORKLOG, …).
Method detail: [junji GUIDE](../../skills/junji/GUIDE.md) — do not skip `plan` /
`refine` before expecting useful `next` phases.

## 6. Doctor, then yokai

```bash
mugen doctor --probe
yokai --once          # one phase; or bare `yokai` for the full auto run
```

Working folder defaults to `.mugen/run`; repo is `.`.

## Next

- Method verbs → [GUIDE](../../skills/junji/GUIDE.md)
- Enable isolation → [Apple sandbox](apple-sandbox.md) or [Docker sbx](docker-sbx.md)
- Map of durable vs volatile → [mental model](mental-model.md)

## Troubleshooting

| Symptom | Fix |
|---------|-----|
| doctor fails on agent | install `opencode`; run `/connect` on the host |
| every phase **gate red** | run `bash .mugen/gate.sh` by hand; fix `npm test` |
| “not a git repo” | `git init` + at least one commit |
| want sandbox later | re-run `mugen init` with sandbox Yes, or edit `.mugen/sandbox.yml` and follow a sandbox tutorial |
