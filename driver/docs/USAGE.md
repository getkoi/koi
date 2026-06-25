# Using junji

A practical guide: install it, **log in**, point it at a junji project, and run.
For *what it is* and *why*, see [`../README.md`](../README.md), the
[glossary](../CONTEXT.md), and [ADR-0001](./adr/0001-acpx-connector.md).

> **Connector (ADR-0002):** the default is now **`native_acp`**, which speaks ACP
> directly — for `claude` and `cursor` you just need the agent installed and logged
> in (no acpx). The `acpx` steps below apply to the `--connector acpx` fallback
> (still required for `--policy-file`, `codex`, and `gemini`); a native-first
> rewrite of this guide is pending.

The fastest path to a green light:

```bash
npm i -g acpx                 # 1. (only for --connector acpx) the fallback client
claude auth login            # 2. log the agent in (see "Logging in" below)
./install.sh                 # 3. build + install the `junji` CLI globally
junji doctor \
    --working-folder ../.junji/myproject --repo .. --probe   # 4. verify everything
```

If `doctor --probe` ends in `✓ ready`, you're done — skip to [Running](#running).

---

## Prerequisites

| Tool | Why | Check |
|------|-----|-------|
| **Rust** (cargo) | builds the driver | `cargo --version` |
| **Node.js 18+** | acpx's per-agent adapters run on Node | `node --version` |
| **acpx** | the headless client the driver shells out to | `acpx --version` |
| **git** | the driver proves each phase committed | `git --version` |
| **an agent** | does the actual work — Claude Code by default | `claude --version` |

`doctor` checks all of these for you (next section) — you don't have to eyeball them.

Install acpx once, globally:

```bash
npm i -g acpx
```

> The driver is written in Rust but depends on a Node runtime because acpx and
> its adapters are Node packages — see [ADR-0001](./adr/0001-acpx-connector.md).

---

## Install

Install the CLI once so `junji` is on your PATH:

```bash
./install.sh
```

`install.sh` wraps `cargo install --path .` — it release-builds and drops the
`junji` binary in `~/.cargo/bin` (normally already on PATH), so you can run it
from any directory. Re-run it to upgrade; `cargo uninstall junji` removes it.

- **Develop without installing:** use `cargo run --` in place of `junji` (e.g.
  `cargo run -- doctor …`). Every example below works either way.
- **Prefer a system path?** `cargo build --release`, then
  `sudo install -m 0755 target/release/junji /usr/local/bin/`.

---

## Logging in

**There is no separate "driver login."** The driver drives an *agent*; you log
into the **agent**, and acpx reuses those credentials. The chain:

```
junji ──▶ acpx ──▶ agent adapter (npx) ──▶ Claude Code ──▶ its own stored login
```

So "logging into the driver" means **logging Claude Code in**. Three ways, pick one:

| Method | Command | When |
|--------|---------|------|
| **Interactive OAuth** | `claude auth login` | normal dev machine — easiest |
| **Long-lived token** | `claude setup-token` | unattended / shared machine (needs a Claude subscription) |
| **API key** | `export ANTHROPIC_API_KEY=sk-…` | CI, or you already use console.anthropic.com |

Check the agent's own view of its auth state any time:

```bash
claude auth status
```

> **Log in *before* you run.** The driver invokes acpx with `--auth-policy fail`,
> so an unauthenticated run **fails fast** instead of hanging on a login prompt
> (correct for unattended autonomy, but it means "not logged in" looks like an
> immediate halt). `doctor --probe` turns that into a clear message.

### Verify your login end-to-end

Credentials live *inside* the agent's adapter, so the only honest check is a real
round-trip. `doctor --probe` does one tiny capped agent turn (a fraction of a cent):

```bash
junji doctor --working-folder ../.junji/myproject --repo .. --probe
# …
# ✓ auth probe    claude responded (~$0.0003)
```

### Other agents

acpx also drives `codex`, `cursor`, `gemini`, and more — select one with
`--agent <name>`. Each authenticates with **its own** CLI or API key (e.g.
`codex login` / `OPENAI_API_KEY`), exactly as above but for that tool. The driver
itself doesn't change.

---

## `doctor` — preflight before you burn a turn

Run it first, every time you set up a new project or machine. It checks the tools,
that `--repo` is a git repo, that the working folder has its files, and that the
gate exists — then prints an actionable checklist and exits non-zero if anything
required is missing.

```bash
junji doctor --working-folder ../.junji/myproject --repo ..
```

```
junji doctor — ../.junji/myproject

✓ node           v22.22.3
✓ acpx           0.11.2
✓ git            git version 2.50.1
✓ git repo       ..
✓ working folder ../.junji/myproject
✓ worklog        7 phases, 4 pending
✓ how-we-work    ../.junji/myproject/HOW-WE-WORK.md
✓ gate           ../.junji/myproject/gate.sh
⚠ auth           no ANTHROPIC_API_KEY — acpx reuses claude's own login …
✓ ready
  auth is not verified end-to-end — run `doctor --probe` to confirm a real login
```

`✗` = required, fix it. `⚠` = it'll run, but expect trouble (e.g. a missing gate
fails closed, so every phase halts red). Add `--probe` to also confirm auth live.

---

## The project the driver expects

