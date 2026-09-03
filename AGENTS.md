# AGENTS.md

Orientation for AI coding agents working in this repository. Humans: start with the
[README](README.md).

## What this repo is

**koi** — the project: a framework for driving long, multi-session engineering projects across
disposable context windows. It ships as method + runtimes:

- **junji** (method): the agent skill in [`skills/junji/`](skills/junji/) — the only *method* skill.
  Project-agnostic; skill markdown and run prefs live in `.koi/run/`; durable project home
  (`sensors/`, `sandbox.yml`) lives at `.koi/` — never in the skill itself.
- **yokai skill** (helper): [`skills/yokai/`](skills/yokai/) — wire project-home sensors (and related
  setup); not a second method beside junji.
- **koi** (setup CLI): `koi setup` / `koi init` / `koi doctor` — product onboarding.
  `setup` scaffolds the durable project home (`.koi/sensors/`, `.koi/sandbox.yml`,
  `Dockerfile.sandbox`; ADR-0032); `init` writes the volatile run prefs under `.koi/run/`.
- **yokai** (driver): a thin fail-fast supervisor that runs a junji project's phases through a coding
  agent (Plan → Build → Seal, optional recovery) and verifies each on disk, never trusting the agent's
  self-report.
- **tori**: the shared ACP connector port used by yokai.
- **shinju**: cache and worktree manager (`shinju` / `sj`) — machine-wide home at `~/shinju`,
  bare Git caches, linked worktrees, TUI + JSON CLI. Not a method and not a driver.

## Where things live

- [`crates/`](crates/) — the Rust workspace:
  - `crates/koi/` — the `koi` binary (`init` + `doctor`).
  - `crates/yokai/` — the `yokai` binary (supervisor + TUI + Build loop + recovery), the **driver** glossary
    ([`CONTEXT.md`](crates/yokai/CONTEXT.md)), and the driver's context ADRs (`crates/yokai/docs/adr/`).
  - `crates/tori/` — the agent-facing ACP connector (shared kernel).
  - `crates/shinju/` — cache and worktree manager (`shinju` / `sj`), glossary
    ([`CONTEXT.md`](crates/shinju/CONTEXT.md)), and shinju ADRs (`crates/shinju/docs/adr/`).
- [`skills/junji/`](skills/junji/) — the exported **junji** skill: thin `SKILL.md` + `verbs/` (progressive
  disclosure), method glossary ([`CONTEXT.md`](skills/junji/CONTEXT.md)), `templates/`, thin `references/`
  (autonomous-driver), human guide (MDX under `site/src/content/docs/junji/guide.mdx`). Method ADRs under
  `skills/junji/docs/adr/`.
- [`docs/`](docs/) — **system-wide** decision records:
  - `docs/adr/` — **framework** ADRs: the shared skill + driver on-disk convention.
- [`site/`](site/) — the marketing landing page (Astro static site; product brand **koi**). See **Design context** below.
- [`CONTEXT-MAP.md`](CONTEXT-MAP.md) — the domain-model entry point. **Start here for terminology:** it
  maps the repo's contexts to their glossaries — driver → [`CONTEXT.md`](crates/yokai/CONTEXT.md), method →
  [`skills/junji/CONTEXT.md`](skills/junji/CONTEXT.md), shinju → [`CONTEXT.md`](crates/shinju/CONTEXT.md).

## Build, test, lint

From the repo root:

```bash
cargo build
cargo test
cargo fmt --all
cargo clippy --all-targets -- -D warnings
```

`./install.sh` release-builds and installs the `koi`, `yokai`, and `shinju`/`sj` binaries into
`~/.cargo/bin`.

The landing page in [`site/`](site/) is a separate Astro 7 project for **Deno Deploy**
(`@deno/astro-adapter`; routes prerendered): `cd site && deno install` (or `npm install`), then
`deno task dev` / `deno task build` / `deno task preview`. Docs prose lives in
[`site/src/content/docs/`](site/src/content/docs/) (MDX + Sätteri; six-section reading room:
start · junji · yokai · sensors · sandbox · reference). LLM feeds:
`/llms.txt` and `/llms-full.txt`.

## Design context

Before touching any UI in [`site/`](site/), read the two root design docs — every visual decision
traces back to them:

- [`PRODUCT.md`](PRODUCT.md) — strategic: register, target users, brand personality
  (an esoteric, exacting Japanese pixel-art game world — **The Sentinel** as junji's mark, four pastel
  hours yoru / yoi / asa / hiru), anti-references, and the design principles that earn a developer's
  trust. Product brand is **koi**; **junji** is the method (順次) with The Sentinel as its character.
- [`DESIGN.md`](DESIGN.md) — **dotto**, the pixel design system: owned sakura / lacquer / iron mix
  across four hours (yoru / yoi / asa / hiru), Geist + Geist Pixel Square + Geist Mono
  (DotGothic16 kanji fallback), CSS-first open-box components. Implemented in
  [`site/src/dotto/`](site/src/dotto/). Soft emissive atmosphere (no gray soft-shadow lift), and the
  do/don't rules.

Bar: WCAG 2.1 AA, keyboard-navigable, and full `prefers-reduced-motion` fallbacks.

## Conventions

- **Skills.** **junji** is the only exported *method* skill (ten verbs via progressive disclosure under
  `verbs/`). **yokai** is a thin *driver/project-home helper* skill (wire sensors, etc.) — not a second
  method. Keep `skills/junji/`, `skills/yokai/`, the `skills` array in
  [`.claude-plugin/plugin.json`](.claude-plugin/plugin.json), and the README in sync. Run
  `bash scripts/link-skills.sh` to symlink them into `~/.claude/skills` for local testing.
- **Decisions are ADRs.** A decision that changes driver behavior → `crates/yokai/docs/adr/`; a
  system-wide decision about the shared skill + driver on-disk convention → `docs/adr/`; a method-skill
  packaging decision → `skills/junji/docs/adr/`; a shinju (cache/worktree home) decision →
  `crates/shinju/docs/adr/`; a **dotto** (site design system) decision →
  `site/src/dotto/docs/adr/`.
- **The working folder.** `.koi/run/` holds volatile junji/driver scaffolding; `.koi/` project home
  (`sensors/`, sandbox) survives `consolidate`. Both are git-committed — deliberately *not* ignored.
  Method-owned skill files; yokai reads and verifies them (ADR-0013, ADR-0004).
