# Phase 00 — Scaffold crates/komori + glossary

Status: see this phase's heading in `BACKLOG.md` (source of truth; do not mirror tags here).

> **How-to contract** for one slice — not an essay, not a tutorial. Write it in step 3 of `next`
> (skip if the file already exists), or during `iterate` before `next`/yokai runs. Fill **Outcome** in
> `next` step 6. When the driver runs Plan → Build → Seal, this plan is the **spec** the self-correction
> loop converges against (Plan is skipped when this file is already on disk). **Explicitly out** is the
> scope guard.

## Outcome

`crates/komori` is a workspace member (bin+lib, edition 2021, `tori` path dep only, `clap`+`anyhow`). Stub CLI is `name`/`version`/`about` only — no PR arg, no flags. Glossary at `crates/komori/CONTEXT.md` ports every Language term from `.koi/run/CONTEXT.md` and keeps the ban on yokai/junji **phase** / **gate** / **contract** / **Build**. ADR-0001 is accepted: own crate, not `yokai komori`, not a junji verb; `--inherit-koi` copies `agent`/`model`/`effort` only (flag is P4). `CONTEXT-MAP.md` has the context row, komori↔tori relationship, and `docs/adr/` path. `install.sh` installs komori beside koi/yokai. AGENTS.md and README repo-layout name the crate. Clippy `needless_match` on `crates/yokai/src/sandbox.rs` `host_linux_arch` is now `std::env::consts::ARCH`; no other yokai src. `cargo build -p komori` exits 0. Full bar green: `10-fmt.sh`, `20-clippy.sh`, `30-test.sh`. yokai ADR-0005 / ADR-0039 membership sentences left stale on purpose.

## Goal & scope

**In scope:** Stand up the `komori` workspace crate as identity only — it compiles, it is named in the
repo maps, and its glossary + first ADR exist so later phases have a home. Also the workspace
clippy one-liner on HEAD `host_linux_arch` (identity match) so the bar can go green.

- Workspace member `crates/komori` in root `Cargo.toml` (`members` is an explicit list, not a glob).
- Bin + lib crate (`src/lib.rs` + `src/main.rs`), edition 2021, version `0.1.0`, MIT — same
  package shape as `crates/yokai/Cargo.toml`. Workspace-crate dep is `tori` only (path
  `../tori`). Host crates: `clap` (derive) + `anyhow`, matching yokai/koi. Stub CLI is
  `name` / `version` / `about` only — no positional PR, no flags.
- `crates/komori/CONTEXT.md`: glossary only. Port every term under `.koi/run/CONTEXT.md › Language`
  (komori, Watch, Inbox, Thread, Turn, Host, Dispatch, Publish, Replied, Parked, Quiet, Halted,
  Autonomous, Guarded, Check, Worktree, Invoking checkout, tori/Connector). Keep each `_Avoid_`.
  Keep the ban: do not use yokai/junji **phase**, **gate**, **contract**, or **Build**. Shape the
  header like `crates/yokai/CONTEXT.md` (what this is + map pointer). No implementation spec, no
  rationale.
- `crates/komori/docs/adr/0001-own-crate-tori-only.md`: crate-boundary decision. Follow
  `.koi/run/CONTEXT.md › Deliverable spec model` sections in order: Status · Decision · Context ·
  Why · Considered options · Consequences. Decision fact: own workspace member (bin+lib), depends
  on `tori` only, not `yokai komori`, not a junji verb; `--inherit-koi` copies `agent` / `model` /
  `effort` from `.koi/run/config.yml` and nothing else (flag lands in P4; the lock is recorded
  here). Filename `NNNN-<slug>.md`, never `SPECIFICATION.md`.
- `CONTEXT-MAP.md` row for the komori context (glossary link) + Decision-records bullet for
  `crates/komori/docs/adr/`. One Relationships line: komori reaches agents through tori, one
  **turn** at a time; it is not the driver and not a method.