The driver reads a **junji working folder** — it does not create one. Scaffold it
with the [`junji`](../../skills/junji/SKILL.md) skill (`/junji bootstrap`); the
driver expects this shape:

```
.junji/myproject/        # git-committed durable memory — one subfolder per project
├── WORKLOG.md          # ordered phase list with ⬜ 🟡 ✅ status + 🔒 gated markers (required)
├── HOW-WE-WORK.md      # the per-phase playbook the agent is told to read (strongly recommended)
├── CONTEXT.md          # glossary / domain language
├── phases/             # per-phase plans
├── gate.sh             # the verification gate — exit 0 ⇒ phase passed (you write this)
└── ledger.jsonl        # the run ledger — the driver appends here (auto-created)
```

### The gate (`gate.sh`)

The driver needs a **machine-runnable** verdict on "is this phase actually done."
That's `gate.sh`: it runs in the repo, and **exit 0 means the phase passed**. It
composes whatever your project's verification bar requires. If it's missing, the
gate **fails closed** and every phase halts red.

```bash
#!/usr/bin/env bash
# .junji/myproject/gate.sh — exit 0 ⇒ phase verified.
set -euo pipefail
cargo fmt --check
cargo clippy -- -D warnings
cargo test
./.junji/myproject/oracle.sh   # your correctness check, if any
```

The driver runs it via `bash`, so the execute bit is optional.

---

## Running

From inside `driver/` (so `--repo ..` points at the repo root):

```bash
# TUI (default): a live cockpit — phases · streaming agent log · controls
junji run --working-folder ../.junji/myproject --repo .. --agent claude

# start in auto mode (toggle at runtime with [a])
junji run --working-folder ../.junji/myproject --repo .. --auto

# headless: stream plain text instead of the TUI (CI / logging)
junji run --working-folder ../.junji/myproject --repo .. --headless --auto
```

During development you can swap `junji` for `cargo run --` (e.g.
`cargo run -- run --working-folder …`).

**Step mode is the default** — the driver pauses between phases so you can watch
one land before releasing the next. Auto mode runs until a halt condition: a
🔒 gated phase, a stall, a red gate, or completion.

### TUI controls

| Key | Action |
|-----|--------|
| `space` | advance one phase (step mode) |
| `a` | toggle auto / step |
| `x` | abort the in-flight phase — kills the agent, leaves the phase pending (re-run with `space`) |
| `g` | approve the pending 🔒 gated phase and run it |
| `q` / `Esc` | quit (kills the in-flight agent run) |

The left side of the cockpit shows the **phases** over a **recent runs** pane fed
by the ledger (outcome · cost · tokens); the header tracks cumulative cost + tokens.

### What "done" means

The driver **never trusts the agent's self-report.** After each phase it checks
the on-disk contract — the phase is marked `✅`, a **new commit** exists, and the
**gate exits 0** — and only then advances. A confident "I'm done" with a red gate
is not done.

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
| `--policy-file <acpx-policy.json>` | a fine-grained acpx permission policy (overrides `--permission`) |

```bash
cargo run -- run --working-folder ../.junji/myproject --repo .. \
    --policy-file ./driver-policy.json
```

The policy file is acpx's own `--policy` format (`autoApprove`, `autoDeny`,
`escalate`, `defaultAction`). Because the driver is headless, anything that would
need an interactive prompt is denied rather than left hanging.

## The run ledger

Every phase run appends one JSON line to the working folder's `ledger.jsonl` — the durable audit
trail of an unattended run. Read it with `jq`:

```bash
# cost + outcome per phase
jq -r '"\(.phase)  gate=\(.gate_passed)  commit=\(.commit_made)  $\(.cost_usd // 0)"' \
   ../.junji/myproject/ledger.jsonl

# total spend
jq -s 'map(.cost_usd // 0) | add' ../.junji/myproject/ledger.jsonl
```

Each line carries: `phase`, `agent`, `session_id`, `turns`, `cost_usd`,
`gate_passed`, `advanced`, `commit_made`, `head_before`, `head_after`,
`ended_at_unix`.

> At project end, `/junji consolidate` collapses the working folder into the final
> spec and **removes the folder** — including this ledger. Copy it out first if you
> want the audit trail to live outside git history.

---

## Troubleshooting

| Symptom | Cause | Fix |
|---------|-------|-----|
| `spawning 'acpx' … is acpx installed?` | acpx not on PATH | `npm i -g acpx`; re-run `doctor` |
| halts immediately, agent "reported an error" | not logged in (`--auth-policy fail`) | `claude auth login`; confirm with `doctor --probe` |
| every phase halts **gate red** | `gate.sh` missing (fails closed) or genuinely failing | add/fix `gate.sh`; run it by hand to see why |
| `marked done but produced no commit` | agent edited but didn't commit | the phase playbook (`HOW-WE-WORK.md`) must tell the agent to commit |
| `made no progress in 2 runs` (stall) | the phase is too big or ambiguous | split it (`/junji refine`) or fix the phase plan, then re-run |
| run pauses on a 🔒 phase | gated — needs a human | review, then press `g` (TUI) to approve |
| `doctor` says working folder not found | no junji project there | `/junji bootstrap`, or fix `--working-folder` |

When in doubt, run `doctor` (add `--probe`) — it turns most of the above into a
single actionable line.
