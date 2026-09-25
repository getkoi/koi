# koi

Koi is a framework for carrying engineering work across coding-agent sessions. The **Junji** method
keeps plans, decisions and progress in your repository. **Yokai** optionally automates execution and
verifies the results. Koi is the product umbrella and `.koi/` convention; there is no Koi executable.

## Start with Junji

Install the free method skill in your coding agent:

```bash
npx skills add getkoi/koi --skill junji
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
yokai
```

Interactive startup guides missing runtime and sandbox settings, proposes executable checks through
the configured agent for command review and temporary smoke checks, reviews per-phase tier/strategy
assessments, checks readiness and offers to start. Later launches reuse the
saved settings. Existing sensors can be reviewed and smoke-tested directly without asking an agent
to generate replacements. `yokai --once` executes one phase. Human-gated phases halt by default; explicit
`--allow-gated` authorizes them for that invocation, subject to standing directives.

Yokai consumes repository files, so the execution machine does not need the Junji skill installed.
It requires a prepared project; it does not accept a raw goal or arbitrary plan. Headless and
noninteractive startup never open a wizard, write defaults or author sensors.

Use `yokai sensors` to reconcile checks and `yokai assess` to review changed phase scope.
Skill-approved assessment YAML needs no second CLI approval. Missing or incomplete entries stop headless execution. The optional `/yokai` helper offers sensors,
assess and sandbox operations; `yokai guidance <operation>` prints the same bundled guidance.
Other commands are `yokai configure`, `yokai doctor [--probe]`, and `yokai migrate`. The normal
workflow needs no setup/init/doctor chain. See [settings and migration](docs/yokai-settings.md).
The private repository move, licensing and paid distribution are separate follow-ups.

## On-disk contract

```text
.koi/                         project home — survives consolidation
  yokai.yml?                    reusable settings, sandbox and compact gate fingerprints
  sensors/*.sh                  optional for Junji; Yokai's reviewed executable gate
  Dockerfile.sandbox?            separate repo-owned image recipe
  run/                          working folder — consolidation removes all of this
    CONTEXT.md · PLAN.md · METHOD.md · BACKLOG.md · phases/
    yokai.yml?                    reviewed phase assessments and effort differences
    ledger.jsonl · sessions.jsonl · FEEDBACK.md · RECOVERY.md · saves/ …
```

Junji owns the method documents and runnable verification bar. Yokai owns its settings, executable
gate, review metadata and runtime state. Configuration layers are defaults → durable settings → effort
overrides → explicit CLI flags. Consolidation keeps reusable settings and sensors and removes effort
sessions, recovery and accounting. Both paths require verified work and commits.

## Repository

- `skills/junji/`: standalone method skill, templates and public handoff convention.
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