- `install.sh`: `cargo install --path …/crates/komori --force` beside koi and yokai; include
  `komori` in the PATH probe and the `/usr/local/bin` copy note. Header comment names three CLIs.
- Orientation index (one line each): `AGENTS.md › Where things live` crate bullet;
  `README.md › Repo layout` crate bullet. Not the README "What ships" table.

**Explicitly out:**

- Inbox identity, persist path/lock, thread states, GraphQL fixtures (P1).
- Checkout, worktree under `~/.koi/komori/worktrees/`, foreign-worktree fail, git lock, draft-PR
  preflight (P2).
- Host verify, ff-push, remote OID, host reply, mocked `gh` (P3).
- `crates/komori/prompts/`, fenced comment body, `--inherit-koi` flag implementation, bot
  allowlist, `TurnRequest` dispatch (P4). A `tori` path dep with no call sites is enough.
- Headless Watch loop, `--check` / sensors fallback, cost/attempt caps, `komori.yml` (P5).
- `--guarded` approvals (P6).
- TUI / watch cockpit. `.koi/run/DESIGN.md` is binding for human-facing chrome; this phase
  ships none. Clap `--help` is the stub, not the cockpit.
- Full clap surface: PR number, `--agent`, `--model`, `--effort`, `--permission`, `--headless`,
  `--guarded`, `--max-cost`, `--max-attempts`, `--check`, `--allow-bot`, `--inherit-koi`, `--theme`.
- Types or modules added to `crates/yokai` or `crates/tori`. Exception: clippy `needless_match`
  one-liner in `crates/yokai/src/sandbox.rs` `host_linux_arch` only (replace the identity
  `match std::env::consts::ARCH { "aarch64" => "aarch64", "x86_64" => "x86_64", other => other }`
  with `std::env::consts::ARCH`). No other yokai/tori src.
- Rewriting yokai ADR-0005 / ADR-0039 workspace-member sentences (stale "tori, yokai, koi" stays;
  komori 0001 is the new membership fact).
- `scripts/build-linux-artifacts.sh` / sandbox ELF copies (sandbox is a v1 non-goal). The
  `host_linux_arch` one-liner is not ELF work.
- Site MDX, README "What ships" table, product marketing.
- Junji babysit verb; yokai subcommand; implicit `.koi` config.
- Live `gh`, conversation-tab comments, CI/rebase/merge/auto-resolve, parallel turns, extra
  worktrees, daemon/launchd/systemd, configurable prompt templates.
- Claiming a thread was "fixed"; auto-resolve; force-push.

## Port from / change

- Root `Cargo.toml` L1–5 — explicit `members`; add `"crates/komori"`.
- `crates/yokai/Cargo.toml` L1–26 — bin+lib + `tori = { path = "../tori" }` + clap/anyhow.
- `crates/yokai/src/sandbox.rs` L88–95 — `host_linux_arch` identity match; apply clippy
  `needless_match` one-liner only (`std::env::consts::ARCH`). No other lines in that file.
- `crates/yokai/CONTEXT.md` L1–13 — glossary header / map pointer shape (not yokai terms).
- `.koi/run/CONTEXT.md` L15–87 — binding Language to copy; L91, L107 — crate + docs-home locks;
  L157–168 — ADR section outline and `0001-` filename.
- `CONTEXT-MAP.md` L10–28 (Contexts), L37–51 (Relationships), L63–76 (Decision records).
- `install.sh` L1–11 (header), L24–27 (`cargo install`), L49–62 (PATH probe), L83–85 (copy note).
- `AGENTS.md` L26–30 — crate list.
- `README.md` L99–106 — Repo layout (not L14–22 What ships).
- Exemplar ADR outline: `crates/yokai/docs/adr/0005-workspace-split-extract-acp-connector.md`
  (Status / Decision / Context / Why / Considered options / Consequences). Membership history:
  `crates/yokai/docs/adr/0039-yokai-owns-build-and-recovery.md` L6 — do not edit.

