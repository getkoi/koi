# junji

**junji** drives long, multi-session engineering projects across disposable context windows. It
comes in two halves:

- **The method** — the agent skill in [`skills/junji/SKILL.md`](skills/junji/SKILL.md) (with an
  illustrated [GUIDE](skills/junji/GUIDE.md)) that teaches a coding agent to run a big effort from an
  on-disk working folder (`.junji/`) as durable memory. It is the one skill this repo exports —
  install it into your agent with `npx skills add matheusps/junji`.
- **The driver (`yokai`)** — the Rust CLI in this repo: a thin supervisor that runs a junji project's
  phases through a coding agent and verifies each one **on disk**, never trusting the agent's
  self-report. It is the runnable implementation of junji's
  [autonomous driver](skills/junji/references/autonomous-driver.md). Optional per-phase flow:
  **tengu** (self-correction). Shared ACP port crate: **tori**.

The rest of this README documents **yokai** (the driver).

## What it does

Per phase, the supervisor: reads the worklog → picks the first `⬜ pending`
phase (halts on `🔒 gated`) → runs it through a connector → verifies the
**contract** (phase now `✅` + a new commit + the gate exits 0 + no uncommitted
changes remain) → appends a
ledger line → continues (auto) or stops (step). See [`CONTEXT.md`](./crates/yokai/CONTEXT.md)
for the glossary and [`crates/yokai/docs/adr/`](./crates/yokai/docs/adr) for decisions.

## Architecture

```
main → Supervisor ──(SupervisorEvent)──▶ consumer (headless printer | TUI)
          │
          ├── worklog   parse WORKLOG.md → phases/status/gated     [agent-agnostic]
          ├── gate      run <wf>/gate.sh, exit 0 ⇒ pass            [agent-agnostic]
          ├── vcs       git HEAD before/after ⇒ commit proven      [agent-agnostic]
          ├── ledger    append RunRecord as JSONL                  [agent-agnostic]
          └── connector AgentConnector trait (the port)
                └── native_acp  speaks ACP directly via the Rust SDK (ADR-0002, ADR-0003)
```

The connector is the only agent-aware code; it lives in its own `tori`
workspace crate, shared by the supervisor and tengu
([ADR-0005](./crates/yokai/docs/adr/0005-workspace-split-extract-acp-connector.md)). One
implementation sits behind the trait — `native_acp`: the driver *is* the ACP
client, via the `agent-client-protocol` crate
([ADR-0002](./crates/yokai/docs/adr/0002-native-acp-connector.md)). It drives `claude` and
`cursor`. The earlier acpx connector was removed once native covered the workflow
([ADR-0003](./crates/yokai/docs/adr/0003-remove-acpx-single-native-connector.md)); the trait
stays so another connector can slot in without touching the supervisor.

## The gate contract

The driver needs a *machine-runnable* gate, but `CONTEXT.md`'s verification bar
is prose. So the gate is an executable:

```
.junji/gate.sh                # exit 0 ⇒ phase passed verification
```

It composes whatever the project needs (fmt, lint, tests, the correctness
oracle). If it is absent, the gate fails closed.

## The tengu flow (`--flow tengu`)

The per-phase **flow** is `single-turn` (one agent turn) or `tengu`. With
`--flow tengu` — or `flow: tengu` in `config.yml`, which is the default a new
project's `yokai init` writes — the supervisor runs a **3-act self-correction loop**
per phase ([ADR-0006](./crates/yokai/docs/adr/0006-anubis-self-correction-harness.md)):

- **Plan** — the agent writes the phase plan (`phases/phase-NN-*.md`) and stops
  before implementing.
- **Build** — [`tengu`](./crates/tengu/CONTEXT.md) converges the implementation:
  a coder turn → run the gate (authoritative) + an advisory review **judge** → on
  red, append findings to `FEEDBACK.md` → repeat until green or the iteration
  budget (`--tengu-max-iters`, default 3). The judge can *veto* convergence but
  never grant it — only the gate decides green.
