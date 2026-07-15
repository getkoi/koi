# Using mugen

A practical guide: install **mugen** (setup) and **yokai** (runner), **log in**, point them at a
junji working folder, and run.
For *what it is* and *why*, see [`../README.md`](../README.md), the
[glossary](../crates/yokai/CONTEXT.md), and [ADR-0001](../crates/yokai/docs/adr/0001-acpx-connector.md).

> **Connector (ADR-0002, ADR-0003):** the driver speaks ACP directly via the native
> connector — the only one. For `claude`, `cursor`, and `opencode` you just need
> the agent installed and configured (no acpx, which was removed). codex/gemini and
> fine-grained policy files are not currently supported.

The fastest path to a green light:

```bash
claude auth login            # 1. log the agent in (see "Logging in" below)
./install.sh                 # 2. build + install `mugen` + `yokai` globally
mugen init                   # 3. config wizard → .mugen/run/config.yml + .mugen/sandbox.yml
# in your coding agent: /junji begin
mugen doctor --probe         # 4. from your repo root (where .mugen/ lives), verify everything
```

If `doctor --probe` ends in `✓ ready`, you're done — skip to [Running](#running).

**Tutorials** (opencode, host-first projects, Apple / Docker sandboxes):
[`docs/tutorials/`](tutorials/README.md) — start with the
[mental model](tutorials/mental-model.md) or the [cheatsheet](tutorials/cheatsheet.md).

---

## Prerequisites

| Tool | Why | Check |
|------|-----|-------|
| **Rust** (cargo) | builds the driver | `cargo --version` |
| **Node.js 18+** | the Claude ACP adapter runs on Node (Cursor and OpenCode ACP servers need none) | `node --version` |
| **git** | the driver proves each phase committed | `git --version` |
| **an agent** | does the actual work — `claude` (default), `cursor`, or `opencode` | `mugen doctor` |

`doctor` checks all of these for you (next section) — you don't have to eyeball them.

> The driver is written in Rust. It still needs Node for the **Claude** adapter
> (`npx @agentclientprotocol/claude-agent-acp`, fetched on first use); Cursor and
> OpenCode serve ACP natively via `cursor-agent acp` and `opencode acp`, respectively
> (with no ACP Node adapter) — see
> [ADR-0002](../crates/yokai/docs/adr/0002-native-acp-connector.md) and
> [ADR-0003](../crates/yokai/docs/adr/0003-remove-acpx-single-native-connector.md).

---

## Install

Install the CLIs once so `mugen` and `yokai` are on your PATH:

```bash
./install.sh
```

`install.sh` wraps `cargo install` for both crates — it release-builds and drops the
binaries in `~/.cargo/bin` (normally already on PATH), so you can run them
from any directory. Re-run it to upgrade; `cargo uninstall mugen && cargo uninstall yokai`
removes them.

The standalone implementation-harness CLIs are deliberately not part of
`install.sh`; install either explicitly when you need it outside Yokai:

```bash
cargo install --path crates/oni
cargo install --path crates/tengu
```

- **Develop without installing:** run `cargo run -p yokai --` or `cargo run -p mugen --` from the
  repo root — both default the working folder to `./.mugen/run` and the repo to `.`, e.g.
  `cargo run -p mugen -- doctor`.
- **Prefer a system path?** `cargo build --release`, then
  `sudo install -m 0755 target/release/mugen /usr/local/bin/` and the same for `yokai`.

---

## Logging in

**There is no separate "driver login."** The driver drives an *agent*; you log
into the **agent**, and the connector reuses those credentials. The chain:

```
yokai ──▶ ACP adapter ──▶ Claude Code / Cursor / OpenCode ──▶ its own stored login
```

So "logging into the driver" means **logging the agent in**. Three ways, pick one:

