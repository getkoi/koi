# 0031 — Tengu is the only implementation path

Status: accepted

Yokai runs every phase through **tengu** as Plan → Build → Seal. There is no alternate
implementation harness or flow selector. **Act** is Plan / Build / Seal.

Cheap or judge-less runs are tengu knobs (`tengu.yml`: `judge`, `max_iters`), not a second harness.
Audit JSONL records acts (Plan / Build / Seal), not a harness selector.

The harness family is **tengu + amabie**.
