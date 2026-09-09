<p align="center">
  <img src="site/public/koi-brand.png" alt="koi" width="160" />
</p>

# koi

**koi** is the project: a framework for driving long, multi-session engineering projects across
disposable context windows.

**Thesis:** the filesystem is durable memory; the context window is a disposable cache. A big effort
becomes an ordered list of small, independently-verifiable **phases**. Each phase is verified **on
disk**: a passing **gate** plus a real commit, never trusted from the agent's self-report.

## What ships

| Piece | Role |
|-------|------|
| **junji** | Method skill — ten verbs; teaches an agent to run a phased effort from `.koi/run/` |
| **yokai skill** | Helper skill — wire `.koi/sensors/` and related project-home setup; not a second method |
| **koi** (CLI) | Setup — `koi setup` scaffolds the durable project home (`.koi/`: sensors, sandbox); `koi init` writes run prefs under `.koi/run/`; `koi doctor` preflights |
| **yokai** (driver) | Fail-fast supervisor — runs phases through a coding agent (Plan → Build → Seal, optional recovery); verifies the on-disk **contract** after each |
| **tori** | Shared ACP connector port used by yokai |
| **orihon** | Independent local-first rich artifact CLI + explicit helper skill — constrained MDX, human review, durable JSONL feedback |

Human docs live in the [reading room](https://koi.deno.dev/docs/start-here) (MDX under
`site/src/content/docs/`). Driver mechanics, sandbox, and config detail are there, not
in this README.

## On-disk contract

```
.koi/                         project home — survives consolidate
  sensors/*.sh                  atomic checks; aggregate exit 0 ⇒ gate green
  sandbox.yml                   optional isolation (durable)
  orihon/artifacts/drafts/      optional local rich-artifact workspace
  run/                          working folder — consolidate removes only this
    config.yml                  driver prefs (agent, model, recovery, …)
    CONTEXT.md · PLAN.md · METHOD.md · BACKLOG.md · phases/
    FEEDBACK.md                 Build loop findings (when non-converged)
```

**Project home** (`.koi/`) holds the verification bar and sandbox declaration.
**Working folder** (`.koi/run/`) holds plans, the backlog, and volatile driver scaffolding.
The junji skill owns the markdown convention; the **yokai driver** owns `config.yml`, the ledger,
and artifacts like `FEEDBACK.md`.

## Two paths

**Manual junji**: you (or your agent) drive verbs in chat: `begin → (research*|design*) → plan → refine`,
then loop `next` until every phase is `[done]`, optionally `/junji iterate` (then `next` again), then
`consolidate`. Install the method:
`npx skills add getkoi/koi`. Guide:
[docs/junji/guide](https://koi.deno.dev/docs/junji/guide).

**Autonomous yokai**: after planning, the **yokai driver** loops phases unattended: Plan → Build →
Seal per phase, contract check, optional recovery. Same gate, same commits.
Setup and run:
[docs/yokai](https://koi.deno.dev/docs/yokai).

**Explicit Orihon**: when a dense decision, review, or explanation needs a calmer reading surface,
invoke `/orihon <archetype>`. The independent `orihon` CLI validates constrained MDX, opens a
loopback-only reader, and records deliberately submitted feedback beside the artifact. It is not a
junji verb or yokai feature. Guide: [docs/orihon](https://koi.deno.dev/docs/orihon).

## Quick start

```bash
./install.sh
koi setup                # once per repo → .koi/ (sensors/, sandbox.yml)
koi init                 # per effort   → .koi/run/config.yml
# in your coding agent:
/junji begin
/junji plan
/junji refine
koi doctor --probe
yokai                      # defaults: working folder ./.koi/run, repo .
```

Full walkthrough: [docs/start-here/quickstart](https://koi.deno.dev/docs/start-here/quickstart).

## Verification vocabulary

| Term | Meaning |
|------|---------|
| **Sensor** | One `*.sh` under `.koi/sensors/` — exit 0 ⇒ pass |
| **Gate** | Aggregate verdict — green iff every sensor passes (fail-fast by filename order) |
| **Contract** | After a phase: marked `[done]` in `BACKLOG.md`, new commit, gate green, clean tree |
| **Gated phase** | `[gated]` prefix — needs human pre-authorization unless you run bare `yokai` (default pre-authorizes) |

Sensor recipes and wiring: [docs/sensors](https://koi.deno.dev/docs/sensors) ·
[cheatsheet](https://koi.deno.dev/docs/reference/cheatsheet).

## Docs (reading room)

| Topic | URL |
|-------|-----|
| Start here | https://koi.deno.dev/docs/start-here |
| Quickstart | https://koi.deno.dev/docs/start-here/quickstart |
| junji method | https://koi.deno.dev/docs/junji/guide |
| yokai driver | https://koi.deno.dev/docs/yokai |
| Build loop | https://koi.deno.dev/docs/yokai/build |
| Recovery | https://koi.deno.dev/docs/yokai/recovery |
| Sensors | https://koi.deno.dev/docs/sensors |
| Sandbox | https://koi.deno.dev/docs/sandbox/overview |
| Orihon artifacts | https://koi.deno.dev/docs/orihon |

## Repo layout

- `skills/junji/`: junji method skill (`skills/yokai/` and `skills/orihon/` are helpers)
- `crates/koi/`: setup CLI (`init`, `doctor`)
- `crates/yokai/`: driver binary (Build loop + recovery), glossary, ADRs
- `crates/tori/`: ACP connector port
- `crates/orihon/`: local artifact CLI/library + embedded React reader
- `site/`: marketing site + docs MDX (product brand **koi**)
- `docs/adr/`: system-wide ADRs (`.koi/` convention)

Terminology entry point: [`CONTEXT-MAP.md`](./CONTEXT-MAP.md).

## Build and test

```bash
cargo build
cargo test
cargo fmt --all
cargo clippy --all-targets -- -D warnings
```

`./install.sh` release-builds `koi`, `yokai`, and `orihon` into `~/.cargo/bin`.
Orihon source builds require Node.js >=20.19 and the pinned pnpm package manager; the installed
binary embeds its reader and needs neither at runtime.

Site (Astro, Deno Deploy): `cd site && deno task dev` / `deno task build`.

Orihon reader: `cd crates/orihon/reader && pnpm test && pnpm run typecheck &&
pnpm run test:e2e`. Playwright baselines cover the complete catalog in all four Koi hours.