| Method | Command | When |
|--------|---------|------|
| **Interactive OAuth** | `claude auth login` | normal dev machine — easiest |
| **Long-lived token** | `claude setup-token` | unattended / shared machine (needs a Claude subscription) |
| **API key** | `export ANTHROPIC_API_KEY=sk-…` | CI, or you already use console.anthropic.com |

Check the agent's own view of its auth state any time:

```bash
claude auth status
```

> **Log in *before* you run.** Unattended, there is no one to answer a login
> prompt, so an unauthenticated run **fails fast** instead of hanging (correct for
> autonomy, but it means "not logged in" looks like an immediate halt).
> `doctor --probe` turns that into a clear message.

### Verify your login end-to-end

Credentials live *inside* the agent's adapter, so the only honest check is a real
round-trip. `doctor --probe` does one tiny capped agent turn (a fraction of a cent):

```bash
mugen doctor --probe
# …
# ✓ auth probe    claude responded (~$0.0003)
```

### Cursor and OpenCode

The native connector drives `claude` (default), `cursor`, and `opencode` — select
with `--agent <name>`. Each uses its own credentials. For OpenCode, install the CLI,
run `opencode`, then use `/connect` to configure a provider before starting yokai.
OpenCode documents `/undo` and `/redo` as unavailable through ACP; that limitation
does not affect driver turns. codex/gemini need a native adapter recipe added first
([ADR-0003](../crates/yokai/docs/adr/0003-remove-acpx-single-native-connector.md)).

### Choosing a model

`--model <id>` sets the LLM the agent runs — an **opaque id** the driver passes
straight through (e.g. `--model opus`). Omit it for the agent's default.

```bash
yokai --agent claude --model opus
```

The model the session actually runs shows live in the TUI header (`claude · opus`)
and is recorded in every ledger line. The driver keeps **no list of models**: pass
one the agent doesn't offer and the phase **halts before spending a turn**, listing
what it does offer. Because the id is opaque, anything the agent encodes into it (a
date-stamped version, say) flows through unchanged.

**Effort** is its own opaque axis: `--effort <level>` sets ACP's `ThoughtLevel`,
handled exactly like `--model` (a level the agent doesn't offer halts the phase
pre-turn). **Flow** selects the oni or tengu implementation harness. In practice these — plus
`--permission` — are set once in `.mugen/run/config.yml` by `mugen init` rather than
passed every run; a flag overrides the file for a single invocation.

---

## `doctor` — preflight before you burn a turn

Run it first, every time you set up a new project or machine. It checks the tools,
that the repo is a git repo, that the working folder has its files, and that the
gate exists — then prints an actionable checklist and exits non-zero if anything
required is missing.

```bash
mugen doctor
```

```
mugen doctor — .mugen/run

✓ node           v22.22.3
✓ git            git version 2.50.1
✓ git repo       .
✓ working folder .mugen/run
✓ worklog        7 phases, 4 pending
✓ how-we-work    .mugen/run/HOW-WE-WORK.md
✓ gate           .mugen/gate.sh
⚠ auth           no ANTHROPIC_API_KEY — the connector reuses claude's own login …
✓ ready
  auth is not verified end-to-end — run `doctor --probe` to confirm a real login
```

`✗` = required, fix it. `⚠` = it'll run, but expect trouble (e.g. a missing gate
fails closed, so every phase halts red). Add `--probe` to also confirm auth live.

---

## The project the driver expects

The driver (`run` / `doctor`) reads a **junji working folder** at `.mugen/run/` — it does not
create the skeleton. Two steps stand it up: **`mugen init`** runs a config wizard
that writes `.mugen/run/config.yml` and durable `.mugen/sandbox.yml` (+ a `CONTEXT.md` stub), then the
[`junji`](../skills/junji/SKILL.md) skill fills it in — `/junji begin` writes the
real files and surveys the repo, `/junji plan` → `/junji refine` populate them. The
driver expects this shape:

