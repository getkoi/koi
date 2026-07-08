# AGENTS.md

Orientation for AI coding agents working in this repository. Humans: start with the
[README](README.md).

## What this repo is

**junji** — a framework for driving long, multi-session engineering projects across disposable
context windows — in two halves:

- **The method**: the agent skill in [`skills/junji/`](skills/junji/) — the one skill this repo
  exports. Project-agnostic; everything project-specific lives in the `.junji/` working folder the
  skill manages, never in the skill itself.
- **The driver**: the Rust workspace at the repo root — a thin supervisor that runs a junji
  project's phases through a coding agent and verifies each on disk, never trusting the agent's
  self-report.

## Where things live

- [`crates/`](crates/) — the Rust workspace:
  - `crates/junji/` — the `junji` binary (supervisor + TUI).
  - `crates/anubis/` — the `anubis` self-correction loop (own binary + [`CONTEXT.md`](crates/anubis/CONTEXT.md)).
  - `crates/acp-connector/` — the agent-facing ACP connector.
- [`skills/junji/`](skills/junji/) — the exported skill: method spec (`SKILL.md`), templates, `GUIDE.md`.
- [`docs/`](docs/) — `USAGE.md` and decision records:
  - `docs/adr/` — **driver** ADRs (0001–0010).
  - `docs/framework/adr/` — **framework** ADRs: the shared skill+driver on-disk convention.
- [`site/`](site/) — the marketing landing page (Astro static site). See **Design context** below.
- [`CONTEXT.md`](CONTEXT.md) — the project's domain glossary. Start here for terminology.

## Build, test, lint

From the repo root:

```bash
cargo build
cargo test
cargo fmt --all
cargo clippy --all-targets -- -D warnings
```

`./install.sh` release-builds and installs the `junji` binary into `~/.cargo/bin`.

The landing page in [`site/`](site/) is a separate Astro project: `cd site && npm install`, then
`npm run dev` (preview) or `npm run build` (static output to `site/dist/`).

## Design context

Before touching any UI in [`site/`](site/), read the two root design docs — every visual decision
traces back to them:

- [`PRODUCT.md`](PRODUCT.md) — strategic: register, target users, brand personality
  (an esoteric, exacting Japanese pixel-art game world — the "Ember Sentinel"), anti-references,
  and the design principles that earn a developer's trust.
- [`DESIGN.md`](DESIGN.md) — visual system: the ember/void/lacquer palette, the
  DotGothic16 + Zen Kaku Gothic New + JetBrains Mono type stack, emissive (no soft-shadow)
  elevation, and the do/don't rules. Reference mood anchor: `.impeccable/refs/ember-sentinel.png`.

Bar: WCAG 2.1 AA, keyboard-navigable, and full `prefers-reduced-motion` fallbacks.

## Conventions

- **One skill.** junji is the only exported skill. If you touch it, keep three things in sync: the
  `skills/junji/` folder, the `skills` array in
  [`.claude-plugin/plugin.json`](.claude-plugin/plugin.json), and the README. Run
  `bash scripts/link-skills.sh` to symlink it into `~/.claude/skills` for local testing.
- **Decisions are ADRs.** A decision that changes driver behavior → `docs/adr/`; a decision about the
  shared on-disk convention (method + driver) → `docs/framework/adr/`.
- **The working folder.** `.junji/` is git-committed durable memory — deliberately *not* ignored.
