# mugen

**mugen** is the project: a framework for driving long, multi-session engineering projects across
disposable context windows. It ships as:

- **junji** — the method skill in [`skills/junji/SKILL.md`](skills/junji/SKILL.md) (with an
  illustrated [GUIDE](skills/junji/GUIDE.md)) that teaches a coding agent to run a big effort from an
  on-disk working folder (`.mugen/`) as durable memory. Install it with
  `npx skills add matheusps/mugen`.
- **yokai** — the Rust driver CLI: a thin supervisor that runs a junji project's phases through a
  coding agent and verifies each one **on disk**, never trusting the agent's self-report. Optional
  per-phase implementation harnesses: **oni** (Plan → Implement), **tengu** (self-correction),
  and **amabie** (recovery). Shared ACP port crate: **tori**. Turn prompts live in each harness
  under `crates/*/prompts/`.

The rest of this README documents **yokai** (the driver).

## What it does

Per phase, the supervisor: reads the worklog → picks the first `⬜ pending`
phase (halts on `🔒 gated`) → runs it through the selected harness → verifies the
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
          └── flow / recovery
                ├── oni     Plan → Implement ───────────┐
                ├── tengu   Plan → Build loop → Seal ───┤
                └── amabie  repair | triage ────────────┤
                                                       └── tori::AgentConnector
                                                             └── native_acp (Rust ACP client)
```

The connector is the only agent-aware code; it lives in its own `tori`
workspace crate, shared by the supervisor, oni, tengu, and amabie
([ADR-0005](./crates/yokai/docs/adr/0005-workspace-split-extract-acp-connector.md)). One
implementation sits behind the trait — `native_acp`: the driver *is* the ACP
client, via the `agent-client-protocol` crate
([ADR-0002](./crates/yokai/docs/adr/0002-native-acp-connector.md)). It drives `claude`,
`cursor`, and `opencode`. The earlier acpx connector was removed once native covered the workflow
([ADR-0003](./crates/yokai/docs/adr/0003-remove-acpx-single-native-connector.md)); the trait
stays so another connector can slot in without touching the supervisor.

## The gate contract

The driver needs a *machine-runnable* gate, but `CONTEXT.md`'s verification bar
is prose. So the gate is an executable:

```
.mugen/gate.sh                # exit 0 ⇒ phase passed verification
```

It composes whatever the project needs (fmt, lint, tests, the correctness
oracle). If it is absent, the gate fails closed.

## Implementation harnesses (`--flow oni|tengu`)

The per-phase **flow** selects one of two independent harnesses. Neither declares a
phase done — yokai always checks the contract afterward. Each harness owns its
[turn prompts](./CONTEXT-MAP.md#turn-prompts).

- **`oni`** — Plan → Implement (two `oni::run` Turns). Fast path; no self-correction loop
  ([ADR-0018](./crates/yokai/docs/adr/0018-oni-flow-plan-implement.md)).
- **`tengu`** — Plan → Build → Seal. Build is the self-correction loop
  ([ADR-0006](./crates/yokai/docs/adr/0006-anubis-self-correction-harness.md)).

With `--flow tengu` — or `flow: tengu` in `config.yml`, which is the default a new
project's `mugen init` writes — the supervisor runs the 3-act loop per phase:

- **Plan** — the agent writes the phase plan (`phases/phase-NN-*.md`) and stops
  before implementing.
- **Build** — [`tengu`](./crates/tengu/CONTEXT.md) converges the implementation:
  a coder turn → run the gate (authoritative) + an advisory review **judge** → on
  red, append findings to `FEEDBACK.md` → repeat until green or the iteration
  budget (`--tengu-max-iters`, default 3). The judge can *veto* convergence but
  never grant it — only the gate decides green.
- **Seal** — the agent compacts the worklog and makes the one commit.

`not-converged` halts before Seal; the on-disk contract check is unchanged and
stays the arbiter. tengu ships its own binary for any repo:

```bash
tengu run --repo . --spec task.md --sensor 'bash scripts/golden.sh' --judge --max-iters 3
```

The no-config fallback is `oni`; the old `single-turn` spelling is intentionally
rejected. Oni's CLI still runs one opaque `--spec` Turn (the Plan/Implement prompts
are for yokai):

```bash
oni run --repo . --spec task.md
```

## Recovery (Amabie)

A *remediable* post-phase halt can be resolved by **one bounded, re-verified agent
turn** instead of stopping for a human
([ADR-0010](./crates/yokai/docs/adr/0010-recovery-last-look-before-halt.md),
[ADR-0017](./crates/yokai/docs/adr/0017-amabie-recovery-harness.md)). Yokai classifies;
**amabie** runs the recovery Turn. Never relaxes the contract — only the gate + git
say "done." Two modes, by gate state:

- **repair** (on by default) — gate **green**, tree still dirty (marked
  `✅` with no commit, or contract-attributed dirty paths): a scoped turn restores a
  clean tree — commit a left-behind deliverable, or gitignore + `git rm --cached`
  regenerable noise (never discard product source) — then the contract is re-verified
  on disk ([ADR-0022](./crates/yokai/docs/adr/0022-repair-clean-tree-and-gate-dirty-attribution.md)).
  Paths the supervisor’s own gate run just dirtied do not count. Success is ledgered as
  `resolved`.
- **triage** (opt-in) — tengu Build **didn't converge**: a read-only turn reads
  `FEEDBACK.md` and grants **one** more steered tengu run (diagnosis injected as a
  guide) or halts with a diagnosis. Never writes `FEEDBACK.md`; never declares done.

Both are conservative, bounded by `max_grants` (default 1) and an optional run-wide
cost ceiling (`--max-cost <usd>` / `--max-tokens <n>`, summed from the ledger and
checked pre-turn), and leave an append-only `RECOVERY.md` note + a ledger row. Tune
in a `recovery:` block in `config.yml`:

```yaml
recovery:
  repair: true      # restore a clean tree when the gate is green (default on)
  triage: false     # grant one steered tengu re-run on non-convergence (opt-in)
  model:            # opaque pass-through; omitted ⇒ reuse the phase model
  max_grants: 1     # hard cap on recovery turns per phase