```
.mugen/                         # project home — survives consolidate (ADR-0004)
├── gate.sh                     # verification gate — exit 0 ⇒ phase passed (plan scaffolds once)
├── sandbox.yml                 # durable isolation: enabled, backend, image (required if enabled)
├── Dockerfile.sandbox?         # durable image recipe (init scaffolds when sandbox on; ADR-0028)
├── sandbox-setup.sh?           # optional escape hatch (runs once per sandbox)
└── run/                        # working folder — consolidate deletes ONLY this
    ├── WORKLOG.md              # ordered phase list with ⬜ 🟡 ✅ status + 🔒 gated markers (required)
    ├── HOW-WE-WORK.md          # the per-phase playbook the agent is told to read (strongly recommended)
    ├── CONTEXT.md              # glossary / domain language / verification bar prose
    ├── phases/                 # per-phase plans
    ├── config.yml              # driver settings: agent, model, effort, flow, permission, recovery
    ├── tengu.yml               # tengu-flow tuning, only when flow: tengu
    ├── ledger.jsonl            # the run ledger — the driver appends here (auto-created)
    ├── sessions.jsonl          # per-turn audit rows, including oni/tengu attribution (auto-created)
    └── RECOVERY.md             # recovery-mode notes — append-only, written only if recovery fires
```

> **Migration from a flat `.mugen/`.** Older projects kept everything at `.mugen/` root.
> Move skill markdown and driver run files into `.mugen/run/`; leave `gate.sh` at
> `.mugen/gate.sh`. Split any `sandbox:` block out of `config.yml` into `.mugen/sandbox.yml`
> (see [ADR-0004](../docs/adr/0004-project-home-and-run-working-folder.md) and
> [ADR-0027](../crates/yokai/docs/adr/0027-repo-owned-sandbox-image.md)). `mugen init` prints a
> hint when it detects the legacy layout.

### `mugen init` — configure a new project

From your repo root, run the wizard. It asks how the driver should run this project
— agent, model, effort, flow, permission — and writes the answers to
`.mugen/run/config.yml` (plus `.mugen/run/tengu.yml` when the flow is tengu) and durable
`.mugen/sandbox.yml` when sandbox is enabled. It also writes a `CONTEXT.md` stub under
`.mugen/run/`. For the **model**, it queries the chosen agent for its real model
menu (a no-cost session — no turn is spent) and lets you pick one, each shown with the
context window it exposes, instead of typing an opaque id; if the agent isn't installed
or logged in, it falls back to free-text entry:

```bash
mugen init                                     # interactive wizard → .mugen/run/config.yml + sandbox.yml + CONTEXT stub
mugen init --yes                               # non-interactive: take defaults (also implied with no TTY)
mugen init --agent cursor --flow oni           # or pre-set any field with a flag
# → next: open the repo in Claude Code and run  /junji begin
```

