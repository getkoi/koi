# AGENTS.md

Orientation for AI coding agents working in this repository. Humans: start with the
[README](README.md).

## What this repo is

**mugen** — the project: a framework for driving long, multi-session engineering projects across
disposable context windows. It ships as method + runtimes:

- **junji** (method): the agent skill in [`skills/junji/`](skills/junji/) — the one skill this repo
  exports. Project-agnostic; skill markdown and run prefs live in `.mugen/run/`; durable project home
  (`gate.sh`, `sandbox.yml`) lives at `.mugen/` — never in the skill itself.
- **mugen** (setup CLI): `mugen init` / `mugen doctor` — product onboarding; writes driver config
  under `.mugen/run/` and sandbox declaration under `.mugen/sandbox.yml`.
- **yokai** (driver): a thin fail-fast supervisor that runs a junji project's phases through a coding
  agent and verifies each on disk, never trusting the agent's self-report.
- **oni**: the one-turn implementation harness (plus junji Plan/Implement turn prompts).
- **tengu**: the self-correction implementation harness (plus Plan/Seal/coder/judge turn prompts).
- **amabie**: the recovery harness (repair + triage).
- **shinju**: supporting worktree CLI (`shinju` / `sj`) — fetch `main`, create a branch worktree, print its path.
- **tori**: the shared ACP connector port used by yokai, oni, tengu, and amabie.

## Where things live

- [`crates/`](crates/) — the Rust workspace:
  - `crates/mugen/` — the `mugen` binary (`init` + `doctor`).
  - `crates/yokai/` — the `yokai` binary (supervisor + TUI), the **driver** glossary
    ([`CONTEXT.md`](crates/yokai/CONTEXT.md)), and the driver's context ADRs (`docs/adr/`, 0001–0015).
  - `crates/oni/` — the `oni` one-turn harness (own binary + [`CONTEXT.md`](crates/oni/CONTEXT.md)).
  - `crates/tengu/` — the `tengu` self-correction loop (own binary + [`CONTEXT.md`](crates/tengu/CONTEXT.md)).
  - `crates/amabie/` — the `amabie` recovery harness (own binary + [`CONTEXT.md`](crates/amabie/CONTEXT.md)).
  - `crates/shinju/` — the `shinju` / `sj` worktree CLI (own binary + [`CONTEXT.md`](crates/shinju/CONTEXT.md)).
  - `crates/tori/` — the agent-facing ACP connector (shared kernel).
- [`skills/junji/`](skills/junji/) — the exported **junji** skill: method spec (`SKILL.md`), method glossary
  ([`CONTEXT.md`](skills/junji/CONTEXT.md)), templates, `GUIDE.md`.
- [`docs/`](docs/) — `USAGE.md` and **system-wide** decision records:
  - `docs/adr/` — **framework** ADRs: the shared skill + driver on-disk convention.
- [`site/`](site/) — the marketing landing page (Astro static site; product brand **mugen**). See **Design context** below.
- [`CONTEXT-MAP.md`](CONTEXT-MAP.md) — the domain-model entry point. **Start here for terminology:** it
  maps the repo's contexts to their glossaries — driver → [`CONTEXT.md`](crates/yokai/CONTEXT.md), method →
  [`skills/junji/CONTEXT.md`](skills/junji/CONTEXT.md), oni → [`crates/oni/CONTEXT.md`](crates/oni/CONTEXT.md), tengu →
  [`crates/tengu/CONTEXT.md`](crates/tengu/CONTEXT.md), amabie → [`crates/amabie/CONTEXT.md`](crates/amabie/CONTEXT.md),
  shinju → [`crates/shinju/CONTEXT.md`](crates/shinju/CONTEXT.md).

## Build, test, lint

From the repo root:

```bash
cargo build
cargo test
cargo fmt --all
cargo clippy --all-targets -- -D warnings
```

`./install.sh` release-builds and installs the `yokai` binary into `~/.cargo/bin`.

The landing page in [`site/`](site/) is a separate Astro project: `cd site && bun install`, then
`bun run dev` (preview) or `bun run build` (static output to `site/dist/`).

## Design context

Before touching any UI in [`site/`](site/), read the two root design docs — every visual decision
traces back to them:

- [`PRODUCT.md`](PRODUCT.md) — strategic: register, target users, brand personality
  (an esoteric, exacting Japanese pixel-art game world — **The Sentinel** as junji's mark, four pastel
  hours yoru / yoi / asa / hiru), anti-references, and the design principles that earn a developer's
  trust. Product brand is **mugen**; **junji** is the method (順次) with The Sentinel as its character.
- [`DESIGN.md`](DESIGN.md) — visual system: sakura-mauve accent + Catppuccin-inspired pastel
  neutrals (cooler Tokyo-Night darks), the Geist + Geist Pixel Square + Geist Mono type stack
  (DotGothic16 kanji fallback),
  soft emissive atmosphere (no gray soft-shadow lift), and the do/don't rules. Reference mood
  anchor: `.impeccable/refs/yoru-sentinel.png`.

Bar: WCAG 2.1 AA, keyboard-navigable, and full `prefers-reduced-motion` fallbacks.

## Conventions

- **One skill.** junji is the only exported method skill. If you touch it, keep three things in sync: the
  `skills/junji/` folder, the `skills` array in
  [`.claude-plugin/plugin.json`](.claude-plugin/plugin.json), and the README. Run
  `bash scripts/link-skills.sh` to symlink it into `~/.claude/skills` for local testing.
- **Decisions are ADRs.** A decision that changes driver behavior → `crates/yokai/docs/adr/`; a
  system-wide decision about the shared skill + driver on-disk convention → `docs/adr/`.
- **The working folder.** `.mugen/run/` holds volatile junji/driver scaffolding; `.mugen/` project home
  (`gate.sh`, sandbox) survives `consolidate`. Both are git-committed — deliberately *not* ignored.
  Method-owned skill files; yokai reads and verifies them (ADR-0012, ADR-0013, ADR-0004).
