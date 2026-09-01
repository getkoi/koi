# 0001 — Own workspace crate; depend on `tori` only

Status: accepted

## Decision

`komori` is its own workspace member (`crates/komori`, bin + lib). It depends on **`tori`**
only — not on `yokai`. It is not `yokai komori` and not a junji verb. `--inherit-koi` copies
`agent` / `model` / `effort` from `.koi/run/config.yml` and nothing else (the flag lands in a
later slice; the lock is recorded here).

## Context

The product already has a driver (`yokai`), a method (junji), a setup CLI (`koi`), and a shared
ACP port (`tori`). Review-thread watching is a distinct host supervisor: one fresh **turn** per
unseen thread, not a yokai run and not a method verb. Sharing the connector is the only crate
overlap with yokai.

## Why

- **A sibling crate can share `tori` without taking the driver.** yokai's supervisor, TUI, and
  working-folder loop are the wrong surface for watching review threads.
- **`tori` is the genuine port.** One turn at a time is already its unit of work. Nothing else
  in yokai is shared.
- **Config inheritance is a narrow copy.** `--inherit-koi` reads three keys from
  `.koi/run/config.yml`. Implicit `.koi` config would smuggle driver prefs into komori.

## Considered options

- **`yokai komori` subcommand** — rejected: komori is not the driver; a subcommand would bind
  its identity and flags to yokai's working-folder loop.
- **`/junji babysit` verb** — rejected: watching review threads is a host supervisor, not a
  method verb.
- **Depend on `yokai`** — rejected: would pull the supervisor, TUI, and working-folder types
  that komori does not use. The only shared crate is `tori`.

## Consequences

- Root `Cargo.toml` `members` lists `crates/komori`. The crate is bin + lib; host deps are
  `clap` + `anyhow`; the only workspace-crate dep is `tori = { path = "../tori" }`.
- Glossary and ADRs live under `crates/komori/` (`CONTEXT.md`, `docs/adr/`). `CONTEXT-MAP.md`
  has a komori row. `install.sh` installs the `komori` binary beside `koi` and `yokai`.
- `--inherit-koi` is locked to `agent` / `model` / `effort` only. Implementation is later; this
  ADR is the membership and inheritance fact.