```

`recovery.repair: false` restores the old unconditional halt.

```bash
amabie run --mode repair --phase P0 --dirty leftover.txt
amabie run --mode triage --phase P0 --feedback .mugen/FEEDBACK.md
```

## Install

Install the `yokai` binary globally — a release build into `~/.cargo/bin`
(normally already on your PATH). From the repo root:

```bash
./install.sh        # wraps `cargo install --path crates/yokai`
```

`install.sh` installs the product setup CLI (`mugen`), the fail-fast runner
(`yokai`), and the worktree helper (`shinju` / `sj`). Install the standalone
harness CLIs separately when needed:

```bash
cargo install --path crates/oni
cargo install --path crates/tengu
```

For `shinju` to `cd` into the new worktree, source the shell helpers once:

```bash
source ~/.cargo/bin/shinju.sh   # after ./install.sh
```

Then call `mugen` / `yokai` / `shinju` from anywhere. Re-run `./install.sh` to upgrade;
`cargo uninstall mugen && cargo uninstall yokai && cargo uninstall shinju` to remove. Prefer a system dir?
`cargo build --release && sudo install -m 0755 target/release/mugen /usr/local/bin/ &&
sudo install -m 0755 target/release/yokai /usr/local/bin/ &&
sudo install -m 0755 target/release/shinju /usr/local/bin/ &&
sudo install -m 0755 target/release/sj /usr/local/bin/`.

Post-install, from your repo root (where `.mugen/` lives): `mugen init`, then
`/junji begin`, then `yokai` — it defaults the working folder to `./.mugen` and the
repo to `.`. Developing locally? `cargo run -p mugen --` / `cargo run -p yokai --`.

Step-by-step walkthroughs (greenfield, existing repos, Apple / Docker sandboxes):
[`docs/tutorials/`](./docs/tutorials/README.md).

For the method skill (separate from the CLI):

```bash
npx skills add matheusps/mugen
```

## Quick start

```bash
./install.sh
mugen init                 # wizard → .mugen/run/config.yml + .mugen/sandbox.yml
# in your coding agent:
/junji begin               # scaffold the working folder
/junji plan                # from your RFC/ADR/PRD/idea
/junji refine
mugen doctor --probe
yokai                      # drive phases (gated phases allowed)
```

See [`docs/USAGE.md`](docs/USAGE.md) for the full driver manual and
[`skills/junji/GUIDE.md`](skills/junji/GUIDE.md) for the method.

## Repo layout

- `skills/junji/` — the **junji** method skill
- `crates/yokai/` — driver binary + ADRs
- `crates/oni/` — one-turn implementation harness
- `crates/tengu/` — self-correction harness
- `crates/shinju/` — worktree CLI (`shinju` / `sj`)
- `crates/tori/` — ACP connector port
- `site/` — marketing site (product brand **mugen**)
- `docs/` — USAGE + system ADRs (`.mugen/` convention)

## Naming (ADR-0012–0014)

| Name | Role |
|------|------|
| **mugen** | Project / product / repo / brand |
| **junji** | Method skill + `.mugen/` working folder |
| **yokai** | Driver CLI |
| **oni** | One-turn implementation harness |
| **tengu** | Self-correction implementation harness |
| **shinju** | Supporting worktree CLI (`sj`) |
| **tori** | Shared ACP connector crate |