`init` writes **only driver-owned files** — it never lays the markdown skeleton
(that's `/junji begin`, which also surveys the repo) and never overwrites a
`CONTEXT.md` you've filled in or a live `WORKLOG.md`. It also appends a
marker-guarded block to the repo-root `.gitignore` for coding-agent tool noise
(`.cursor/`, `.DS_Store`) — non-destructive and idempotent. Re-running on an existing
project is a **reconfigure**: it loads the current `config.yml` as the wizard's
defaults and rewrites only the config and sandbox declaration. Run it inside a git repo —
`.mugen/` is committed project home.

### The gate (`gate.sh`)

The driver needs a **machine-runnable** verdict on "is this phase actually done."
That's `.mugen/gate.sh` at project-home root: it runs in the repo, and **exit 0 means the phase passed**. It
composes whatever your project's verification bar requires. `/junji plan` scaffolds it once when absent;
if it already exists, plan mirrors its commands into `.mugen/run/CONTEXT.md › Verification bar` instead of
overwriting. If it's missing, the gate **fails closed** and every phase halts red.

```bash
#!/usr/bin/env bash
# .mugen/gate.sh — exit 0 ⇒ phase verified.
set -euo pipefail
cargo fmt --check
cargo clippy -- -D warnings
cargo test
./.mugen/oracle.sh   # your correctness check, if any
```

The driver runs it via `bash`, so the execute bit is optional.

---

## Running

From your repo root (where `.mugen/` lives; the working folder is `.mugen/run/`):

```bash
# TUI (default): a live cockpit — phases · an agent stream attributed by act/iteration
# Bare `yokai` proceeds through 🔒 gated phases (unattended default).
yokai

# safer: halt at each 🔒 gated phase
yokai --guarded

# run a single phase, then exit
yokai --once

# headless: stream plain text instead of the TUI (CI / logging)
yokai --headless

# the tengu flow: 3-act self-correction per phase (Plan → Build[tengu] → Seal) — see below
yokai --flow tengu

# force the cockpit hour (else: YOKAI_THEME, else terminal light/dark detect, else yoru)
yokai --theme hiru
```

Developing the driver itself? Swap `yokai` for `cargo run -p yokai --` from the repo root — it
defaults the working folder to `./.mugen/run` and the repo to `.`.

**Preferred terminal font.** The TUI draws into the terminal cell grid and cannot load a font —
set your emulator to **SF Mono** (macOS) or the system monospace face for the intended look.

**The driver is autonomous** — it runs every phase start to finish, no keypresses,
until a halt condition: a 🔒 gated phase under `--guarded`, a stall, a red
gate, or completion. `--once` runs exactly one phase then exits — the clean
primitive for a CI job or an external loop that drives one phase per invocation.

### Sandboxes

With `enabled: true` in durable `.mugen/sandbox.yml` (written by `mugen init`), bare
`yokai` is a **thin launcher** ([ADR-0020](../crates/yokai/docs/adr/0020-docker-sandbox-run-mode.md),
[ADR-0024](../crates/yokai/docs/adr/0024-apple-container-sandbox-backend.md),
[ADR-0027](../crates/yokai/docs/adr/0027-repo-owned-sandbox-image.md),
[ADR-0028](../crates/yokai/docs/adr/0028-sandbox-dockerfile-scaffold.md)):
the **repository** owns the OCI image (coding agent + gate tools baked in via
`.mugen/Dockerfile.sandbox`); mugen only ensures a named VM from that image, copies
Linux harness binaries (`yokai` / `mugen`) into it, optionally runs
`.mugen/sandbox-setup.sh` once, and execs the inner supervisor. There are no agent
kits and no published image catalog — a stock base like `node:22-bookworm` without
the agent CLI will fail preflight.

Walkthroughs: [Apple sandbox](tutorials/apple-sandbox.md),
[Docker sbx](tutorials/docker-sbx.md), [mental model](tutorials/mental-model.md).

```bash
mugen init                 # Yes to sandbox → scaffolds Dockerfile.sandbox + image tag
# docker backend:
docker build -f .mugen/Dockerfile.sandbox -t mugen-<repo>-sandbox .
# apple backend (no Docker Desktop required):
container build -f .mugen/Dockerfile.sandbox -t mugen-<repo>-sandbox .
# ensure .mugen/sandbox.yml image: matches that tag
./install.sh               # installs CLIs + Linux harness artifacts
yokai                      # creates/reconnects sandbox, runs inside
yokai --host               # escape hatch: local supervisor despite config
mugen doctor --probe       # verifies image + in-VM agent when enabled
```

Inner runs set `YOKAI_SANDBOX_INNER=1` so the in-sandbox binary does not
re-launch. Workspace mount is **direct** (read-write) at the same absolute path.
Linux ELFs live at `~/.local/share/mugen/bin/yokai-linux-<arch>` (and `mugen-…`).
On macOS, `./install.sh` (and the launcher if they are missing) builds those ELFs
**automatically** — via `docker` when available, else `sbx`, else Apple
`container` — so no cross-linker or manual copy. Requires a mugen checkout
visible from cwd for the first build.

Durable sandbox declaration (project home — survives `consolidate`):

```yaml
# .mugen/sandbox.yml
enabled: true
backend: docker          # docker | apple
image: mugen-myproj-sandbox   # required — build from .mugen/Dockerfile.sandbox
# name: yokai-myproj     # optional — default yokai-<repo-basename>
# memory: 8g             # apple only (default 8g)
# cpus: 4                # apple only (default 4)
```

Per-run driver prefs stay in `.mugen/run/config.yml` — **no `sandbox:` block there**.

Optional `.mugen/sandbox-setup.sh` is an **escape hatch** the launcher runs **once per
sandbox** for extras the image does not cover — not the primary way to install the agent.

#### Own your image (Dockerfile.sandbox)

Gate tools and the **agent CLI** must exist **in the sandbox image**, not only on the
host. `mugen init` write-if-absent scaffolds `.mugen/Dockerfile.sandbox` for your
chosen agent. Build it, point `image:` at the tag, then run yokai. After rebuilding
the image (or changing agent), **recreate** the named sandbox.

Also see [`docs/examples/sandbox.Dockerfile`](examples/sandbox.Dockerfile).

```bash
# docker backend (Docker Desktop / daemon must be running):
docker build -f .mugen/Dockerfile.sandbox -t mugen-myproj-sandbox .
# apple backend:
container build -f .mugen/Dockerfile.sandbox -t mugen-myproj-sandbox .
```

Do **not** set `image: node:22-bookworm` (or other stock bases) unless that image
already includes your agent — inner preflight will fail with e.g. `opencode not found`.

For **Apple Container** (`backend: apple`), auth for the agent stays **in-VM** (e.g.
run `opencode` then `/connect` inside the named container once).

#### Docker backend (`backend: docker`)

Needs Docker Sandboxes (`sbx`) + `sbx login`. The launcher creates/reconnects the
named sandbox from your declared `image` — it does not assemble kits.

```bash
sbx login                  # once
# optional: sbx secret set -g anthropic   # or openai / openrouter / …
```

Credentials stay on the host via `sbx secret` / the sandbox proxy — see Docker’s
[credentials guide](https://docs.docker.com/ai/sandboxes/security/credentials/).

#### Apple Container (`backend: apple`)

Needs [Apple Container](https://github.com/apple/container) on **macOS 26 + Apple
silicon**. Start the system service once:

```bash
container system start
```

**VM size.** Yokai creates Apple sandboxes with `--memory 8g --cpus 4` by default
([ADR-0026](../crates/yokai/docs/adr/0026-apple-sandbox-vm-sizing.md)) so long
agent+TUI+gate runs do not thrash Apple’s 1 GiB CLI default. Override with
`sandbox.memory` / `sandbox.cpus` in `.mugen/sandbox.yml`. Limits are fixed at create
time — if you already have a small sandbox, recreate once:

```bash
container stop yokai-<repo> && container rm yokai-<repo>
yokai   # creates again with the configured size; re-login the agent in-VM
```

`mugen doctor` checks the `container` CLI and system service; `--probe` can confirm
the named container and gate prerequisites in-VM after the first `yokai` run.

### TUI controls

The TUI is a live **read-only cockpit** — there is no pacing to drive. Mouse clicks on labeled
chips (Theme / View) are the primary chrome; keyboard chords remain as quiet secondary hints.
None of them changes how the run proceeds:

| Key | Action |
|-----|--------|
| `w` | window switch — cycle the body between the cockpit and the **sessions** view (press again to switch back); also click the **View** chip |
| `t` | theme — cycle **yoru → yoi → asa → hiru**; the whole frame cross-fades smoothly; also click the **Theme** chip (or the header) |
| `x` | abort the in-flight phase — kills the agent and halts the run for inspection |
| `q` / `Esc` | quit (kills the in-flight agent run) |

The left side of the cockpit shows the **phases** over a **recent runs** pane fed
by the ledger (outcome · cost · tokens); the header tracks cumulative cost + tokens.
Below it, a dedicated **live context-window gauge** strip — a colour-graded bar (green →
amber → red) of the running model's occupancy (`used`/`size` tokens) that glides to
each new reading and resets when the model switches. It fills live for agents that emit
ACP `usage_update` mid-turn (Claude does). For an agent that does not, the gauge still
shows its model's **declared window** — from ACP model metadata, or carried forward from
a prior turn's `usage_update.size` — and reads an honest, agent-named note
(`cursor sends no live usage · 200k`) rather than a blank bar.
**OpenCode** reports context usage only at **end of turn** over ACP
([opencode#30118](https://github.com/anomalyco/opencode/issues/30118)): during a long
phase the strip shows `usage at turn end` (first phase) or `opencode sends no live usage`
(once a window size is known); the ledger and header `Σ` remain authoritative and update
when the turn finishes.
Press **`w`** (or click **View**) to switch the body to the **sessions** view: **every session** a phase spawned
— Plan, each Build coder/judge iteration, Seal — grouped under its phase, each with its own
model and a coherent context-fill bar (a fresh session is a fresh window, so used/size pair
honestly). The running phase's rows fill in live as each turn completes; an `oni`
phase collapses to one row. Harness identity is persisted per-turn to `sessions.jsonl`, the history behind
the live gauge ([ADR-0009](../crates/yokai/docs/adr/0009-per-session-records-and-the-sessions-view.md)). The right side is the **agent
stream**, attributed by phase → **act** (Plan/Build/Seal) → tengu iteration: a
colour-keyed rail and banners mark each transition, the agent's own prose is set apart
from tengu instrumentation (sensor and judge verdicts), and the live context shows in
the pane title — `agent · P3 · BUILD · iter 2/3`
([ADR-0008](../crates/yokai/docs/adr/0008-attributed-tui-stream-and-effects.md)).

The whole palette is a swappable **theme** — four Japanese day-cycle hours on soft pastels:
**yoru** (夜, deep night; default), **yoi** (宵, evening), **asa** (朝, morning), **hiru**
(昼, day) — each carrying its own background so the cockpit stays legible on any terminal.
On launch the hour follows `--theme` / `YOKAI_THEME`, else a best-effort terminal light/dark
query (dark → yoru, light → hiru), else yoru
([ADR-0023](../crates/yokai/docs/adr/0023-four-pastel-hours.md)). Press **`t`** or click
**Theme** to cycle: the entire frame cross-fades smoothly, and the Theme chip names the
active hour (with a dim `t` hint). Themes are tuned for contrast; act-banner ink flips
light/dark by the pill's luminance so labels stay readable. Adding a theme is a one-line
registry entry in the TUI — see
[ADR-0008](../crates/yokai/docs/adr/0008-attributed-tui-stream-and-effects.md).

### What "done" means

The driver **never trusts the agent's self-report.** After each phase it checks
the on-disk contract — the phase is marked `✅`, a **new commit** exists, the
**gate exits 0**, and the working tree is **clean** (the deliverable is committed,
not just present) — and only then advances. A confident "I'm done" with a red gate,
or with the work left uncommitted, is not done.

### Implementation harnesses (`--flow oni|tengu`)

The two method-agnostic implementation harnesses are [`oni`](../crates/oni/CONTEXT.md),
which executes exactly one agent turn and returns its operational summary, and
[`tengu`](../crates/tengu/CONTEXT.md), which runs a bounded self-correction loop.
Both use Tori directly and neither depends on the other. A missing config falls
back to `oni`; the removed `single-turn` spelling is rejected.

`--flow tengu` —
the default a new project's `mugen init` writes to `config.yml` — runs a **3-act
self-correction loop** per phase instead: **Plan** (the agent writes the phase
plan, then stops) → **Build** ([`tengu`](../crates/tengu/CONTEXT.md) converges the
implementation against the gate, with an advisory review **judge**, up to
`--tengu-max-iters` iterations — default 3) → **Seal** (the agent compacts the
worklog and makes the one commit). If tengu can't converge, the run **halts before
Seal** and leaves `FEEDBACK.md` in the repo for you to read. The on-disk contract
check above is unchanged. Tune it in `.mugen/run/tengu.yml` (`max_iters`, `judge`,
`judge_model`, `guides`). Full detail in the [README](../README.md) and
[ADR-0006](../crates/yokai/docs/adr/0006-anubis-self-correction-harness.md).

```bash
yokai --flow tengu --tengu-max-iters 3
```

Both harnesses also run standalone. Oni's zero exit means the one turn completed,
not that the implementation is correct; Tengu returns a sensor-backed convergence
verdict:

```bash
oni run --repo . --spec task.md
tengu run --repo . --spec task.md --sensor 'bash .mugen/gate.sh'
```

### Recovery — a last look before halt

A *remediable* post-phase halt — a deliverable left uncommitted, or a tengu Build
that ran out of budget — can be resolved by **one bounded, re-verified agent turn**
instead of stopping for you
([ADR-0010](../crates/yokai/docs/adr/0010-recovery-last-look-before-halt.md)). It never relaxes the
contract: only the gate + git say "done."

- **repair** (on by default) — the gate is **green** but the tree is still dirty
  (marked `✅` with no commit, or contract-attributed dirty paths). A scoped turn
  restores a clean tree (commit a deliverable, or gitignore + untrack regenerable
  noise), then the contract is re-verified on disk
  ([ADR-0022](../crates/yokai/docs/adr/0022-repair-clean-tree-and-gate-dirty-attribution.md)).
  This used to halt as "marked done but produced no commit."
- **triage** (opt-in) — the tengu Build **didn't converge**. A read-only turn reads
  `FEEDBACK.md` and grants **one** more steered tengu run, or halts with a
  diagnosis. It never writes `FEEDBACK.md` and never declares done.

Both are conservative and bounded by `max_grants` (default 1). Each leaves an
append-only `RECOVERY.md` note and a ledger row; `consolidate` removes it with
`.mugen/run/` (durable project home stays). Tune in a `recovery:` block in
`.mugen/run/config.yml` (`recovery.repair: false` restores the old unconditional halt):

```yaml
recovery:
  repair: true      # restore a clean tree when the gate is green (default on)
  triage: false     # grant one steered tengu re-run on non-convergence (opt-in)
  model:            # opaque pass-through; omitted ⇒ reuse the phase model
  max_grants: 1     # hard cap on recovery turns per phase
```

#### Cost ceiling (`--max-cost` / `--max-tokens`)

A run-wide budget guard — a per-run launch choice, not config. Before each phase's
turn the driver sums the ledger and halts pre-turn once spend reaches the ceiling:

```bash
yokai --max-cost 5.00        # halt before the next turn once the run has spent ≥ $5.00
yokai --max-tokens 2000000   # the fallback meter when the agent doesn't report cost
```

Cost is the preferred meter (precise, agent-reported); tokens are the fallback. Both
unset ⇒ unbounded. The halt reads `cost ceiling reached — the run has spent $X, at or
above the --max-cost $Y ceiling …` — raise the flag (or omit it) to continue.

---

## Permissions

By default the driver runs the agent with `--approve-all` — it's an *unattended*
tool, and the safety net is the gate + git, not per-action prompts. To narrow what
the agent may do:

| Flag | Effect |
|------|--------|
| `--permission approve-all` | default — auto-approve everything |
| `--permission approve-reads` | approve reads, **deny writes** (no prompt is possible headless) |
| `--permission deny-all` | deny everything — a dry run |

Because the driver is headless, anything that would need an interactive prompt is
denied rather than left hanging. Fine-grained per-tool policy (the old
`--policy-file`) was removed with acpx and is a future native feature
([ADR-0003](../crates/yokai/docs/adr/0003-remove-acpx-single-native-connector.md)).

## The run ledger

Every phase run appends one JSON line to the working folder's `ledger.jsonl` — the durable audit
trail of an unattended run. Read it with `jq`:

```bash
# cost + outcome per phase
jq -r '"\(.phase)  gate=\(.gate_passed)  commit=\(.commit_made)  $\(.cost_usd // 0)"' \
   .mugen/run/ledger.jsonl

# total spend
jq -s 'map(.cost_usd // 0) | add' .mugen/run/ledger.jsonl
```

Each line carries: `phase`, `agent`, `model`, `session_id`, `tokens`, `cost_usd`,
`gate_passed`, `advanced`, `commit_made`, `head_before`, `head_after`,
`ended_at_unix`.

> At project end, `/junji consolidate` collapses `.mugen/run/` into the final
> spec and **removes only the working folder** — gate and sandbox config stay.
> Copy the ledger out first if you want the audit trail outside git history.

---

## Troubleshooting

| Symptom | Cause | Fix |
|---------|-------|-----|
| `spawning claude adapter…` / `spawning cursor-agent…` / `spawning OpenCode ACP server…` | the agent or Node isn't on PATH | install the agent (`opencode` for OpenCode) or Node; re-run `doctor` |
| halts immediately, agent "reported an error" | the selected agent is not configured | configure that agent's credentials (for OpenCode: `opencode` then `/connect`); confirm with `doctor --probe` |
| every phase halts **gate red** | `gate.sh` missing (fails closed) or genuinely failing | add/fix `gate.sh`; run it by hand to see why |
| `marked done but produced no commit` | agent edited but didn't commit | with the gate green, repair (default on) commits it automatically — you see this halt only if `recovery.repair: false` or the gate is red; then the phase playbook (`HOW-WE-WORK.md`) must commit, or fix the gate |
| `made no progress in 2 runs` (stall) | the phase is too big or ambiguous | split it (`/junji refine`) or fix the phase plan, then re-run |
| halts at a 🔒 phase | launched with `--guarded` (safer mode) | review it, then relaunch bare `yokai` (no `--guarded`) to proceed through gated phases |
| `doctor` says working folder not found | no `.mugen/run/` here — wrong dir, or not scaffolded | run from your repo root, or `mugen init` then `/junji begin` |
| `opencode not found` (or other agent) inside sandbox | `image:` is a stock base without the agent CLI | build `.mugen/Dockerfile.sandbox`, set `image:` to that tag, **recreate** the named sandbox, re-run |
| `failed to connect to the docker API` / docker.sock | Docker daemon not running; or you're on Apple backend | start Docker Desktop, **or** use `container build -f .mugen/Dockerfile.sandbox -t <tag> .` |
| sandbox Dockerfile missing (doctor warn) | never ran init with sandbox, or deleted the recipe | `mugen init` (sandbox on) scaffolds write-if-absent; or copy `docs/examples/sandbox.Dockerfile` |
| `.mugen/run/WORKLOG.md` missing mid-run / worklog unreadable | the agent likely batched phases and ran `/junji consolidate` (`git rm -r .mugen/run/`) in one turn | restore `.mugen/run/` from git history; re-run — the oni prompt and HOW-WE-WORK forbid consolidate in an unattended turn |
| halts `cost ceiling reached` / `token ceiling reached` | the run hit `--max-cost` / `--max-tokens` | expected — raise the flag (or omit it) to continue |
| `triage halted …` / `triage could not resolve …` | triage (opt-in) couldn't steer tengu to green | read the diagnosis in `RECOVERY.md`; fix the phase plan or gate, then re-run |

When in doubt, run `doctor` (add `--probe`) — it turns most of the above into a
single actionable line.
