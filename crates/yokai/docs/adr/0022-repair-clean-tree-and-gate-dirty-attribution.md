# 0022 — Repair restores a clean tree; gate side-effects are not contract dirt

Status: accepted — extends [0010](0010-recovery-last-look-before-halt.md) and [0017](0017-amabie-recovery-harness.md).
Amended by [0045](0045-swarm-inside-build.md): paths under `swarm/` in the working folder are
driver scratch (worker output), not contract dirt.

## Decision

1. **Repair** is green-gate bookkeeping that restores a **clean tree**, not commit-only. Amabie may
   commit a left-behind deliverable, or edit `.gitignore` and `git rm --cached` regenerable noise
   (deps, build outs, caches), then commit that bookkeeping. It must not discard product source; if a
   path is ambiguous, it leaves the tree dirty and re-verify fails (`outcome: unresolved`). Ledger
   success is **`resolved`** (was `committed`).
2. **Contract dirtiness** is `dirty_after_gate ∩ dirty_before_gate` (still minus driver audit logs).
   Paths the supervisor’s own `gate::run` newly dirties are not a bookkeeping miss and must not
   trigger repair.

## Why

A green Seal with tracked Vitest/build cache under `node_modules/` was halt-looping: the post-turn
gate rewrote the cache, repair committed it, re-verify ran the gate again, and the tree stayed dirty
(`unresolved` forever). Commit-only repair treated regenerable noise as a deliverable. Measuring dirty
only *after* the gate blamed the agent for the supervisor’s verify step. Expanding `koi init`’s
stack-agnostic `.gitignore` was rejected — prevention stays in Seal / METHOD guidance.

## Consequences

- Amabie `prompts/repair.md` classifies deliverable vs regenerable noise vs ambiguous.
- Yokai snapshots dirty before every contract `gate::run` (post-turn, repair, triage re-verify).
- Junji Seal / METHOD tell agents not to commit regenerable noise.