- **Seal** — the agent compacts the worklog and makes the one commit.

`not-converged` halts before Seal; the on-disk contract check is unchanged and
stays the arbiter. tengu is a standalone workspace crate
([ADR-0005](./crates/yokai/docs/adr/0005-workspace-split-extract-acp-connector.md)) and ships
its own `tengu` binary you can run on **any** repo, junji or not:

```bash
tengu run --repo . --spec task.md --sensor 'bash scripts/golden.sh' --judge --max-iters 3
```

## Recovery (a last look before halt)

A *remediable* post-phase halt can be resolved by **one bounded, re-verified agent
turn** instead of stopping for a human
([ADR-0010](./crates/yokai/docs/adr/0010-recovery-last-look-before-halt.md)). Recovery is
supervisor-level, orthogonal to the flow, and never relaxes the contract — it may
extend budget, but **only the gate + git say "done."** Two modes, by gate state:

- **repair** (on by default) — gate **green**, deliverable left uncommitted (marked
  `✅` with no commit, or a dirty tree): a scoped turn commits it (a new commit,
  never `--amend`), then the contract is re-verified on disk. This is the halt that
  used to read "marked done but produced no commit."
- **triage** (opt-in) — tengu Build **didn't converge**: a read-only turn reads
  `FEEDBACK.md` and grants **one** more steered tengu run (diagnosis injected as a
  guide) or halts with a diagnosis. Never writes `FEEDBACK.md`; never declares done.

Both are conservative, bounded by `max_grants` (default 1) and an optional run-wide
cost ceiling (`--max-cost <usd>` / `--max-tokens <n>`, summed from the ledger and
checked pre-turn), and leave an append-only `RECOVERY.md` note + a ledger row. Tune
in a `recovery:` block in `config.yml`:

```yaml
recovery:
  repair: true      # commit a left-behind deliverable when the gate is green (default on)
  triage: false     # grant one steered tengu re-run on non-convergence (opt-in)
  model:            # opaque pass-through; omitted ⇒ reuse the phase model
  max_grants: 1     # hard cap on recovery turns per phase
```

`recovery.repair: false` restores the old unconditional halt.

## Install

Install the `yokai` binary globally — a release build into `~/.cargo/bin`
(normally already on your PATH). From the repo root:

```bash
./install.sh        # wraps `cargo install --path crates/yokai`
```

Then call `yokai` from anywhere. Re-run `./install.sh` to upgrade;
`cargo uninstall yokai` to remove. Prefer a system dir? `cargo build --release &&
sudo install -m 0755 target/release/yokai /usr/local/bin/`.

## Usage

Post-install, run `yokai` from your repo root (where `.junji/` lives) — it defaults the working
folder to `.junji/` and the repo to the current directory, so the common case takes **no flags**.
See **[`docs/USAGE.md`](./docs/USAGE.md)** for the full guide — install, **logging in**, project
layout, the gate, the ledger, and troubleshooting. The short version:

```bash
# new project? a config wizard — writes .junji/config.yml (+ a CONTEXT stub), then run /junji begin
yokai init                  # add --yes (or run with no TTY) to take defaults non-interactively

# preflight: tools · git · working folder · gate · auth (add --probe for a live auth check)
yokai doctor

# TUI (default): a live cockpit — phases · recent runs · an agent stream attributed
# by phase → act → iteration (ADR-0008), with purposeful motion
yokai run

# run a single phase, then exit (instead of looping to a halt)
yokai run --once

# proceed through 🔒 gated phases too (the up-front go-ahead for an unattended run)
yokai run --allow-gated

# headless: stream plain text instead of the TUI (CI / logging)
yokai run --headless

# the tengu flow: 3-act self-correction per phase (Plan → Build[tengu] → Seal) — see "The tengu flow"
yokai run --flow tengu
```

