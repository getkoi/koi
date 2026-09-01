# Backlog

**Reference — position.** Next action, phase list, carry-forward. Compacted as phases complete.

**Next action:** `/junji next`

See `.koi/run/CONTEXT.md` (facts / bar), `.koi/run/PLAN.md` (why), and `.koi/run/METHOD.md` (the
"do the next task" protocol).

Status tags (exactly one per heading): `[todo]` `[planning]` `[building]` `[sealing]` `[done]`.
Exactly one strategy tag after optional `[gated]` and before status: `[plain]` or `[swarm]` (`refine`
and `iterate` always name it). Optional `[gated]` prefix for a phase that must not auto-run (destructive,
irreversible, or needs a human decision).

## Carry-forward decisions

- Standing overrides: branch `feat/komori`; commit locally, never push.
- Crate: `crates/komori` is a workspace member (explicit `members` list in root `Cargo.toml`). Bin+lib, edition 2021, version `0.1.0`, MIT. Workspace-crate dep is `tori` only (`path = "../tori"`). Host crates: `clap` (derive) + `anyhow`. Stub CLI is `name` / `version` / `about` only — no positional PR, no flags.
- ADR-0001 (`crates/komori/docs/adr/0001-own-crate-tori-only.md`) is accepted: own crate, not `yokai komori`, not a junji verb. `--inherit-koi` copies `agent` / `model` / `effort` from `.koi/run/config.yml` and nothing else (flag lands in P4). Do not rewrite yokai ADR-0005 / ADR-0039 membership sentences (stale "tori, yokai, koi" stays).
- Glossary lives in `crates/komori/CONTEXT.md`. Do not use yokai/junji **phase**, **gate**, **contract**, or **Build**. `tori` path dep has no call sites yet (P4). Workspace does not enable `unused_crate_dependencies`.
- `host_linux_arch` in `crates/yokai/src/sandbox.rs` is `std::env::consts::ARCH` (clippy `needless_match`). No other yokai/tori src in P0. Do not add komori types to those crates beyond later `TurnRequest` use.
- `install.sh` installs `crates/komori` beside koi and yokai (PATH probe + `/usr/local/bin` copy note). Sandbox ELF scripts untouched. `.gitignore` ignores `.koi/` (HEAD `1941ae0`).

## Tasks

### [plain] [done] P0 - Scaffold crates/komori + glossary
Workspace member `crates/komori` (bin+lib, tori-only) with glossary, ADR-0001, map/install/orientation rows. Clippy one-liner on yokai `host_linux_arch`. Bar green.

### [plain] [todo] P1 - Inbox identity, persist, thread states
depends_on: P0. Unresolved+unseen `reviewThreads`, watch file under git-common-dir, wake/park/quiet/replied/halted. Fixture GraphQL JSON — no live `gh`, no agent. Read issue #51 inbox rules; persist path lock. Gate: unit tests for identity + persist roundtrip.

### [plain] [todo] P2 - Checkout, worktree, lock, preflight
depends_on: P0. In-place if invoking checkout has the PR branch; else `~/.koi/komori/worktrees/<repo>-komori-worktree…`; fail if another worktree holds the branch; draft PRs allowed; lock. Read `crates/yokai/src/preflight.rs`, `crates/yokai/src/vcs.rs`. Gate: temp-repo tests for in-place / add / foreign-worktree fail.

### [plain] [todo] P3 - Host verify + publish
depends_on: P1, P2. Clean tree, HEAD moved, check, ff-push, remote OID, host posts drafted reply. Never auto-resolve. No tori turn yet — reply text is an argument. Read #51 host contract; yokai `vcs.rs`. Gate: git-fixture tests; mocked `gh` reply; no resolve mutation.

### [plain] [todo] P4 - Dispatch one turn
depends_on: P1. `crates/komori/prompts/`, fenced comment, forbid `gh`/resolve, `--inherit-koi`, bot allowlist. Fresh `TurnRequest` via tori. Read `crates/tori/src/lib.rs`, `crates/yokai/prompts/`. Gate: prompt-assembly tests; inherit copies only agent/model/effort.

### [plain] [todo] P5 - Headless supervisor loop
depends_on: P2, P3, P4. Watch → dispatch → verify → publish. `--headless`, `--check` / sensors fallback, cost/attempt caps, `komori.yml`, flags first. Quiet does not exit. Gate: loop tests — same body not re-dispatched; park on red check; quiet-with-parked stays watching.

### [plain] [todo] P6 - Guarded dispatch + publish
depends_on: P5. `--guarded`: approve before dispatch and before publish (push+reply one stop). Headless reads stdin or fails closed if no TTY. Gate: tests that skip publish on deny; autonomous path unchanged.

### [plain] [todo] P7 - Watch cockpit TUI
depends_on: P5, P6. Yokai cousin per `.koi/run/DESIGN.md`: header · gauge · inbox · stream · footer. No kitsune/rail/backlog. Keys `[q]` `[x]` `[r]` `[p]` `[t]`. Read `crates/yokai/src/tui.rs` (shape only), DESIGN.md. Gate: crate tests + bar; TUI is a `SupervisorEvent` view.

