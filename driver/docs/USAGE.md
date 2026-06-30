# Using junji

A practical guide: install it, **log in**, point it at a junji project, and run.
For *what it is* and *why*, see [`../README.md`](../README.md), the
[glossary](../CONTEXT.md), and [ADR-0001](./adr/0001-acpx-connector.md).

> **Connector (ADR-0002, ADR-0003):** the driver speaks ACP directly via the native
> connector — the only one. For `claude` and `cursor` you just need the agent
> installed and logged in (no acpx, which was removed). codex/gemini and
> fine-grained policy files are not currently supported.

The fastest path to a green light:

```bash
claude auth login            # 1. log the agent in (see "Logging in" below)
./install.sh                 # 2. build + install the `junji` CLI globally
junji doctor --probe         # 3. from your repo root (where .junji/ lives), verify everything
```

If `doctor --probe` ends in `✓ ready`, you're done — skip to [Running](#running).

---

## Prerequisites

| Tool | Why | Check |
|------|-----|-------|
| **Rust** (cargo) | builds the driver | `cargo --version` |
| **Node.js 18+** | the Claude ACP adapter runs on Node (Cursor needs none) | `node --version` |
| **git** | the driver proves each phase committed | `git --version` |
| **an agent** | does the actual work — `claude` (default) or `cursor` | `claude --version` |

`doctor` checks all of these for you (next section) — you don't have to eyeball them.

> The driver is written in Rust. It still needs Node for the **Claude** adapter
> (`npx @agentclientprotocol/claude-agent-acp`, fetched on first use); Cursor serves
> ACP natively via `cursor-agent acp` with no Node — see
> [ADR-0002](./adr/0002-native-acp-connector.md) and
> [ADR-0003](./adr/0003-remove-acpx-single-native-connector.md).

---

## Install

Install the CLI once so `junji` is on your PATH:

```bash
./install.sh
```

`install.sh` wraps `cargo install --path .` — it release-builds and drops the
`junji` binary in `~/.cargo/bin` (normally already on PATH), so you can run it
from any directory. Re-run it to upgrade; `cargo uninstall junji` removes it.

- **Develop without installing:** use `cargo run -p junji --` from inside `driver/`, pointing it at
  the repo: `cargo run -p junji -- doctor --working-folder ../.junji --repo ..`.
- **Prefer a system path?** `cargo build --release`, then
  `sudo install -m 0755 target/release/junji /usr/local/bin/`.

---

## Logging in

**There is no separate "driver login."** The driver drives an *agent*; you log
into the **agent**, and the connector reuses those credentials. The chain:

```
junji ──▶ ACP adapter ──▶ Claude Code / Cursor ──▶ its own stored login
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
junji doctor --probe
# …
# ✓ auth probe    claude responded (~$0.0003)
```

### Other agents

The native connector drives `claude` (default) and `cursor` — select with
`--agent <name>`. Each authenticates with **its own** CLI (`claude auth login`,
`cursor` login), exactly as above but for that tool. codex/gemini need a native
adapter recipe added first ([ADR-0003](./adr/0003-remove-acpx-single-native-connector.md)).

### Choosing a model

`--model <id>` sets the LLM the agent runs — an **opaque id** the driver passes
straight through (e.g. `--model opus`). Omit it for the agent's default.

```bash
junji run --agent claude --model opus
```

The model the session actually runs shows live in the TUI header (`claude · opus`)
and is recorded in every ledger line. The driver keeps **no list of models**: pass
one the agent doesn't offer and the phase **halts before spending a turn**, listing
what it does offer. Because the id is opaque, anything the agent encodes into it (a
date-stamped version, say) flows through unchanged.

**Effort** is its own opaque axis: `--effort <level>` sets ACP's `ThoughtLevel`,
handled exactly like `--model` (a level the agent doesn't offer halts the phase
pre-turn). **Flow** picks single-turn vs anubis. In practice these — plus
`--permission` — are set once in `.junji/config.yml` by `junji init` rather than
passed every run; a flag overrides the file for a single invocation.

---

## `doctor` — preflight before you burn a turn

Run it first, every time you set up a new project or machine. It checks the tools,
that the repo is a git repo, that the working folder has its files, and that the
gate exists — then prints an actionable checklist and exits non-zero if anything
required is missing.

```bash
junji doctor
```

```
junji doctor — .junji

✓ node           v22.22.3
✓ git            git version 2.50.1
✓ git repo       .
✓ working folder .junji
✓ worklog        7 phases, 4 pending
✓ how-we-work    .junji/HOW-WE-WORK.md
✓ gate           .junji/gate.sh
⚠ auth           no ANTHROPIC_API_KEY — the connector reuses claude's own login …
✓ ready
  auth is not verified end-to-end — run `doctor --probe` to confirm a real login
```

