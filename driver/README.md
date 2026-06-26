# junji

A thin supervisor that runs a [junji](../skills/junji/SKILL.md) project's phases
through a coding agent and verifies each one **on disk** — never trusting the
agent's self-report. It is the runnable implementation of §9 of the
[junji execution framework](../docs/junji-execution-framework.md).

> Lives at the repo root, outside `skills/`, so it is not published as a skill.

## What it does

Per phase, the supervisor: reads the worklog → picks the first `⬜ pending`
phase (halts on `🔒 gated`) → runs it through a connector → verifies the
**contract** (phase now `✅` + a new commit + the gate exits 0) → appends a
ledger line → continues (auto) or stops (step). See [`CONTEXT.md`](./CONTEXT.md)
for the glossary and [`docs/adr/`](./docs/adr) for decisions.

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

The connector is the only agent-aware code. One implementation sits behind the
trait — `native_acp`: the driver *is* the ACP client, via the `agent-client-protocol`
crate ([ADR-0002](./docs/adr/0002-native-acp-connector.md)). It drives `claude` and
`cursor`. The earlier acpx connector was removed once native covered the workflow
([ADR-0003](./docs/adr/0003-remove-acpx-single-native-connector.md)); the trait
stays so another connector can slot in without touching the supervisor.

## The gate contract

The driver needs a *machine-runnable* gate, but `CONTEXT.md`'s verification bar
is prose. So the gate is an executable:

```
<working-folder>/gate.sh      # exit 0 ⇒ phase passed verification
```

It composes whatever the project needs (fmt, lint, tests, the correctness
oracle). If it is absent, the gate fails closed.

## Install

Install the `junji` binary globally — a release build into `~/.cargo/bin`
(normally already on your PATH). From inside `driver/`:

```bash
./install.sh        # wraps `cargo install --path .`
```

Then call `junji` from anywhere. Re-run `./install.sh` to upgrade;
`cargo uninstall junji` to remove. Prefer a system dir? `cargo build --release &&
sudo install -m 0755 target/release/junji /usr/local/bin/`.

## Usage

Post-install the command is just `junji`; while developing, use `cargo run --` in
its place (the examples below use the latter). See
**[`docs/USAGE.md`](./docs/USAGE.md)** for the full guide — install, **logging
in**, project layout, the gate, the ledger, and troubleshooting. The short
version, run from inside `driver/`:

```bash
# 0. preflight: tools · git · working folder · gate · auth (add --probe for a live auth check)
cargo run -- doctor --working-folder ../.junji/myproject --repo ..

# TUI (default): a live cockpit — phases · recent runs · streaming agent log
cargo run -- run --working-folder ../.junji/myproject --repo .. --agent claude

# run a single phase, then exit (instead of looping to a halt)
cargo run -- run --working-folder ../.junji/myproject --repo .. --once

# proceed through 🔒 gated phases too (the up-front go-ahead for an unattended run)
cargo run -- run --working-folder ../.junji/myproject --repo .. --allow-gated

# headless: stream plain text instead of the TUI (CI / logging)
cargo run -- run --working-folder ../.junji/myproject --repo .. --headless
```

**TUI keys:** `[x]` abort the in-flight phase and halt · `[q]`/`Esc` quit — two
escape hatches, no pacing. The driver runs every phase start to finish until a
halt condition (a 🔒 gated phase without `--allow-gated` · a stall · a red gate ·
done); `--once` stops after a single phase.

**Permissions:** the agent runs `--approve-all` by default (unattended autonomy).
Restrict it with `--permission approve-reads|deny-all`. (Fine-grained per-tool
policy is a future native feature — see
[ADR-0003](./docs/adr/0003-remove-acpx-single-native-connector.md).)

**Agents:** `--agent claude` (default) or `--agent cursor`. The connector speaks
ACP directly in-process; codex/gemini need a native adapter recipe added first
([ADR-0003](./docs/adr/0003-remove-acpx-single-native-connector.md)).

**Model:** `--model <id>` picks the LLM the agent runs — an opaque id (e.g.
`opus`); omit it for the agent's default. The model the session actually runs
shows in the TUI header (`agent · model`) and in every ledger line. A `--model`
the agent doesn't offer **halts the phase before spending a turn**, listing what
it does offer. The driver keeps no model list — the id passes straight through.

**Logging in:** there's no separate driver login — the driver drives an *agent*,
so you log the agent in and the connector reuses it (`claude auth login`, or
`ANTHROPIC_API_KEY`). Verify end-to-end with `cargo run -- doctor … --probe`.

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
- [x] `doctor` preflight (tools · git · working folder · gate · auth) + `--probe` live auth check
- [x] usage + login guide ([`docs/USAGE.md`](./docs/USAGE.md))
- [x] ledger pane (recent runs) + abort a phase mid-run (`[x]`)
- [x] `--permission` modes (over hardcoded `--approve-all`); per-run token totals in the ledger
- [x] `--model <id>` to pick the LLM (opaque pass-through); running model shown in the header + ledger,
      read/set via the ACP `Model` session-config option; unhonorable `--model` halts pre-turn
- [x] actionable `consolidate` hint on Complete (won't auto-run the now-destructive collapse)
- [x] autonomous by default — interactive pacing + gated approval removed; `--allow-gated` / `--once`
      flags, escape-hatch-only TUI ([ADR-0004](./docs/adr/0004-autonomous-by-default.md))
- [x] native ACP connector via the `agent-client-protocol` crate — claude + cursor; **the sole connector**
      since acpx was removed ([ADR-0002](./docs/adr/0002-native-acp-connector.md),
      [ADR-0003](./docs/adr/0003-remove-acpx-single-native-connector.md))
- [x] `native_acp` smoke-validated end-to-end against real `cursor-agent acp` and
      `@agentclientprotocol/claude-agent-acp` (text + stop + session id; cost/tokens for claude)
- [ ] full *phase* run (real edits + gate green) on a real junji project — validation, not code
```
