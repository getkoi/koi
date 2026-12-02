# AGENTS.md

Orientation for AI coding agents working in this repository. Humans: start with the
[README](README.md).

## What this repo is

**koi** — the project: a framework for driving long, multi-session engineering projects across
disposable context windows. It ships as method + runtimes:

- **junji** (method): the agent skill in [getkoi/junji](https://github.com/getkoi/junji) — the only *method* skill.
  Project-agnostic; skill markdown and run prefs live in `.koi/run/`; durable project home
  (`sensors/`, `yokai.yml`) lives at `.koi/` — never in the skill itself.
- **yokai skill** (helper): [`skills/yokai/`](skills/yokai/) — prepare sensors, assess phase tiers/strategies and configure sandbox images; not a second method beside junji.
- **koi** is the product umbrella and `.koi/` convention; there is no Koi executable.
- **Junji alone** creates its folders and copies templates without a CLI. It requires runnable
  verification commands, human gates and commits; sensor scripts and runtime tags are optional.
- **yokai** (driver): the setup/diagnostics owner and a fail-fast supervisor that runs a junji project's phases through a coding
  agent (Plan → Build → Seal, optional recovery) and verifies each on disk, never trusting the agent's
  self-report.
- **tori**: the shared ACP connector port used by yokai.

## Where things live

- [`crates/`](crates/) — the Rust workspace:
  - `crates/yokai/` — the `yokai` binary (supervisor + TUI + Build loop + recovery), the **driver** glossary
    ([`CONTEXT.md`](crates/yokai/CONTEXT.md)), and the driver's context ADRs (`crates/yokai/docs/adr/`).
  - `crates/tori/` — the agent-facing ACP connector (shared kernel).
- [getkoi/junji](https://github.com/getkoi/junji) — the exported **junji** skill: thin `SKILL.md` + `verbs/` (progressive
  disclosure), method glossary ([`CONTEXT.md`](https://github.com/getkoi/junji/blob/main/skills/junji/CONTEXT.md)), `templates/`, thin `references/`
  (autonomous-driver), human guide (MDX in the separate `getkoi/site` repository). Method ADRs under
  `skills/junji/docs/adr/` in that repository.
- [`docs/`](docs/) — **system-wide** decision records:
  - `docs/adr/` — **framework** ADRs: the shared skill + driver on-disk convention.
- [`getkoi/site`](https://github.com/getkoi/site) — the separate marketing site (Next.js App Router + Bun; product brand **koi**). See **Design context** below.
- [`CONTEXT-MAP.md`](CONTEXT-MAP.md) — the domain-model entry point. **Start here for terminology:** it
  maps the repo's contexts to their glossaries — driver → [`CONTEXT.md`](crates/yokai/CONTEXT.md), method →
  [`skills/junji/CONTEXT.md`](https://github.com/getkoi/junji/blob/main/skills/junji/CONTEXT.md).

## Build, test, lint

From the repo root:

```bash
cargo build
cargo test
cargo fmt --all
cargo clippy --all-targets -- -D warnings
```

`./install.sh` release-builds and installs the `yokai` binary into `~/.cargo/bin` (contributors;
`--with-sandbox-artifacts` also builds the Linux sandbox ELF). Users install releases with
`brew install getkoi/tap/koi` or the `yokai-installer.sh` shell installer; sandbox mode downloads the
matching Linux `yokai` release asset (driver ADR-0064). See [RELEASE.md](RELEASE.md).

The landing page in the separate [`getkoi/site`](https://github.com/getkoi/site) repository is a Next.js 16 App Router project
run with Bun: `bun install` from its checkout, then `bun run dev` / `bun run build` /
`bun run start`. Docs prose lives in
[`src/content/docs/`](https://github.com/getkoi/site/tree/main/src/content/docs) (MDX; six-section reading room:
start · junji · yokai · sensors · sandbox · reference). LLM feeds:
`/llms.txt` and `/llms-full.txt`.

## Design context

Before touching UI in the separate [`getkoi/site`](https://github.com/getkoi/site) repository, read the two root design docs — every visual decision
traces back to them:

- [`PRODUCT.md`](PRODUCT.md) — strategic: register, target users, brand personality
  (an esoteric, exacting Japanese pixel-art game world — **The Sentinel** as junji's mark, two pastel
  hours yoru / hiru), anti-references, and the design principles that earn a developer's
  trust. Product brand is **koi**; **junji** is the method (順次) with The Sentinel as its character.
- [`DESIGN.md`](DESIGN.md) — **dotto**, the pixel design system: owned sakura / lacquer / iron mix
  across two hours (yoru / hiru), Geist + Geist Pixel Square + Geist Mono
  (DotGothic16 kanji fallback), in-repo Astryx theme. Implemented in
  [`site/src/dotto/`](site/src/dotto/). Soft emissive atmosphere (no gray soft-shadow lift), and the
  do/don't rules.

Bar: WCAG 2.1 AA, keyboard-navigable, and full `prefers-reduced-motion` fallbacks.

## Conventions

- **Skills.** **junji** is the only exported *method* skill (twelve verbs via progressive disclosure under
  `verbs/`), and its source is [getkoi/junji](https://github.com/getkoi/junji). **yokai** is a thin *driver/project-home helper* skill (`sensors`, `assess`, `sandbox`) — not a second
  method. Keep `skills/yokai/`, the `skills` array in
  [`.claude-plugin/plugin.json`](.claude-plugin/plugin.json), and the README in sync. Run
  `bash scripts/link-skills.sh` to symlink local skills into `~/.claude/skills` for local testing.
- **Decisions are ADRs.** A decision that changes driver behavior → `crates/yokai/docs/adr/`; a
  system-wide decision about the shared skill + driver on-disk convention → `docs/adr/`; a method-skill
  packaging decision → `skills/junji/docs/adr/` in [getkoi/junji](https://github.com/getkoi/junji); a **dotto** (site design system) decision →
  `site/src/dotto/docs/adr/`.
- **The working folder.** `.koi/run/` holds volatile junji/driver scaffolding; `.koi/` project home
  (`sensors/`, sandbox) survives `consolidate`. Both are git-committed — deliberately *not* ignored.
  Method documents live in the working folder; yokai reads and verifies those repository files (ADR-0013, ADR-0004).

## Junji / Yokai ownership guidelines

- Follow framework ADR-0007/0008/0009/0010/0012 and driver ADR-0053/0054/0055/0056/0062. A reviewed phase mapping is tier and reason only. Every Build phase is one coder and one judge. Never reintroduce a shared setup binary or require
  Yokai settings from Junji verbs. The repository-file handoff must work without installed skill files.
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
- Keep method templates, public guides in `getkoi/site`, diagnostics and installers in agreement.

- Bare `yokai`, `yokai setup`, and the cockpit Setup control share interactive preparation (ADR-0059).
  Every preparation visit ends at a timeline summary with explicit Start run (ADR-0061); already
  prepared bare launches still execute directly. Configuration first asks One model or Use tiers.
  Explicit setup waits for Start run or Save and exit and can save runtime settings before a method plan.
  Do not restore public `configure`, `sensors` or
  `assess` subcommands. Keep `doctor`, `migrate`, `guidance` and helper skill operations.
- Use one active preparation step with automatic generation/checks and contextual confirmation buttons.
  Approve and test authorizes smoke plus whole-gate saving only if every check passes; failures need review.
  Keep one read-only proposal retry, cancellable streamed jobs and advanced controls under Details.
  Reuse in-session smoke only for unchanged product/gate/environment inputs. Save approved checkpoints only.
  Queue cockpit preparation until the phase boundary.
- Share version-2 environment-bound gate metadata with the helper; never duplicate approved skill
  review. Environment changes require re-smoke, not regeneration. Rebuild invalidates smoke approval
  before changing an image. Keep temporary jobs out of method state and execution ledgers.