`✗` = required, fix it. `⚠` = it'll run, but expect trouble (e.g. a missing gate
fails closed, so every phase halts red). Add `--probe` to also confirm auth live.

---

## The project the driver expects

The driver (`run` / `doctor`) reads a **junji working folder** — it does not
create the skeleton. Two steps stand it up: **`junji init`** runs a config wizard
that writes `.junji/config.yml` (+ a `CONTEXT.md` stub), then the
[`junji`](../../skills/junji/SKILL.md) skill fills it in — `/junji begin` writes the
real files and surveys the repo, `/junji plan` → `/junji refine` populate them. The
driver expects this shape:

```
.junji/                  # git-committed durable memory — one junji project per repo
├── WORKLOG.md          # ordered phase list with ⬜ 🟡 ✅ status + 🔒 gated markers (required)
├── HOW-WE-WORK.md      # the per-phase playbook the agent is told to read (strongly recommended)
├── CONTEXT.md          # glossary / domain language
├── phases/             # per-phase plans
├── config.yml          # driver settings: agent, model, effort, flow, permission (junji init writes this)
├── anubis.yml          # anubis-flow tuning, only when flow: anubis (junji init writes this)
├── gate.sh             # the verification gate — exit 0 ⇒ phase passed (you write this)
├── ledger.jsonl        # the run ledger — the driver appends here (auto-created)
└── RECOVERY.md         # recovery-mode notes — append-only, written only if recovery fires (auto-created)
```

### `junji init` — configure a new project

From your repo root, run the wizard. It asks how the driver should run this project
— agent, model, effort, flow, permission — and writes the answers to
`.junji/config.yml` (plus `.junji/anubis.yml` when the flow is anubis), alongside a
`CONTEXT.md` stub. For the **model**, it queries the chosen agent for its real model
menu (a no-cost session — no turn is spent) and lets you pick one, each shown with the
context window it exposes, instead of typing an opaque id; if the agent isn't installed
or logged in, it falls back to free-text entry:

```bash
junji init                                     # interactive wizard → .junji/config.yml + a CONTEXT stub
junji init --yes                               # non-interactive: take defaults (also implied with no TTY)
junji init --agent cursor --flow single-turn   # or pre-set any field with a flag
# → next: open the repo in Claude Code and run  /junji begin
```

