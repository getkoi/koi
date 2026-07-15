# Existing project (host-first)

Adopt mugen on a repo that **already has code and tests**. Do not invent a new app —
wire the durable gate to what you already run in CI.

Sandbox stays **off** here. Isolation: [Apple](apple-sandbox.md) / [Docker sbx](docker-sbx.md).
Concepts: [mental model](mental-model.md).

> **Agent:** **opencode**. Swap to claude/cursor in `mugen init` if you prefer.

## Prerequisites

- An existing git repo with a green local verification command (tests, lint, …)
- OpenCode on PATH + `/connect` done on the host
- `mugen` + `yokai` ([USAGE → Install](../USAGE.md#install))
- junji skill in your coding agent

## 1. From the repo root

```bash
cd /path/to/your-existing-repo
# confirm your usual check is green, e.g.:
#   npm test
#   cargo test
#   pnpm lint && pnpm test
```

## 2. `mugen init` (sandbox off)

```bash
mugen init
```

| Prompt | Choice |
|--------|--------|
| Agent | `opencode` |
| Flow | match how you want phases implemented (`tengu` / `oni`) |
| Sandbox | **No** |

If `.mugen/` already exists from an older layout, see USAGE migration notes
(project home vs `run/`). Prefer re-running init for config only when the effort
is already live — it will not wipe skill markdown.

## 3. Gate = your existing bar

Write `.mugen/gate.sh` so exit 0 means “phase verified” using **your** scripts:

```bash
cat > .mugen/gate.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
# Example — replace with what CI already runs:
npm test
# or: cargo test
# or: ./scripts/ci.sh
EOF
bash .mugen/gate.sh
```

Do not replace a working CI script with a weaker gate. The durable gate is the
source of truth; `/junji plan` will mirror it into CONTEXT when the gate already exists.

## 4. Begin (or continue)

Fresh effort:

```text
/junji begin
```

Then `plan` / `refine` as usual ([GUIDE](../../skills/junji/GUIDE.md)).

If you already have a live `.mugen/run/` working folder, skip begin and run doctor.

## 5. Doctor, then yokai

```bash
mugen doctor --probe
yokai --once          # safer first pass on a brownfield tree
# yokai --guarded     # halt at 🔒 gated phases
```

## What stays yours

| Keep | Leave to mugen/junji |
|------|----------------------|
| App source, package manifests, CI | `.mugen/run/` scaffolding |
| Real test/lint commands | Wiring them into `.mugen/gate.sh` |
| Existing branches / PRs | Phase commits yokai expects after each phase |

`consolidate` later removes **only** `.mugen/run/` — gate and sandbox config remain.

## Next

- [Mental model](mental-model.md) — durable vs volatile
- [Cheatsheet](cheatsheet.md)
- Sandbox → [Apple](apple-sandbox.md) / [Docker sbx](docker-sbx.md)

## Troubleshooting

| Symptom | Fix |
|---------|-----|
| gate red though CI is green | gate must run the **same** commands from repo root; check cwd and env |
| dirty tree after a phase | contract requires a clean tree; see repair / USAGE recovery |
| accidental sandbox on | set `enabled: false` in `.mugen/sandbox.yml` or `yokai --host` |
| `opencode not found` | that error is an **in-sandbox** preflight; on host, install the CLI on PATH |
