# Phase 01 — Companion fix: dirty check + init `.gitignore`

Status: ✅ done (2026-06-28)

> A phase plan is a **contract**, not prose. Write it in step 3 of `next`, before touching code. Fill
> **Outcome** in step 6, on completion.

## Outcome

Shipped the standalone bug fix the recovery work rides with. **(1) Dirty-check:** generalized
`ledger_rel_to_repo` → `working_folder_rel_to_repo` and added a pure `is_driver_audit_log(path,
working_folder_rel) -> bool` (a `.jsonl` *directly* inside the working folder); the `step_once` dirty filter
now excludes **all** driver-owned `.junji/*.jsonl` — both `ledger.jsonl` and the `sessions.jsonl` that the old
ledger-only check missed (the literal cause of the motivating halt). A nested or non-`.jsonl` path still
counts as dirty, so a genuinely uncommitted deliverable still halts. **(2) `.gitignore`:** `junji init` now
calls `ensure_gitignore(&opts.repo)`, appending a marker-guarded block (`.cursor/`, `.DS_Store`) to the
repo-root `.gitignore` — non-destructive (preserves an existing file) and idempotent (a reconfigure re-run is
a no-op via the marker). The driver's own `.junji/*.jsonl` are deliberately *not* gitignored, so they stay
tracked for `consolidate`'s `git rm -r .junji/`. **(3)** The P0-deferred **green-advance `step_once`
integration test** now lands: a `FakeConnector` that commits its deliverable drives `step_once` to `Advanced`
even though the driver then writes `sessions.jsonl` + `ledger.jsonl`. **Gate green:** fmt + clippy (`-D
warnings`) + `cargo test --workspace` exit 0 — **56 junji tests** (was 52: +1 pure predicate, +1 green-advance
integration, +2 gitignore init).

One fix beyond the plan: the init `opts()` test helper defaulted `repo` to `"."`, so once `ensure_gitignore`
ran it would have written a `.gitignore` into the **real cwd** under `cargo test`; repointed it to the
per-test temp folder. (rustfmt also reflowed two new multi-line expressions — applied with `cargo fmt`.)

## Goal & scope

**In scope:** the standalone bug fix that the recovery work ships alongside — the literal cause of the
motivating halt (`HALT — phase P0 left uncommitted changes (.junji/sessions.jsonl, .cursor/, README.md)`):

1. **Dirty-check fix** (`supervisor.rs`, `vcs.rs` is read-only here): the post-phase clean-tree check must
   exclude **all** driver-owned `.junji/*.jsonl` audit logs, not just `ledger.jsonl`. Today
   `ledger_rel_to_repo` excludes exactly one file; `sessions.jsonl` (added in ADR-0009, written by
   `sessions::record` *during* `step_once`) slips through and falsely trips the dirty halt. Generalize to a
   predicate over the working folder's relative path: any `.jsonl` **directly inside** the working folder is
   the driver's own bookkeeping, never the agent's to commit.
2. **`init` writes a repo-root `.gitignore`** (`init.rs`) ignoring external coding-agent / tool droppings
   (`.cursor/`, `.DS_Store`) so they never show as untracked and trip the same check. Idempotent and
   non-destructive: append a marked junji block to an existing `.gitignore`, never clobber it; a reconfigure
   re-run must not duplicate the block.
3. **The green-advance `step_once` integration test** that P0 deferred — now unblocked. With the fix, a
   `FakeConnector` that marks ✅ + writes a deliverable + commits drives `step_once` to `Advanced` even though
   the driver then writes its own `.junji/sessions.jsonl` + `ledger.jsonl`.

**Explicitly out** (push to later phases / record as follow-ups, do not do here):
- Any recovery *behavior* — classification variants, repair/triage, `recovery:` config, `RECOVERY.md`,
  ledger marker, `Recovering` event → **P2+**. This phase changes only which paths count as dirty, plus an
  `init`-time file.
- Gitignoring the driver's own `.junji/*.jsonl` logs. They are handled by the dirty-check exclusion and are
  removed by `consolidate`'s `git rm -r .junji/`; gitignoring (untracking) them would make that `git rm`
  leave files behind. The `.gitignore` targets only *external* tool noise outside `.junji/`.
- Touching `dirty_paths` in `vcs.rs` — it correctly reports the raw porcelain set; the filtering is the
  supervisor's job (read it for reference, don't change it).
- Agent-conditional ignores (only-write-`.cursor/`-for-cursor). A static block is simpler and the dirty-check
  is the real safety net; a project may switch agents mid-stream.

## Port from / change

- **Change** `crates/junji/src/supervisor.rs`:
  - `ledger_rel_to_repo` (~527) → `working_folder_rel_to_repo` (same canonicalize-then-strip idiom, but the
    working folder, not the ledger file).
  - new pure `is_driver_audit_log(path, working_folder_rel) -> bool` — a `.jsonl` directly inside the working
    folder.
  - the dirty filter in `step_once` (~332) — filter via the predicate; update the comment.
  - `mod tests` — pure `is_driver_audit_log` cases + the green-advance `step_once` integration test (reuse the
    P0 `FakeConnector` / `setup_repo` / `git` helpers).