`init` writes **only driver-owned files** — it never lays the markdown skeleton
(that's `/junji begin`, which also surveys the repo) and never overwrites a
`CONTEXT.md` you've filled in or a live `WORKLOG.md`. It also appends a
marker-guarded block to the repo-root `.gitignore` for coding-agent tool noise
(`.cursor/`, `.DS_Store`) — non-destructive and idempotent. Re-running on an existing
project is a **reconfigure**: it loads the current `config.yml` as the wizard's
defaults and rewrites only the config. Run it inside a git repo — `.junji/` is
committed durable memory.

### `junji setup` — install the researcher subagent (optional)

`/junji research` does ideation-time tool research; under Claude Code it can run in
an **isolated subagent** so the comparison doesn't crowd the planning window. `junji
setup` installs that subagent into the project:

```bash
junji setup            # writes <repo>/.claude/agents/researcher.md
```

It's **project-level host tooling**: committed with the repo (so teammates get it),
but *outside* `.junji/`, so `consolidate` never removes it. Running the command is
the opt-in — there's no prompt. It's idempotent (a re-run refreshes the generated
file) and safe (a hand-written `researcher.md` of the same name is left untouched).
Without it, the researcher still works **inline** during `plan` / `grill` /
`research`. Claude Code is the only harness with a spawnable subagent today; others
fall back to inline.

### The gate (`gate.sh`)

The driver needs a **machine-runnable** verdict on "is this phase actually done."
That's `gate.sh`: it runs in the repo, and **exit 0 means the phase passed**. It
composes whatever your project's verification bar requires. If it's missing, the
gate **fails closed** and every phase halts red.

```bash
#!/usr/bin/env bash
# .junji/gate.sh — exit 0 ⇒ phase verified.
set -euo pipefail
cargo fmt --check
cargo clippy -- -D warnings
cargo test
./.junji/oracle.sh   # your correctness check, if any
```

The driver runs it via `bash`, so the execute bit is optional.

---

## Running

From your repo root (where `.junji/` lives):

```bash
# TUI (default): a live cockpit — phases · an agent stream attributed by act/iteration
junji run

# run a single phase, then exit
junji run --once

# proceed through 🔒 gated phases too (the up-front go-ahead)
junji run --allow-gated

# headless: stream plain text instead of the TUI (CI / logging)
junji run --headless

# the anubis flow: 3-act self-correction per phase (Plan → Build[anubis] → Seal) — see below
junji run --flow anubis
```

Developing the driver itself? Swap `junji` for `cargo run -p junji --` from inside `driver/`,
pointing it at the repo: `cargo run -p junji -- run --working-folder ../.junji --repo ..`.

**The driver is autonomous** — it runs every phase start to finish, no keypresses,
until a halt condition: a 🔒 gated phase (without `--allow-gated`), a stall, a red
gate, or completion. `--once` runs exactly one phase then exits — the clean
primitive for a CI job or an external loop that drives one phase per invocation.

### TUI controls

The TUI is a live **read-only cockpit** — there is no pacing to drive. The keys are
escape hatches and reframes only; none of them changes how the run proceeds:

| Key | Action |
|-----|--------|
| `w` | window switch — cycle the body between the cockpit and the **sessions** view (press again to switch back) |
| `t` | theme — cycle the palette (**dark** ↔ **light**); the whole frame cross-fades smoothly to the new theme |
| `x` | abort the in-flight phase — kills the agent and halts the run for inspection |
| `q` / `Esc` | quit (kills the in-flight agent run) |

The left side of the cockpit shows the **phases** over a **recent runs** pane fed
by the ledger (outcome · cost · tokens); the header tracks cumulative cost + tokens.
Below it, a dedicated **live context-window gauge** strip — a colour-graded bar (green →
amber → red) of the running model's occupancy (`used`/`size` tokens) that glides to
each new reading and resets when the model switches. It fills live for agents that emit
ACP `usage_update` (claude does). For one that doesn't (cursor) the gauge still shows the
model's **declared window** — its size parsed from the model's ACP metadata — and reads an
honest, agent-named note (`cursor sends no live usage · 200k`) rather than a blank bar.
Press **`w`** to switch the body to the **sessions** view: **every session** a phase spawned
— Plan, each Build coder/judge iteration, Seal — grouped under its phase, each with its own
model and a coherent context-fill bar (a fresh session is a fresh window, so used/size pair
honestly). The running phase's rows fill in live as each turn completes; a `single-turn`
phase collapses to one row. It's persisted per-turn to `sessions.jsonl`, the history behind
the live gauge ([ADR-0009](adr/0009-per-session-records-and-the-sessions-view.md)). The right side is the **agent
stream**, attributed by phase → **act** (Plan/Build/Seal) → anubis iteration: a
colour-keyed rail and banners mark each transition, the agent's own prose is set apart
from anubis instrumentation (sensor and judge verdicts), and the live context shows in
the pane title — `agent · P3 · BUILD · iter 2/3`
([ADR-0008](adr/0008-attributed-tui-stream-and-effects.md)).

The whole palette is a swappable **theme** — **dark** (the default) and **light** — that
carries its own background, so the cockpit stays legible on any terminal instead of
inheriting the terminal's. Press **`t`** to cycle it: the entire frame cross-fades
smoothly to the new palette (colours ease, they don't snap), and the footer names the next
theme (`[t] light`). Both themes are tuned for contrast; act-banner ink flips light/dark by
the pill's luminance so labels stay readable. Adding a theme is a one-line registry entry
in the TUI — see [ADR-0008](adr/0008-attributed-tui-stream-and-effects.md).

### What "done" means

The driver **never trusts the agent's self-report.** After each phase it checks
the on-disk contract — the phase is marked `✅`, a **new commit** exists, the
**gate exits 0**, and the working tree is **clean** (the deliverable is committed,
not just present) — and only then advances. A confident "I'm done" with a red gate,
or with the work left uncommitted, is not done.

### The anubis flow (`--flow anubis`)

The per-phase flow is `single-turn` (one agent turn) or `anubis`. `--flow anubis` —
the default a new project's `junji init` writes to `config.yml` — runs a **3-act
self-correction loop** per phase instead: **Plan** (the agent writes the phase
plan, then stops) → **Build** ([`anubis`](../crates/anubis/CONTEXT.md) converges the
implementation against the gate, with an advisory review **judge**, up to
`--anubis-max-iters` iterations — default 3) → **Seal** (the agent compacts the
worklog and makes the one commit). If anubis can't converge, the run **halts before
Seal** and leaves `FEEDBACK.md` in the repo for you to read. The on-disk contract
check above is unchanged. Tune it in `.junji/anubis.yml` (`max_iters`, `judge`,
`judge_model`, `guides`). Full detail in the [README](../README.md) and
[ADR-0006](./adr/0006-anubis-self-correction-harness.md).

```bash
junji run --flow anubis --anubis-max-iters 3
```

### Recovery — a last look before halt

A *remediable* post-phase halt — a deliverable left uncommitted, or an anubis Build
that ran out of budget — can be resolved by **one bounded, re-verified agent turn**
instead of stopping for you
([ADR-0010](./adr/0010-recovery-last-look-before-halt.md)). It never relaxes the
contract: only the gate + git say "done."

- **repair** (on by default) — the gate is **green** but the work wasn't committed
  (marked `✅` with no commit, or a dirty tree). A scoped turn commits it, then the
  contract is re-verified on disk. This used to halt as "marked done but produced no
  commit."
- **triage** (opt-in) — the anubis Build **didn't converge**. A read-only turn reads
  `FEEDBACK.md` and grants **one** more steered anubis run, or halts with a
  diagnosis. It never writes `FEEDBACK.md` and never declares done.

Both are conservative and bounded by `max_grants` (default 1). Each leaves an
append-only `RECOVERY.md` note and a ledger row; `consolidate` removes it with the
rest of `.junji/`. Tune in a `recovery:` block in `config.yml` (`recovery.repair:
false` restores the old unconditional halt):

```yaml
recovery:
  repair: true      # commit a left-behind deliverable when the gate is green (default on)
  triage: false     # grant one steered anubis re-run on non-convergence (opt-in)
  model:            # opaque pass-through; omitted ⇒ reuse the phase model
  max_grants: 1     # hard cap on recovery turns per phase
```

#### Cost ceiling (`--max-cost` / `--max-tokens`)

A run-wide budget guard — a per-run launch choice, not config. Before each phase's
turn the driver sums the ledger and halts pre-turn once spend reaches the ceiling:

```bash
junji run --max-cost 5.00        # halt before the next turn once the run has spent ≥ $5.00
junji run --max-tokens 2000000   # the fallback meter when the agent doesn't report cost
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
([ADR-0003](./adr/0003-remove-acpx-single-native-connector.md)).

## The run ledger

Every phase run appends one JSON line to the working folder's `ledger.jsonl` — the durable audit
trail of an unattended run. Read it with `jq`:

```bash
# cost + outcome per phase
jq -r '"\(.phase)  gate=\(.gate_passed)  commit=\(.commit_made)  $\(.cost_usd // 0)"' \
   .junji/ledger.jsonl

# total spend
jq -s 'map(.cost_usd // 0) | add' .junji/ledger.jsonl
```

Each line carries: `phase`, `agent`, `model`, `session_id`, `tokens`, `cost_usd`,
`gate_passed`, `advanced`, `commit_made`, `head_before`, `head_after`,
`ended_at_unix`.

> At project end, `/junji consolidate` collapses the working folder into the final
> spec and **removes the folder** — including this ledger. Copy it out first if you
> want the audit trail to live outside git history.

---

## Troubleshooting

| Symptom | Cause | Fix |
|---------|-------|-----|
| `spawning claude adapter…` / `spawning cursor-agent…` | the agent or Node isn't on PATH | install the agent (e.g. `cursor-agent`) or Node; re-run `doctor` |
| halts immediately, agent "reported an error" | not logged in (`--auth-policy fail`) | `claude auth login`; confirm with `doctor --probe` |
| every phase halts **gate red** | `gate.sh` missing (fails closed) or genuinely failing | add/fix `gate.sh`; run it by hand to see why |
| `marked done but produced no commit` | agent edited but didn't commit | with the gate green, repair (default on) commits it automatically — you see this halt only if `recovery.repair: false` or the gate is red; then the phase playbook (`HOW-WE-WORK.md`) must commit, or fix the gate |
| `made no progress in 2 runs` (stall) | the phase is too big or ambiguous | split it (`/junji refine`) or fix the phase plan, then re-run |
| halts at a 🔒 phase | gated — won't auto-run unattended | review it, then relaunch with `--allow-gated` to proceed through gated phases |
| `doctor` says working folder not found | no `.junji/` here — wrong dir, or not scaffolded | run from your repo root, or `junji init` then `/junji begin` |
| halts `cost ceiling reached` / `token ceiling reached` | the run hit `--max-cost` / `--max-tokens` | expected — raise the flag (or omit it) to continue |
| `triage halted …` / `triage could not resolve …` | triage (opt-in) couldn't steer anubis to green | read the diagnosis in `RECOVERY.md`; fix the phase plan or gate, then re-run |

When in doubt, run `doctor` (add `--probe`) — it turns most of the above into a
single actionable line.
