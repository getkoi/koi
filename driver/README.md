# paced-driver

A thin supervisor that runs a [paced](../skills/paced/SKILL.md) project's phases
through a coding agent and verifies each one **on disk** — never trusting the
agent's self-report. It is the runnable implementation of §9 of the
[paced execution framework](../docs/paced-execution-framework.md).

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
          ├── gate      run .paced/gate.sh, exit 0 ⇒ pass          [agent-agnostic]
          ├── vcs       git HEAD before/after ⇒ commit proven      [agent-agnostic]
          ├── ledger    append RunRecord as JSONL                  [agent-agnostic]
          └── connector AgentConnector trait (the port)
                └── acpx   acpx <agent> exec --format json …       (only agent-aware code)
```

The connector is the only agent-aware code. acpx is the first implementation
(see [ADR-0001](./docs/adr/0001-acpx-connector.md)); a native headless connector
can drop in behind the same trait later.

## The gate contract

The driver needs a *machine-runnable* gate, but `CONTEXT.md`'s verification bar
is prose. So the gate is an executable:

```
<working-folder>/.paced/gate.sh      # exit 0 ⇒ phase passed verification
```

It composes whatever the project needs (fmt, lint, tests, the correctness
oracle). If it is absent, the gate fails closed.

## Usage

See **[`docs/USAGE.md`](./docs/USAGE.md)** for the full guide — install,
**logging in**, project layout, the gate, the ledger, and troubleshooting. The
short version, run from inside `driver/`:

```bash
# 0. preflight: tools · git · working folder · gate · auth (add --probe for a live auth check)
cargo run -- doctor --working-folder ../specs/myproject --repo ..

# TUI (default): a live cockpit — phases · recent runs · streaming agent log · controls
cargo run -- run --working-folder ../specs/myproject --repo .. --agent claude

# start in auto mode (toggle at runtime with [a])
cargo run -- run --working-folder ../specs/myproject --repo .. --auto

# headless: stream plain text instead of the TUI (CI / logging)
cargo run -- run --working-folder ../specs/myproject --repo .. --headless --auto
```

**TUI keys:** `[space]` advance one phase · `[a]` toggle auto/step · `[x]` abort
the in-flight phase (leaves it pending) · `[g]` approve a 🔒 gated phase ·
`[q]`/`Esc` quit. Step mode (default) pauses between phases; auto runs until a
halt condition (gated / stall / red gate / done).

**Permissions:** the agent runs `--approve-all` by default (unattended autonomy).
Restrict it with `--permission approve-reads|deny-all` or a fine-grained
`--policy-file <acpx-policy.json>`.

**Logging in:** there's no separate driver login — the driver drives an *agent*,
so you log the agent in and acpx reuses it (`claude auth login`, or
`ANTHROPIC_API_KEY`). Verify end-to-end with `cargo run -- doctor … --probe`.

Requires `acpx` on PATH (`npm i -g acpx`) and a git repo with a paced working
folder — `doctor` checks both.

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
- [ ] end-to-end live run of the driver against a real paced project — needs acpx on PATH, a real paced
      project, and spend; it's validation, not code
```
