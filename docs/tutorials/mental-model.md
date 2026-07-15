# Sandbox & project home — the map

How the pieces fit. For install and flags, see [USAGE](../USAGE.md). For commands,
see the [cheatsheet](cheatsheet.md).

## Two layers under `.mugen/`

```
.mugen/                         ← project home (durable; survives consolidate)
├── gate.sh                     ← verification bar as an executable
├── sandbox.yml                 ← isolation declaration (when used)
├── Dockerfile.sandbox?         ← recipe for the repo-owned OCI image
├── sandbox-setup.sh?           ← optional once-per-sandbox escape hatch
└── run/                        ← working folder (volatile; consolidate removes this)
    ├── config.yml              ← driver prefs (agent, flow, …) — no sandbox: block
    ├── CONTEXT.md, PLAN.md, WORKLOG.md, phases/, …
    └── ledger.jsonl, …
```

| Layer | Lives | Survives `consolidate`? |
|-------|--------|-------------------------|
| **Project home** | `.mugen/` root | Yes — gate, sandbox config, Dockerfile |
| **Working folder** | `.mugen/run/` | No — `git rm -r .mugen/run/` only |

One junji effort per repo. Framework decision:
[ADR-0004](../adr/0004-project-home-and-run-working-folder.md).

## Who owns what

```mermaid
flowchart LR
  repo[Repository]
  image[OCI image]
  launcher[yokai launcher]
  vm[Named sandbox VM]
  inner[Inner yokai]

  repo -->|"Dockerfile.sandbox"| image
  launcher -->|"ensure from image:"| vm
  launcher -->|"copy Linux harness"| vm
  vm --> inner
```

- The **repository** owns the OCI image: coding agent + gate tools baked in
  (`.mugen/Dockerfile.sandbox`). There is no framework image catalog.
- **mugen / yokai** own only the launcher: create/reconnect a named sandbox from
  `image:`, copy Linux `yokai`/`mugen` binaries in, optionally run `sandbox-setup.sh`
  once, exec the inner supervisor.

Driver ADRs: [0027](../../crates/yokai/docs/adr/0027-repo-owned-sandbox-image.md),
[0028](../../crates/yokai/docs/adr/0028-sandbox-dockerfile-scaffold.md).

## Dockerfile.sandbox vs sandbox-setup.sh

| Path | Role |
|------|------|
| **Dockerfile.sandbox** | **Primary.** Bake agent CLI + tools into the image. Init scaffolds write-if-absent when sandbox is on. |
| **sandbox-setup.sh** | **Escape hatch.** Runs once per named sandbox for extras the image does not cover — not how you install the agent. |

Stock bases without an agent (`node:22-bookworm`, …) fail inner preflight
(`opencode not found`). Build the Dockerfile, set `image:` to that tag, then run.

After **rebuilding the image** or changing the agent, **recreate** the named sandbox
(`container rm` / `sbx rm`) so the VM picks up the new layers.

## Backends

| Backend | Tooling | Build image with | Auth for opencode |
|---------|---------|------------------|-------------------|
| **Host** (`enabled: false`) | none | n/a | Host: `opencode` → `/connect` |
| **apple** | [Apple Container](https://github.com/apple/container) | `container build …` | **In-VM** once |
| **docker** | Docker Desktop + `sbx` | `docker build …` (daemon running) | Host secrets / `sbx secret` |

Tutorials: [Apple](apple-sandbox.md), [Docker sbx](docker-sbx.md). Escape hatch:
`yokai --host` runs the supervisor on the host even when sandbox is enabled.

## Gate vs worklog

- **gate.sh** — machine verdict: exit 0 ⇒ phase verified. Durable at `.mugen/gate.sh`.
- **WORKLOG.md** — human/agent phase list under `.mugen/run/`. Yokai never trusts
  the agent’s self-report; it re-checks the contract on disk.

## Typical paths

1. **Host-first project** — [greenfield Node](greenfield-node.md) / [Rust](greenfield-rust.md) / [existing](existing-project.md): init with sandbox off → begin → yokai on the host.
2. **Then isolate** — re-init or edit `sandbox.yml`, scaffold/build Dockerfile, recreate sandbox, re-auth if Apple.
3. **Doctor** — `mugen doctor --probe` before burning a long run.
