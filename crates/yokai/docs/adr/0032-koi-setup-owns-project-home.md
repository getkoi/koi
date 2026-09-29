# 0032 — `koi setup` owns the durable project home; `init` is volatile-only

Status: superseded by [ADR-0053](0053-owned-onboarding-and-reviewed-gate.md).

Historical decision below; current ownership and commands are in ADR-0053.

## Decision

Split the setup CLI along the framework's durability boundary (framework ADR-0004):

- **`koi setup`** owns every durable project-home write — `.koi/sensors/`
  scaffolding (folder + README pointer only, **never** an executable sensor),
  `.koi/sandbox.yml`, the write-if-absent `.koi/Dockerfile.sandbox`, and the
  managed repo-root `.gitignore` block. Once per repo; never initiates a run.
- **`koi init`** is re-scoped to the volatile working folder only —
  `.koi/run/config.yml`, `tengu.yml`, and the `CONTEXT.md` stub. It loses its
  Sandbox/Backend/Image wizard steps. It still *ensures* the `.gitignore` block
  (same idempotent marker) as a safety net for init-only repos.

The two stay runtime-independent: `init` on a repo with no project home works
(sandbox defaults off — `load_sandbox` tolerates absence) and prints a
`koi setup` hint; docs teach **setup once per repo → init per effort**.
Interactive setup reuses the ADR-0030 step strip as a second flow
(Sandbox → Backend → Image → Confirm) and never spawns a model fetch.
`sandbox-setup.sh` remains an unscaffolded escape hatch, mentioned in the report.

## Context

`init` mixed the two folders of ADR-0004: nominally a per-effort config wizard, it
also wrote the durable `sandbox.yml`/`Dockerfile.sandbox` as side effects — while
the durable sensors bar (ADR-0005) had no CLI owner at all, appearing implicitly
via `/junji plan` or the yokai skill. Long-lasting, cross-run setup deserved a
single explicit owner that does not start anything.

## Why

- **One owner per ADR-0004 folder.** Durable home ↔ `setup`; volatile run prefs ↔
  `init`. Reconfiguring an effort no longer rewrites isolation declarations.
- **The sensors gap closes without faking the bar.** `setup` scaffolds the folder
  and points at the authors (yokai skill, `/junji plan`); a generated always-pass
  sensor would defeat the fail-closed gate (ADR-0029), so it never writes `*.sh`.
- **No hidden coupling.** Setup's only cross-folder read is informational: the
  Dockerfile recipe is agent-aware, so it soft-reads `config.yml`'s agent
  (flag-overridable, defaults `claude`).

## CLI surface (amends ADR-0015)

| Command | Role |
|---------|------|
| `koi setup` | Scaffold the durable project home (`.koi/`: sensors/, sandbox.yml, Dockerfile) |
| `koi init` | Write the volatile run prefs (`.koi/run/`: config.yml, tengu.yml, stub) |
| `koi doctor [--probe]` | Preflight |
| `yokai` | Run (allow gated) |

## Consequences

- Fresh repos get no `sandbox.yml` from `init`; `yokai`/`doctor` default sandbox
  off when the file is absent (already pinned by config tests).
- Preflight pointers change: missing sensors / Dockerfile point at `koi setup`;
  missing working folder / config still point at `koi init`.
- The `.gitignore` marker line stays byte-identical across both commands and
  releases — it is the idempotency key for repos initialized by older versions.
- Docs teach the four-command story: `koi setup` → `koi init` → `/junji begin`
  → `yokai`.