Developing the driver itself? Swap `yokai` for `cargo run -p yokai --` from the repo root — it
defaults the working folder to `./.junji` and the repo to `.`, e.g. `cargo run -p yokai -- run`.

**TUI keys:** `[w]` window switch — cycle the body between the cockpit and a **sessions**
view (every session a phase spawned — Plan/Build/Seal turns — grouped under the phase, each with its own
context bar) · `[t]` theme — cycle the palette (dark ↔ light;
the frame cross-fades smoothly) · `[x]` abort the in-flight phase and halt ·
`[q]`/`Esc` quit — escape hatches and reframes, no pacing. The driver runs every phase start to finish
until a halt condition (a 🔒 gated phase without `--allow-gated` · a stall · a red gate ·
done); `--once` stops after a single phase.

**Permissions:** the agent runs `--approve-all` by default (unattended autonomy).
Restrict it with `--permission approve-reads|deny-all`. (Fine-grained per-tool
policy is a future native feature — see
[ADR-0003](./crates/yokai/docs/adr/0003-remove-acpx-single-native-connector.md).)

**Agents:** `--agent claude` (default) or `--agent cursor`. The connector speaks
ACP directly in-process; codex/gemini need a native adapter recipe added first
([ADR-0003](./crates/yokai/docs/adr/0003-remove-acpx-single-native-connector.md)).

**Model:** `--model <id>` picks the LLM the agent runs — an opaque id (e.g.
`opus`); omit it for the agent's default. The model the session actually runs
shows in the TUI header (`agent · model`) and in every ledger line. A `--model`
the agent doesn't offer **halts the phase before spending a turn**, listing what
it does offer. The driver keeps no model list — the id passes straight through.
`yokai init` goes one better: it asks the agent for its real model menu (opening a
no-cost session) and lets you pick one — each shown with the context window it
exposes — instead of guessing the id.

**Effort:** `--effort <level>` sets the agent's reasoning level — opaque and
agent-supplied just like `--model` (it's ACP's `ThoughtLevel` config option); a level
the agent doesn't offer halts the phase before spending a turn. Omit for the agent's
default.

**Flow:** `--flow single-turn|tengu` picks the per-phase implementation strategy
(see "The tengu flow"). Omit to use `config.yml`; with no config the fallback is
`single-turn`.

**Config (`config.yml`):** `yokai init` writes `.junji/config.yml` (`agent`, `model`,
`effort`, `flow`, `permission`) and, for the tengu flow, `.junji/tengu.yml`
(`max_iters`, `judge`, `judge_model`, `guides`). An optional `recovery:` block
(`repair`, `triage`, `model`, `max_grants` — see "Recovery") tunes the last-look
behavior. `run` and `doctor` read them; precedence is **flag > `config.yml` >
built-in default**. Per-run choices (`--once`, `--headless`, `--allow-gated`,
`--max-cost`, `--max-tokens`) are flags only, never persisted
([ADR-0007](./crates/yokai/docs/adr/0007-init-config-wizard-and-begin-reconnaissance.md)).

**Logging in:** there's no separate driver login — the driver drives an *agent*,
so you log the agent in and the connector reuses it (`claude auth login`, or
`ANTHROPIC_API_KEY`). Verify end-to-end with `cargo run -p yokai -- doctor … --probe`.

The connector drives the agent's own ACP adapter (Claude via the
`@agentclientprotocol/claude-agent-acp` npm package — needs Node; Cursor via its
native `cursor-agent acp` — no extra install). You need a git repo with a junji
working folder; `doctor` preflights the agent's path and auth.

## Status

