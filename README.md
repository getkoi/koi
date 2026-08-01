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
| **junji** | Method skill — seven verbs; teaches an agent to run a phased effort from `.koi/run/` |
| **yokai skill** | Helper skill — wire `.koi/sensors/` and related project-home setup; not a second method |
| **koi** (CLI) | Setup — `koi setup` scaffolds the durable project home (`.koi/`: sensors, sandbox); `koi init` writes run prefs under `.koi/run/`; `koi doctor` preflights |
| **yokai** (driver) | Fail-fast supervisor — runs phases through a coding agent; verifies the on-disk **contract** after each |
| **tengu** | Implementation harness — Plan → Build → Seal inside every phase |
| **amabie** | Recovery harness — one bounded repair or triage turn before a halt |
| **tori** | Shared ACP connector port for yokai, tengu, and amabie |

Human docs live in the [reading room](https://koi.deno.dev/docs/start-here) (MDX under
`site/src/content/docs/`). Driver mechanics, harnesses, sandbox, and config detail are there, not
in this README.

## On-disk contract

```
.koi/                         project home — survives consolidate
  sensors/*.sh                  atomic checks; aggregate exit 0 ⇒ gate green
  sandbox.yml                   optional isolation (durable)
  run/                          working folder — consolidate removes only this
    config.yml                  driver prefs (agent, model, recovery, …)
    CONTEXT.md · PLAN.md · HOW-WE-WORK.md · WORKLOG.md · phases/
    FEEDBACK.md                 tengu Build loop findings (when non-converged)
```

**Project home** (`.koi/`) holds the verification bar and sandbox declaration.
**Working folder** (`.koi/run/`) holds plans, the worklog, and volatile driver scaffolding.
The junji skill owns the markdown convention; the **yokai driver** owns `config.yml`, the ledger,
and harness artifacts like `FEEDBACK.md`.

## Two paths

**Manual junji**: you (or your agent) drive verbs in chat: `begin → (research*) → plan → refine`,
then loop `next` until every phase is ✅, then `consolidate`. Install the method:
`npx skills add getkoi/koi`. Guide:
[docs/junji/guide](https://koi.deno.dev/docs/junji/guide).

**Autonomous yokai**: after planning, the **yokai driver** loops phases unattended: tengu
(Plan → Build → Seal) per phase, contract check, optional amabie recovery. Same gate, same commits.
Setup and run:
[docs/yokai](https://koi.deno.dev/docs/yokai).

## Quick start

```bash
brew tap getkoi/tap && brew install koi   # macOS — installs koi + yokai
# or from a clone: ./install.sh
koi setup                # once per repo → .koi/ (sensors/, sandbox.yml)
koi init                 # per effort   → .koi/run/config.yml + tengu.yml
# in your coding agent:
/junji begin
/junji plan
/junji refine
koi doctor --probe
yokai                      # defaults: working folder ./.koi/run, repo .
```

Full walkthrough: [docs/start-here/quickstart](https://koi.deno.dev/docs/start-here/quickstart).
Release process: [`RELEASE.md`](RELEASE.md).

## Verification vocabulary

| Term | Meaning |
|------|---------|
| **Sensor** | One `*.sh` under `.koi/sensors/` — exit 0 ⇒ pass |
| **Gate** | Aggregate verdict — green iff every sensor passes (fail-fast by filename order) |
| **Contract** | After a phase: marked ✅ in `WORKLOG.md`, new commit, gate green, clean tree |
| **Gated phase** | 🔒 — needs human pre-authorization unless you run bare `yokai` (default pre-authorizes) |

Sensor recipes and wiring: [docs/sensors](https://koi.deno.dev/docs/sensors) ·
[cheatsheet](https://koi.deno.dev/docs/reference/cheatsheet).

## Docs (reading room)

| Topic | URL |
|-------|-----|
| Start here | https://koi.deno.dev/docs/start-here |
| Quickstart | https://koi.deno.dev/docs/start-here/quickstart |
| junji method | https://koi.deno.dev/docs/junji/guide |
| yokai driver | https://koi.deno.dev/docs/yokai |
| Sensors | https://koi.deno.dev/docs/sensors |
| Sandbox | https://koi.deno.dev/docs/sandbox/overview |
| Harnesses (tengu · amabie) | https://koi.deno.dev/docs/harnesses/overview |

## Repo layout

- `skills/junji/`: junji method skill (+ `skills/yokai/` helper)
- `crates/koi/`: setup CLI (`init`, `doctor`)
- `crates/yokai/`: driver binary, glossary, ADRs
- `crates/tengu/` · `crates/amabie/` · `crates/tori/`: harnesses + connector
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

**Install (macOS):** `brew tap getkoi/tap && brew install koi` (ships `koi` + `yokai`).
**From source:** `./install.sh` release-builds both into `~/.cargo/bin`. Optional standalone
tengu: `cargo install --path crates/tengu`.

Site (Astro, Deno Deploy): `cd site && deno task dev` / `deno task build`.
