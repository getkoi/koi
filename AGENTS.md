# AGENTS.md

Orientation for AI coding agents working in this repository. Humans: start with the
[README](README.md).

## What this repo is

**koi** — the project: a framework for driving long, multi-session engineering projects across
disposable context windows. It ships as method + runtimes:

- **junji** (method): the agent skill in [`skills/junji/`](skills/junji/) — the only *method* skill.
  Project-agnostic; skill markdown and run prefs live in `.koi/run/`; durable project home
  (`sensors/`, `yokai.yml`) lives at `.koi/` — never in the skill itself.
- **yokai skill** (helper): [`skills/yokai/`](skills/yokai/) — prepare sensors, assess phase tiers/strategies and configure sandbox images, and hand one prompt to another agent (`/yokai turn`); not a second method beside junji.
- **koi** is the product umbrella, the `.koi/` convention, and the **`koi` executable**
  ([`crates/koi/`](crates/koi/), framework [ADR-0015](docs/adr/0015-koi-cli.md)): `koi setup` (terminal
  wizard: detects coding agents, installs the junji skill and optional yokai helper skill from the
  release's `koi-skills.tar.gz`, optionally installs yokai of the same version), `koi update`, `koi doctor`,
  `koi board status|move` (the JSON board tool), and `koi agents list|install|update|remove` (ACP agents
  from the public ACP registry, checksummed, never installed during a run; ADR-0073).
- **Junji** creates its folders and copies templates itself, and needs `koi` for board operations:
  when `koi` is missing the skill stops and asks the user to install it (hand edits only after an
  explicit decline). It requires runnable verification commands, human gates and commits; sensor
  scripts and runtime tags are optional.
- **yokai** (driver): the setup/diagnostics owner and a fail-fast supervisor that runs a junji project's phases through a coding
  agent (Plan → Build → Seal, optional recovery) and verifies each on disk, never trusting the agent's
  self-report.
- **tori**: the shared ACP connector port used by yokai. It runs the `AgentLaunch` its caller resolves
  (PATH first, then a `koi agents` install) and has no network or install code.

## Where things live

- [`crates/`](crates/) — the Rust workspace:
  - `crates/yokai/` — the `yokai` binary (supervisor + TUI + Build loop + recovery), the **driver** glossary
    ([`CONTEXT.md`](crates/yokai/CONTEXT.md)), and the driver's context ADRs (`crates/yokai/docs/adr/`).
  - `crates/tori/` — the agent-facing ACP connector (shared kernel).
  - `crates/koi/` — the `koi` binary (setup wizard, update, doctor, board CLI, `agents` installer).
  - `crates/koi-board/` — the one JSON board implementation (status, move, locked atomic edits) that
    `koi board` and yokai share.
  - `crates/koi-shared/` — agent and skill-folder detection, release asset URLs, the daily
    release notice, and the ACP registry types plus agent resolution (`registry`, `acp_agents`),
    shared by koi and yokai.
- [`skills/`](skills/) — the exported skills:
  - `skills/junji/` — the **junji** method skill: thin `SKILL.md` + `verbs/` (progressive
    disclosure), `templates/`, thin `references/`
    (autonomous-driver), and `scripts/` (zero-dependency Node 18+ CommonJS: `create-html-plan.cjs`). The board
    tool is `koi board`, not a script. Everything in this folder ships to users (also as the release's
    `koi-skills.tar.gz`, built by `scripts/package-skills.sh`), so links out of it stay absolute URLs.
  - `skills/yokai/` — the yokai helper skill.
- [`tests/junji/`](tests/junji/) — the `node --test` junji package check (templates, the verbs that quote
  them, and the pinned koi install command). The board CLI's behaviour is tested in `crates/koi/tests/board.rs`.
- [`docs/`](docs/) — decision records:
  - `docs/adr/` — **framework** ADRs: the shared skill + driver on-disk convention.
  - `docs/adr/junji/` — **method** ADRs (skill packaging, verbs), kept outside the installed skill.
  - `docs/junji/` — the **method** glossary ([`CONTEXT.md`](docs/junji/CONTEXT.md)) and `diagrams.md`, kept outside
    the installed skill.
- [`site/`](site/) — the marketing site and human guides (TanStack Start + Bun; product brand **koi**).
  `site/vercel.json` makes `site/` the Vercel root directory. See **Design context** below.
- [`examples/`](examples/) — the demo repository (`demo-orders-export/`, a prepared `.koi/`) and the
  VHS tapes (`videos/`) behind the site's usage videos; `scripts/record-videos.sh` re-records them
  under a throwaway `HOME` ([examples/videos/README.md](examples/videos/README.md)).
- Plugin manifests: [`.claude-plugin/marketplace.json`](.claude-plugin/marketplace.json) lists the
  `junji` and `yokai` Claude Code plugins; [`.codex-plugin/plugin.json`](.codex-plugin/plugin.json)
  and [`.agents/plugins/marketplace.json`](.agents/plugins/marketplace.json) publish one Codex plugin with both skills.
- [`CONTEXT-MAP.md`](CONTEXT-MAP.md) — the domain-model entry point. **Start here for terminology:** it
  maps the repo's contexts to their glossaries — driver → [`CONTEXT.md`](crates/yokai/CONTEXT.md), method →
  [`docs/junji/CONTEXT.md`](docs/junji/CONTEXT.md).

## Build, test, lint

From the repo root:

```bash
cargo build
cargo test
cargo fmt --all
cargo clippy --all-targets -- -D warnings
node --test tests/junji/*.test.cjs                   # after touching skills/junji/ (package check)
```

Some yokai TUI tests need a real terminal; run the suite under a pty when there is none
(`script -q /dev/null cargo test --locked` on macOS).

<!-- x-release-please-start-version -->
`./install.sh` release-builds and installs the `koi` and `yokai` binaries into `~/.cargo/bin` (contributors;
`--with-sandbox-artifacts` also builds the Linux sandbox ELF). Users install releases with
the koi shell installer
(`curl --proto '=https' --tlsv1.2 -LsSf https://github.com/getkoi/koi/releases/download/v1.0.0-alpha.9/koi-installer.sh | sh`),
then `koi setup` (skills from the release's `koi-skills.tar.gz`, yokai from the same release's
`yokai-installer.sh`); `koi update` updates both binaries and re-syncs the skills, and `koi doctor` checks
everything. `npx skills add getkoi/koi --skill junji` (or `--skill yokai`) and, in Claude Code,
`/plugin marketplace add getkoi/koi` then `/plugin install junji@getkoi` remain alternatives; sandbox mode
downloads the matching Linux `yokai` release asset (driver ADR-0064). One repository, one version and one
`vX.Y.Z` tag cover the crates, both skills, the skills archive and the plugin manifests (framework
ADR-0014/0015); `koi` and `yokai` ship as binaries. To try `koi setup` locally, build the archive with
`bash scripts/package-skills.sh` and pass `--skills-archive`, always with a temporary `HOME`. See [RELEASE.md](RELEASE.md).
<!-- x-release-please-end -->

The site in [`site/`](site/) is a TanStack Start project built with Nitro, on Node 24 and pnpm 12: from
`site/`, `pnpm install --frozen-lockfile`, then `pnpm dev` / `pnpm run check` / `pnpm test` /
`pnpm run build` / `pnpm start`. Docs prose lives in
[`site/src/content/docs/`](site/src/content/docs/) (MDX in three sections: koi · junji · yokai; Portuguese twins in
`site/src/content/pt/docs/`). Each page declares one Diátaxis `kind` in its frontmatter; see
[`site/README.md`](site/README.md) for how to choose it. LLM feeds: `/llms.txt`, `/llms-pt.txt` and their full-text editions.

## Design context

Before touching UI in [`site/`](site/), read:

- [`PRODUCT.md`](PRODUCT.md): who the site is for, what it must prove, the site map, brand
  personality (exacting, quiet, hand-made), anti-references and design principles.
- The site's own [`site/DESIGN.md`](site/DESIGN.md): the canonical
  design system. A printed-handbook theme: monochrome `light-dark()` grey tokens, Work Sans for
  interface, Spectral for reading, Source Code Pro for code, square surfaces with 1px rules, ink
  prints, short feedback motion, and a Diagrams chapter for hand-drawn SVG in the docs.
- [`DESIGN.md`](DESIGN.md) here: a summary of that system plus the yokai TUI palette
  (`terminal` default, optional `yoru` / `hiru`) owned by `crates/yokai/src/tui.rs`.

Bar: WCAG 2.1 AA, keyboard-navigable, and full `prefers-reduced-motion` fallbacks.

## Conventions

- **Skills.** **junji** is the only exported *method* skill (twelve verbs via progressive disclosure under
  `verbs/`), and its source is [`skills/junji/`](skills/junji/). **yokai** is a thin *driver/project-home helper* skill (`sensors`, `assess`, `sandbox`, `turn`) — not a second
  method. Keep `skills/`, the plugin entries in
  [`.claude-plugin/marketplace.json`](.claude-plugin/marketplace.json) and
  [`.codex-plugin/plugin.json`](.codex-plugin/plugin.json), and the README in sync. Run
  `bash scripts/link-skills.sh` to symlink local skills into `~/.claude/skills` for local testing.
- **Tori security.** Read [`crates/tori/SECURITY.md`](crates/tori/SECURITY.md) before changing
  `crates/tori` (code or dependencies) or any `TurnRequest` call site; its "Rules for contributors"
  list each invariant with the test that proves it.
- **Decisions are ADRs.** A decision that changes driver behavior → `crates/yokai/docs/adr/`; a
  system-wide decision about the shared skill + driver on-disk convention → `docs/adr/`; a method-skill
  packaging decision → `docs/adr/junji/`; a site design decision → `site/`.
- **The working folder.** `.koi/run/` holds volatile junji/driver scaffolding; `.koi/` project home
  (`sensors/`, sandbox) survives `consolidate`. Both are git-committed — deliberately *not* ignored.
  Method documents live in the working folder; yokai reads and verifies those repository files (ADR-0013, ADR-0004).

## Junji / Yokai ownership guidelines

- Follow framework ADR-0007/0008/0009/0010/0012 and driver ADR-0053/0054/0055/0056/0062. A reviewed phase mapping is tier and reason only. Every Build phase is one coder and one judge. `koi` installs and diagnoses (skills, binaries, PATH)
  and moves board cards; it never prepares a project or writes Yokai settings — project preparation stays
  `yokai setup` (ADR-0015). Never require Yokai settings from Junji verbs. The repository-file handoff must work without installed skill files.
- Durable settings are `.koi/yokai.yml`; `.koi/run/yokai.yml` stores effort differences and legacy Markdown-run assessments. Merge
  nested mappings field by field, replace lists, and preserve unedited YAML fields in wizard saves.
- Headless startup and sandbox re-entry never onboard or write defaults. Distinguish missing,
  malformed and unreadable files. Migration must retain recoverable originals and expose conflicts.
- Yokai proposes and reviews its executable gate before phase execution. A failing check is not a
  missing gate: keep it intact. Changed bars/scripts require review; never silently refresh fingerprints.
- Use the shared Yokai helper policies bundled in the executable. Sensors must identify real source
  commands and coverage. Report missing checks separately; review commands, smoke temporary copies
  in the selected environment, then approve saving. Existing sensors can be reviewed directly without
  agent generation; missing metadata does not imply missing scripts. Reviewed removals need reasons.
- Keep compact `gate_review` metadata in durable settings, not a separate receipt. Migrate only exact
  matching legacy receipts. Human-approved assessments use yokai.model-tier and yokai.reason on JSON cards or tier/reason under phases in legacy effort YAML,
  never plan Markdown. Complete skill-written mappings are authoritative: do not require assessment
  fingerprints, duplicate CLI approval or automatic stale-scope checks. Headless stops for missing or
  incomplete mappings. Reconsider choices through the helper or preparation menu when scope warrants it.
- TUI phase labels and rail decisions must apply the same resolved YAML overrides as execution;
  JSON cards supply the live tier directly when BOARD.json exists.
- Backlog progress edits preserve user content and optional legacy tags. New execution overrides
  belong on JSON board cards or in legacy effort configuration. Setup and plan import do not authorize human-gated actions.
- Keep method templates, public guides in `site/`, diagnostics and installers in agreement.

- Bare `yokai`, `yokai setup`, and the cockpit Setup control share interactive preparation (ADR-0059).
  Every preparation visit ends at a timeline summary with explicit Start run (ADR-0061); already
  prepared bare launches still execute directly. Configuration first asks One model or Use tiers.
  Explicit setup waits for Start run or Save and exit and can save runtime settings before a method plan.
  Do not restore public `configure`, `sensors` or
  `assess` subcommands. Keep `doctor`, `migrate`, `guidance`, `turn` (one agent turn outside a run,
  ADR-0076: a write role, no project needed, no run file touched; `--wait-for`, ADR-0078; `--list`, ADR-0079) and helper skill operations.
- Use one active preparation step with automatic generation/checks and contextual confirmation buttons.
  Approve and test authorizes smoke plus whole-gate saving only if every check passes; failures need review.
  Keep one read-only proposal retry, cancellable streamed jobs and advanced controls under Details.
  Reuse in-session smoke only for unchanged product/gate/environment inputs. Save approved checkpoints only.
  Queue cockpit preparation until the phase boundary.
- Share version-2 environment-bound gate metadata with the helper; never duplicate approved skill
  review. Environment changes require re-smoke, not regeneration. Rebuild invalidates smoke approval
  before changing an image. Keep temporary jobs out of method state and execution ledgers.