- [x] agent-agnostic core: worklog parse, gate, vcs, ledger
- [x] `AgentConnector` trait + native ACP connector
- [x] supervisor loop with contract verification + halt/stall guards
- [x] headless runner (`--headless`)
- [x] ratatui TUI: live phase list + agent stream + ledger pane — a read-only cockpit (`[x]`/`[q]` only)
- [x] attributed agent stream — every line tied to its phase → **act** (Plan/Build/Seal) → iteration by a
      colour-keyed rail + banners, the agent's prose split from tengu instrumentation (sensors/judge), the
      live context in the pane title; a dedicated **live context-window gauge** strip (green→amber→red, per
      model, eased) that fills live for agents emitting ACP `usage_update` (claude) and otherwise shows the
      model's **declared** window with an honest agent-named "no live usage" note (cursor); a **`[w]`**
      sessions view showing **every session** a phase spawned (Plan, each Build coder/judge iteration, Seal),
      grouped under the phase with its own context bar, persisted per-turn to `sessions.jsonl`
      ([ADR-0009](./crates/yokai/docs/adr/0009-per-session-records-and-the-sessions-view.md)); a swappable **`[t]`** theme
      (dark · light, each carrying its own background for legibility on any terminal, switched with a smooth
      palette cross-fade); purposeful tachyonfx motion (act-banner sweeps, verify/halt header flash,
      running-row pulse, view-switch sweep)
      ([ADR-0008](./crates/yokai/docs/adr/0008-attributed-tui-stream-and-effects.md))
- [x] `init` is a config **wizard** (inquire): writes `.junji/config.yml` (+ `tengu.yml`) and a CONTEXT stub
      for `/junji begin`; `--yes`/flags/no-TTY run it non-interactively ([ADR-0007](./crates/yokai/docs/adr/0007-init-config-wizard-and-begin-reconnaissance.md))
- [x] per-project config — `config.yml`/`tengu.yml` resolved flag > file > default; `--flow` replaces the
      `--tengu` boolean; `--effort` added (ACP `ThoughtLevel`, opaque like `--model`) ([ADR-0007](./crates/yokai/docs/adr/0007-init-config-wizard-and-begin-reconnaissance.md))
- [x] `doctor` preflight (tools · git · working folder · config · gate · auth) + `--probe` live auth check
- [x] usage + login guide ([`docs/USAGE.md`](./docs/USAGE.md))
- [x] ledger pane (recent runs) + abort a phase mid-run (`[x]`)
- [x] `--permission` modes (over hardcoded `--approve-all`); per-run token totals in the ledger
- [x] `--model <id>` to pick the LLM (opaque pass-through); running model shown in the header + ledger,
      read/set via the ACP `Model` session-config option; unhonorable `--model` halts pre-turn
- [x] actionable `consolidate` hint on Complete (won't auto-run the now-destructive collapse)
- [x] autonomous by default — interactive pacing + gated approval removed; `--allow-gated` / `--once`
      flags, escape-hatch-only TUI ([ADR-0004](./crates/yokai/docs/adr/0004-autonomous-by-default.md))
- [x] native ACP connector via the `agent-client-protocol` crate — claude + cursor; **the sole connector**
      since acpx was removed ([ADR-0002](./crates/yokai/docs/adr/0002-native-acp-connector.md),
      [ADR-0003](./crates/yokai/docs/adr/0003-remove-acpx-single-native-connector.md))
- [x] `native_acp` smoke-validated end-to-end against real `cursor-agent acp` and
      `@agentclientprotocol/claude-agent-acp` (text + stop + session id; cost/tokens for claude)
- [x] recovery — a last look before halt: **repair** (default-on; commits a left-behind deliverable when the
      gate is green) + **triage** (opt-in; grants one steered tengu re-run on non-convergence, re-verified on
      disk, never trusting `converged`); a `recovery:` config block, an append-only `RECOVERY.md`, and a
      run-wide `--max-cost`/`--max-tokens` cost ceiling checked pre-turn
      ([ADR-0010](./crates/yokai/docs/adr/0010-recovery-last-look-before-halt.md))
- [ ] full *phase* run (real edits + gate green) on a real junji project — validation, not code
```
