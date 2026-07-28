# 0026 — Apple sandbox VM memory and CPU sizing

Status: accepted — amends [0024](0024-apple-container-sandbox-backend.md). Builds on
[0025](0025-bounded-tui-stream-memory.md) (TUI stream bounds are necessary but not sufficient
inside a 1 GiB guest).

## Decision

When creating an Apple Container sandbox, yokai passes `--memory` and `--cpus` explicitly.
Defaults are **8g** RAM and **4** CPUs (`memory` / `cpus` flat fields in `.koi/sandbox.yml`
override). Docker Sandboxes ignore these fields. Existing containers keep the limits they
were created with; if reconnect finds an undersized VM, the launcher **warns** and prints
recreate commands — it does not auto-delete (in-VM auth would be lost).

## Why

- Apple Container's CLI default is **1 GiB** per container VM. A long run stacks inner yokai,
  the TUI, a Node/npx agent, and gate work — that ceiling causes progressive reclaim/swap that
  feels like throttling.
- Limits are fixed at `container run` time; raising defaults only helps **new** sandboxes,
  so a recreate hint is required for upgrades from the 1 GiB MVP.
- Apple's Virtualization stack does not reliably return freed guest pages to macOS; restarting
  or recreating a memory-heavy container remains the documented escape hatch — USAGE calls
  that out separately from the create-time size bump.
