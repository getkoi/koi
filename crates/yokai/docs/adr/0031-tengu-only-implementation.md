# 0031 — Tengu is the only implementation path

Status: superseded by [0039](0039-yokai-owns-build-and-recovery.md)

Yokai runs every phase through **tengu** as Plan → Build → Seal. There is no alternate
implementation harness or flow selector. **Act** is Plan / Build / Seal.

Cheap or judge-less runs are tengu knobs (`tengu.yml`: `judge`, `max_iters`), not a second harness.
Audit JSONL records acts (Plan / Build / Seal), not a harness selector.

The harness family is **tengu + amabie**.