## Approach

1. Read the Port-from files above. Do not open yokai/tori `src/` except `Cargo.toml` and
   `crates/yokai/src/sandbox.rs` `host_linux_arch` (clippy one-liner only).
2. Add `"crates/komori"` to workspace `members`.
3. Write `crates/komori/Cargo.toml`: package `komori`, bin+lib paths, `tori` path dep, `clap`
   (`derive`) + `anyhow`. No yokai dep. No tokio yet.
4. Write `crates/komori/src/lib.rs` (crate docs only) and `src/main.rs`: clap `Parser` with
   `name = "komori"`, `version`, `about` that uses glossary words (watch / threads / turn — never
   phase / gate / babysit). `main` parses and returns `Ok(())`.
5. Write `crates/komori/CONTEXT.md` from the Language list. Point at `CONTEXT-MAP.md`. No
   Locked-decisions dump (those live in ADRs as they land).
6. Write `crates/komori/docs/adr/0001-own-crate-tori-only.md` with the six deliverable-spec
   sections. Considered options to name: yokai subcommand; `/junji babysit`; depend on yokai.
7. Add the CONTEXT-MAP context row, relationships line, and `crates/komori/docs/adr/` decision-records
   bullet. Add the AGENTS.md and README repo-layout bullets.
8. Patch `install.sh` install + PATH + copy-note only. Leave `scripts/build-linux-artifacts.sh`.
9. In `crates/yokai/src/sandbox.rs` `host_linux_arch`, replace the identity match with
   `std::env::consts::ARCH` (clippy `needless_match`). Touch no other yokai src.
10. Prove the slice: `cargo build -p komori` succeeds; `CONTEXT-MAP.md` links
   `crates/komori/CONTEXT.md`; `install.sh` contains `crates/komori`. Then the full bar.

## Risks & mitigations

- **Unused `tori` dep trips clippy** → workspace does not enable `unused_crate_dependencies`;
  leave the path dep with no call site. Do not re-export `TurnRequest` (that is P4).
- **Workspace clippy fails on HEAD `host_linux_arch` identity match** → apply clippy's one-liner
  in `sandbox.rs` only; that line is in scope. Do not allow the lint; do not rewrite sandbox
  artifact paths.
- **Glossary leaks yokai words** → copy `_Avoid_` lines; grep the new crate docs for
  `phase` / `gate` / `contract` / `Build` / `babysit` before sealing.
- **Scaffold grows into CLI** → stub has no flags; park every flag on Explicitly out.
- **install.sh pulls komori into sandbox artifacts** → edit only the three host-install sites;
  sandbox stays yokai/koi.

## Tests & parity gate

No new fixtures. Passing means:

- `bash .koi/sensors/10-fmt.sh` — `cargo fmt --all -- --check`
- `bash .koi/sensors/20-clippy.sh` — `cargo clippy --all-targets -- -D warnings`
- `bash .koi/sensors/30-test.sh` — `cargo test` (workspace; komori may have zero tests)

Plus the slice checks: `cargo build -p komori` exits 0; map row exists; `install.sh` installs
`crates/komori`. `20-clippy.sh` green includes the `host_linux_arch` one-liner.

## Acceptance checklist

- [x] `Cargo.toml` members includes `crates/komori`; crate is bin+lib; `cargo build -p komori` exits 0.
- [x] `crates/komori/CONTEXT.md` has the locked Language terms; `docs/adr/0001-own-crate-tori-only.md`
      uses the six-section outline.
- [x] `CONTEXT-MAP.md` has a komori row + adr path; `install.sh` installs komori; AGENTS.md and
      README repo-layout name the crate.
- [x] `host_linux_arch` is clippy's one-liner (`std::env::consts::ARCH`); no other yokai src edits.
- [x] Full verification bar exits 0 (language gates + repo gates).
- [x] Backlog compacted (this phase `[done]`; carry-forward updated); committed per standing overrides.
