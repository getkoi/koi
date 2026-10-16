# koi

Koi is a framework for carrying engineering work across coding-agent sessions. The **Junji** method
keeps plans, decisions and progress in your repository. **Yokai** optionally automates execution and
verifies the results. Koi is the product umbrella and `.koi/` convention; there is no Koi executable.

## Start with Junji

Install the free method skill in your coding agent:

```bash
npx skills add getkoi/junji
```

In the project you want to work on:

```text
/junji begin
/junji plan
/junji refine
/junji next
```

`begin` creates the working folder and surveys the repository. `plan` defines the work and runnable
verification commands. `refine` decomposes it into phases. Repeat `next` to implement, verify and commit
one phase at a time. When all phases are done, use `consolidate` to produce the durable deliverable;
use `iterate <request>` first if there is more work to add.

Junji requires no executable, sensor scripts, model tiers or sandbox settings. It runs every
command in its documented verification bar and respects human gates and standing directives.
See the [Junji guide](https://koi.deno.dev/junji/docs/guide).

## Add Yokai automation

Prepare the project with Junji, install and authenticate a supported coding agent, and install Yokai
from this checkout:

```bash
./install.sh
```

Then return to your prepared project and run:

```bash
yokai setup --once
```

Setup first asks **One model** or **Use tiers**, then opens configuration. The model picker uses the
agent's searchable menu. **Tiers** opens the four model bands. Review proposed checks with **Approve and test**
and phase choices with **Approve and continue**. Choose **Start run** or **Save and exit** when ready.
`--once` executes one phase. Human-gated
phases halt by default; explicit `--allow-gated` authorizes them for that invocation, subject to
standing directives.

Yokai consumes repository files, so the execution machine does not need the Junji skill installed.
Execution requires a prepared project. `yokai setup` can save runtime settings in a new Git
repository before a Junji plan exists, then shows the next Junji commands. Headless and
noninteractive startup never open a wizard, write defaults or author sensors.

Bare `yokai` opens preparation when something needs attention; already prepared projects enter the
cockpit directly. `yokai setup` always opens configuration. The cockpit's Setup control (`p`) queues it
until the current phase finishes.
Preparation shows a clickable vertical timeline, one active step, and nearby actions. New or edited
phase assessments wait for **Approve and continue**. Every preparation visit ends with a summary and
**Start run**, **Back**, or **Save and exit**. **Approve and test** runs the exact scripts and
saves the gate only when every check passes. Sandbox builds and failing gates still ask. Details
holds diffs and editing. Missing proposals are generated automatically, with one read-only retry on
failure. A compact animated Kitsune and elapsed time keep quiet jobs visibly active; raw output is
under Details. Sensor and phase rows open an inspector. Use up/down to move through configuration,
left/right to change simple choices, and Enter to select. Mouse, Tab, and lowercase or uppercase
`a`, `m`, and `e` also work. Details holds permissions, limits, and theme.

The optional `/yokai` helper remains an alternative for sensors, assessment and sandbox preparation.
Its approved mappings and environment-bound gate metadata need no second wizard approval.
Other commands are `yokai doctor [--probe]`, `yokai migrate` and `yokai guidance <operation>`.
Refine and iterate propose a split first; only user acceptance creates or replaces executable cards.
Pending review pauses execution at the next phase boundary.
Local board operations use the standalone `junji-board` binary or `yokai board` over the same Rust library.
Install only the standalone binary with `./install.sh --board-only`.
Optional Jira publication starts with `/junji connect <board URL>`. A separate host-side agent handles
Jira through its host-managed OAuth MCP connection. Koi retains local authorization, verified
progress and durable issue bindings, without managing Jira credentials.
There are no `configure`, `sensors` or `assess` CLI subcommands.
See [preparation, settings and migration](docs/yokai-settings.md).
The site has a [greenfield walkthrough](https://koi.deno.dev/koi/docs/greenfield) and
[model recommendations](https://koi.deno.dev/yokai/docs/models).
Junji's source is [getkoi/junji](https://github.com/getkoi/junji). Licensing and paid Yokai distribution remain separate follow-ups.

## On-disk contract

```text
.koi/                         project home — survives consolidation
  board.json                    mandatory execution board, grouped by effort
  adapters/jira.json?            reviewed optional connection profile; credentials stay on host
  visibility/?                  remote bindings and sync/verification receipts
  yokai.yml?                    reusable settings, sandbox and compact gate fingerprints
  sensors/*.sh                  optional for Junji; Yokai's reviewed executable gate
  Dockerfile.sandbox?            separate repo-owned image recipe
  run/                          working folder — consolidation removes all of this
    CONTEXT.md · PLAN.md · METHOD.md · phases/
    BACKLOG.proposed.json?         reviewable draft; no executable card IDs
    BACKLOG.md                    generated read-only summary of accepted work
    yokai.yml?                    reviewed phase assessments and effort differences
    ledger.jsonl · sessions.jsonl · FEEDBACK.md · RECOVERY.md · saves/ …
```

Junji owns the board contract, method documents and runnable verification bar. Yokai owns its settings, executable
gate, review metadata and runtime state. Configuration layers are defaults → durable settings → effort
overrides → explicit CLI flags. Consolidation keeps reusable settings and sensors and removes effort
sessions, recovery and accounting. Both paths require verified work and commits.
The board retains completed efforts. Existing Markdown backlogs require explicit migration;
startup never falls back to their generated summaries. See [board and Jira operations](docs/visibility/README.md).

## Repository

- [getkoi/junji](https://github.com/getkoi/junji): standalone method skill, templates and public handoff convention.
- `skills/yokai/`: optional project-home helper for sensor, phase assessment and sandbox work.
- `crates/yokai/`: onboarding, diagnostics, supervisor, TUI, Build loop and recovery.
- `crates/tori/`: shared ACP connector.
- `docs/adr/`: framework decisions; context-specific ADRs live with their context.
- [getkoi/site](https://github.com/getkoi/site): website and human guides.

Terminology starts at [CONTEXT-MAP.md](CONTEXT-MAP.md). The shared ownership decision is
[ADR-0007](docs/adr/0007-independent-junji-and-yokai-setup.md), amended by
[ADR-0008](docs/adr/0008-reviewed-sensors-and-phase-assessments.md).

## Build and check

```bash
cargo build --locked
cargo test --locked
cargo fmt --all --check
cargo clippy --all-targets --all-features --locked -- -D warnings
```

`./install.sh` installs only Yokai. Linux sandbox artifacts also contain only Yokai.
