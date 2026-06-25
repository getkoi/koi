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
                ├── acpx        acpx <agent> exec --format json …    (Node middleman; ADR-0001)
                └── native_acp  speaks ACP directly via the Rust SDK (ADR-0002)
```

The connector is the only agent-aware code. Two implementations sit behind the
trait — `acpx` (a Node headless ACP client; [ADR-0001](./docs/adr/0001-acpx-connector.md))
and `native_acp` (the driver *is* the ACP client, via the `agent-client-protocol`
crate; [ADR-0002](./docs/adr/0002-native-acp-connector.md)) — chosen at run time
with `--connector`. `native_acp` is the default (smoke-validated against real
claude + cursor); acpx is the fallback (`--connector acpx`).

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

# TUI (default): a live cockpit — phases · recent runs · streaming agent log · controls
cargo run -- run --working-folder ../.junji/myproject --repo .. --agent claude

# start in auto mode (toggle at runtime with [a])
cargo run -- run --working-folder ../.junji/myproject --repo .. --auto

# headless: stream plain text instead of the TUI (CI / logging)
cargo run -- run --working-folder ../.junji/myproject --repo .. --headless --auto
```

**TUI keys:** `[space]` advance one phase · `[a]` toggle auto/step · `[x]` abort
the in-flight phase (leaves it pending) · `[g]` approve a 🔒 gated phase ·
`[q]`/`Esc` quit. Step mode (default) pauses between phases; auto runs until a
halt condition (gated / stall / red gate / done).

**Permissions:** the agent runs `--approve-all` by default (unattended autonomy).
Restrict it with `--permission approve-reads|deny-all` or a fine-grained
`--policy-file <acpx-policy.json>` (acpx connector only).

**Connector:** `--connector native` (default) speaks ACP directly in-process —
`claude` and `cursor`. `--connector acpx` falls back to the acpx Node CLI (and is
required for `--policy-file`, codex, and gemini)
([ADR-0002](./docs/adr/0002-native-acp-connector.md)).

**Logging in:** there's no separate driver login — the driver drives an *agent*,
so you log the agent in and acpx reuses it (`claude auth login`, or
`ANTHROPIC_API_KEY`). Verify end-to-end with `cargo run -- doctor … --probe`.

The default `--connector native` path drives the agent's own ACP adapter (Claude
via the `@agentclientprotocol/claude-agent-acp` npm package, Cursor via its native
`cursor-agent acp` — no extra install). `--connector acpx` instead needs `acpx` on
PATH (`npm i -g acpx`) and is the fallback for `--policy-file`, codex, and gemini.
Either way you need a git repo with a junji working folder; `doctor` currently
preflights the acpx path.

## Status

- [x] agent-agnostic core: worklog parse, gate, vcs, ledger
- [x] `AgentConnector` trait + acpx connector
- [x] supervisor loop with contract verification + halt/stall guards
- [x] headless runner (`--headless`)
- [x] ratatui TUI: auto/step toggle, live phase list + agent stream, gated approval
- [x] acpx NDJSON mapping validated against a real run (ADR-0001); cost + tokens captured
- [x] `doctor` preflight (tools · git · working folder · gate · auth) + `--probe` live auth check
- [x] usage + login guide ([`docs/USAGE.md`](./docs/USAGE.md))
- [x] ledger pane (recent runs) + abort a phase mid-run (`[x]`)
- [x] `--permission` / `--policy-file` (over hardcoded `--approve-all`); per-run token totals in the ledger
- [x] actionable `consolidate` hint on Complete (won't auto-run the now-destructive collapse)
- [x] native ACP connector (`--connector native`) via the `agent-client-protocol` crate — claude + cursor
      behind the same trait; **now the default**, acpx retained as the `--connector acpx` fallback
      ([ADR-0002](./docs/adr/0002-native-acp-connector.md))
- [ ] end-to-end live run of the driver against a real junji project — needs an agent on PATH, a real junji
      project, and spend; it's validation, not code
- [x] `native_acp` smoke-validated end-to-end against real `cursor-agent acp` and
      `@agentclientprotocol/claude-agent-acp` (text + stop + session id; cost/tokens for claude)
- [ ] full *phase* run (real edits + gate) on `--connector native`, then flip the default (ADR-0002 gate)
```
