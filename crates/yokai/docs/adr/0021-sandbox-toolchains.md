# 0021 — Sandbox toolchains (stacked kits + pinned versions)

Status: accepted — extends [0020](0020-docker-sandbox-run-mode.md). Glossary: **Toolchain**,
**Toolchain kit**, **Sandbox setup script** in [`CONTEXT.md`](../../CONTEXT.md).

## Decision

Projects declare in-VM language runtimes under `sandbox.tools` as always-pinned `@` strings
(e.g. `rust@stable`, `node@22`). The sandbox launcher stacks one **toolchain kit** per catalog
id beside the **agent kit** on `sbx create`, and on later launches **ensures** missing kits
(`sbx kit add`) then applies version **pins** (marker = `id@version`). Optional
`.mugen/sandbox-setup.sh` runs once per sandbox after pins. Kits are never auto-removed.
`mugen init` multiselects catalog ids when sandbox is enabled (defaults fill LTS/stable pins).
`mugen doctor --probe` verifies declared pins inside the VM.

v1 catalog: `rust` (default `stable`) and `node` (default current Node LTS major). Agent kits stay
language-agnostic. Toolchain kits are Docker Sandbox **`kind: mixin`** (stack onto the agent
**`kind: sandbox`** kit); they must not declare their own `sandbox.image`.

## Why

Gate and agent run co-located (ADR-0020); gate tools must exist in-VM. Baking runtimes into every
agent kit bloats non-matching projects. Stacked toolchain kits match Docker Sandboxes’ multi-kit
model, keep network allowlists next to install, and leave an escape hatch for anything outside the
catalog.

## Considered options

- **Launcher curl|bash recipes only** — rejected: reinvent kit install + network policy.
- **Infer tools from the tree** — deferred: wrong guesses annoy; explicit config is clearer.
- **Create-time tools only** — rejected: adding `rust` later would require a manual recreate.
- **Versionless tools list** — rejected: always-pin keeps environments reproducible; defaults keep init simple.