- **Change** `crates/junji/src/init.rs`:
  - `run` (~183) — call `ensure_gitignore(&opts.repo)` after `write_context_stub_if_absent`; report it.
  - new `ensure_gitignore(repo) -> Result<bool>` + a marked block constant.
  - `mod tests` — the `opts()` helper's `repo` must move off `"."` (it currently is the **real cwd**; writing
    a `.gitignore` there would pollute the repo) to a temp dir; add gitignore-emission + idempotence +
    preserve-existing tests.
- **Read-only references:** `crates/junji/src/vcs.rs` (`dirty_paths` — the porcelain source), `config.rs`
  (`ledger_path`/`sessions_path` are `working_folder/{ledger,sessions}.jsonl`; both direct children).

## Approach

- **`working_folder_rel_to_repo(cfg)`**: `canonicalize(repo)` + `canonicalize(working_folder)`, strip the
  prefix, forward-slash. `None` if either can't resolve or the folder is outside the repo (git won't report
  paths there). Same failure-soft shape as today's `ledger_rel_to_repo`.
- **`is_driver_audit_log(path, wf_rel)`**: pure. `false` when `wf_rel` is `None`. Else strip the `wf_rel` +
  `'/'` prefix; the remainder must contain no `'/'` (a *direct* child, so `.junji/phases/x.jsonl` is **not**
  excluded) and end with `.jsonl`. This matches the `.junji/*.jsonl` glob in the locked decision exactly, so
  it covers `ledger.jsonl` + `sessions.jsonl` and any future audit log without naming them.
- **dirty filter**: `let wf_rel = working_folder_rel_to_repo(&self.cfg);` then
  `.filter(|p| !is_driver_audit_log(p, wf_rel.as_deref()))`. Behavior for `ledger.jsonl` is unchanged; the
  only delta is that `sessions.jsonl` (and any sibling `.jsonl`) is now also excluded — strictly a relaxation
  of a check that was *over*-strict.
- **`ensure_gitignore(repo)`**: read the repo-root `.gitignore` (empty if absent); if it already contains the
  marker line, return `Ok(false)` (idempotent). Else ensure a trailing newline + blank separator, append the
  marked block (`.cursor/`, `.DS_Store`), write, return `Ok(true)`. Marker = a comment line we grep for.
- **No new deps.** Plain `std::fs`.

## Risks & mitigations

- **Tests writing `.gitignore` into the real repo** (today `opts().repo == "."`) → repoint `opts`' `repo` to
  the per-test temp dir; the new gitignore tests use their own temp repo with `working_folder = repo/.junji`.
  Verify post-run `git status` on the actual repo is clean.
- **Excluding too much** (hiding a real uncommitted deliverable) → the predicate is narrow: only a `.jsonl`
  that is a *direct* child of the working folder. A stray `.junji/WORKLOG.md` or a nested `.jsonl` still
  counts as dirty, so a genuinely-uncommitted phase still halts.
- **Clobbering a user's `.gitignore`** → never overwrite; append a marked block, and the marker makes the
  re-run idempotent.
- **`consolidate` interaction** → by *not* gitignoring `.junji/*.jsonl`, `git rm -r .junji/` still removes
  them (they stay tracked); the dirty-check exclusion is purely an in-process contract relaxation.

## Tests & parity gate

Full bar (`cargo fmt --all -- --check` · `cargo clippy --all-targets --all-features -- -D warnings` · `cargo
test --workspace`) exits 0. New tests:
- **supervisor (pure):** `is_driver_audit_log` excludes `.junji/sessions.jsonl` + `.junji/ledger.jsonl`,
  keeps `.junji/WORKLOG.md`, a nested `.junji/phases/x.jsonl`, a repo-root `src/main.rs` and bare
  `sessions.jsonl`, and excludes nothing when `wf_rel` is `None`.
- **supervisor (integration, the P0 carry-forward):** `step_once` returns `Advanced` when the fake agent
  commits its deliverable, *despite* the driver's own `sessions.jsonl`/`ledger.jsonl` writes — and
  `.junji/sessions.jsonl` exists on disk afterward (proving it was written and then excluded).
- **init:** a fresh `init` emits a repo-root `.gitignore` containing `.cursor/`; a second (reconfigure) run
  does not duplicate the block; an existing `.gitignore` keeps its entries and gains ours.

## Acceptance checklist

- [x] Dirty check excludes all `.junji/*.jsonl` (ledger **and** sessions) via a pure predicate; comment updated.
- [x] `junji init` writes/extends a repo-root `.gitignore` for tool noise; idempotent; non-destructive.
- [x] Green-advance `step_once` integration test added and passing (P0's deferred test).
- [x] `init` tests no longer write into the real cwd.
- [x] Full verification bar exits 0 (fmt + clippy + `cargo test --workspace`).
- [x] Worklog compacted (this phase `✅`; carry-forward updated); committed per standing overrides.
