# koi

Koi is a framework for long engineering work with coding agents (ports, migrations, large
refactors, greenfield builds). You decide what changes and how to prove it works. Koi runs the
phases on its own, checks each one, and only calls you in when it needs a decision or when the
delivery is ready for you to try. The **Junji** method keeps plans, decisions and progress in your
repository, so every phase starts from disk and a run can continue unattended across many sessions
and agents. **Yokai** optionally runs the phases in a terminal, on a server or in CI: it drives a
coding agent through each phase and verifies the result on disk instead of trusting the agent's
report.

Koi is the product umbrella, the `.koi/` convention, and the `koi` command that installs, updates
and checks everything. Documentation lives at [getkoi.vercel.app](https://getkoi.vercel.app).

## Install (Koi 1.0 alpha)

On macOS or Linux:

<!-- x-release-please-start-version -->
```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/getkoi/koi/releases/download/v1.0.0-alpha.4/koi-installer.sh | sh
```
<!-- x-release-please-end -->

```bash
koi setup     # pick your coding agents; installs the junji skill, the optional yokai helper skill and yokai
koi doctor    # versions, skills per agent, PATH; inside a project also yokai's checks
koi update    # newest koi and yokai (one version), then re-syncs the installed skills
```

`koi setup` copies the skills from the release's `koi-skills.tar.gz`, so they always match the
binary; `koi setup --yes` accepts the defaults for scripts and CI. `npx skills add getkoi/koi --skill junji`
(or `--skill yokai`) also works, and in Claude Code you can install the skills as plugins:

```text
/plugin marketplace add getkoi/koi
/plugin install junji@getkoi
```

In the project you want to work on:

```text
/junji begin
/junji plan
/junji refine
/junji next
```

`begin` creates the working folder and surveys the repository. `plan` defines the work and runnable
verification commands. `refine` decomposes it into phases. `next` implements, verifies and commits
one phase. To leave the rest running, use `/junji goal` (each phase in a fresh subagent, stopping at
a red check, a gated phase or the end of the board) or `yokai --headless` (see below). When all
phases are done, try the result, then use `consolidate` to produce the durable deliverable; use
`iterate <request>` first if there is more work to add. Koi sends no notifications: when it needs
you it stops and says why, and headless `yokai` exits with code `2` on a halt, which you can wire
to your own alert. See [Run on its own](https://getkoi.vercel.app/en/docs/koi/autonomous).

Junji requires the `koi` CLI for its board commands (`koi board status`, `koi board move`); when
`koi` is missing it stops and shows the install command above. It needs no sensor scripts, model
tiers or sandbox settings. It runs every
command in its documented verification bar and respects human gates and standing directives.
See the [Junji guide](https://getkoi.vercel.app/en/docs/junji/guide).

## Add Yokai automation

Prepare the project with Junji and install and authenticate a supported coding agent. `koi setup`
installs `yokai` from the same release (rerun it if you skipped yokai), and `koi doctor` runs
`yokai doctor` inside the project.

Sandbox mode downloads the matching Linux `yokai` from the same release on first launch.
Contributors can build both binaries from this checkout with `./install.sh` (see [Build and check](#build-and-check)).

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
There are no `configure`, `sensors` or `assess` CLI subcommands.
See [preparation, settings and migration](docs/yokai-settings.md).
The site has a [greenfield walkthrough](https://getkoi.vercel.app/en/docs/koi/greenfield) and
[model recommendations](https://getkoi.vercel.app/en/docs/yokai/models).
Junji's source is [`skills/junji/`](skills/junji/). Releases and versioning are in [RELEASE.md](RELEASE.md).

## On-disk contract

```text
.koi/                         project home — survives consolidation
  yokai.yml?                    reusable settings, sandbox and compact gate fingerprints
  sensors/*.sh                  optional for Junji; Yokai's reviewed executable gate
  Dockerfile.sandbox?            separate repo-owned image recipe
  run/                          working folder — consolidation removes all of this
    CONTEXT.md · PLAN.md or PLAN.html · METHOD.md · BOARD.json · NOTES.md · phases/
    yokai.yml?                    effort differences (legacy Markdown runs also store phase assessments here)
    ledger.jsonl · sessions.jsonl · FEEDBACK.md · RECOVERY.md · saves/ …
```

Junji owns the method documents and runnable verification bar. Yokai owns its settings, executable
gate, review metadata and runtime state. Configuration layers are defaults → durable settings → effort
overrides → explicit CLI flags. Consolidation keeps reusable settings and sensors and removes effort
sessions, recovery and accounting. Both paths require verified work and commits.

## Repository

Everything ships from this one repository, under one version and one `vX.Y.Z` tag
([ADR-0014](docs/adr/0014-one-repository.md)).

- `skills/junji/`: the method skill, templates and public handoff convention.
- `skills/yokai/`: optional project-home helper for sensor, phase assessment and sandbox work.
- `tests/junji/`: the `node --test` package check for the junji skill.
- `crates/koi/`: the `koi` CLI: `setup`, `update`, `doctor` and `board status|move`
  ([ADR-0015](docs/adr/0015-koi-cli.md)).
- `crates/koi-board/`: the JSON board implementation `koi board` and Yokai share.
- `crates/koi-shared/`: agent skill detection and the daily release notice, shared by koi and Yokai.
- `crates/yokai/`: onboarding, diagnostics, supervisor, TUI, Build loop and recovery.
- `crates/tori/`: shared ACP connector.
- `docs/adr/`: framework decisions; `docs/adr/junji/` holds the method ADRs, and driver ADRs live
  in `crates/yokai/docs/adr/`.
- `site/`: website and human guides (TanStack Start + Bun; the Vercel root directory).
- `.claude-plugin/marketplace.json`: Claude Code marketplace with the `junji` and `yokai` plugins;
  `.codex-plugin/plugin.json` and `.agents/plugins/marketplace.json`: the Codex plugin.

Terminology starts at [CONTEXT-MAP.md](CONTEXT-MAP.md). The shared ownership decision is
[ADR-0007](docs/adr/0007-independent-junji-and-yokai-setup.md), amended by
[ADR-0008](docs/adr/0008-reviewed-sensors-and-phase-assessments.md).

## Build and check

```bash
cargo build --locked
cargo test --locked
cargo fmt --all --check
cargo clippy --all-targets --all-features --locked -- -D warnings
node --test tests/junji/*.test.cjs     # junji package check
bash scripts/package-skills.sh         # builds koi-skills.tar.gz, the release's skills archive
(cd site && bun install --frozen-lockfile && bun run check && bun test && bun run build)
```

`./install.sh` installs `koi` and `yokai` from this checkout; add `--with-sandbox-artifacts` to also build the
Linux sandbox ELF, which an unreleased version needs because it has no release asset to download.
Linux sandbox artifacts contain only Yokai.

## Sponsor

koi is free and MIT licensed. If it saves you time, consider
[sponsoring its author on GitHub](https://github.com/sponsors/matheusps).

## Contributing

Bug reports and pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) for the build,
commit and ADR conventions, and [SECURITY.md](SECURITY.md) to report a vulnerability privately.

## License

koi is released under the [MIT License](LICENSE).
