# AGENTS.md

Orientation for AI coding agents working in this repository. Humans: start with the
[README](README.md).

## What this repo is

**koi** — the project: a framework for driving long, multi-session engineering projects across
disposable context windows. It ships as method + runtimes:

- **junji** (method): the agent skill in [`skills/junji/`](skills/junji/) — the only *method* skill.
  Project-agnostic; skill markdown and run prefs live in `.koi/run/`; durable project home
  (`sensors/`, `yokai.yml`) lives at `.koi/` — never in the skill itself.
- **yokai skill** (helper): [`skills/yokai/`](skills/yokai/) — prepare sensors, assess phase tiers/strategies and configure sandbox images, hand one prompt to another agent (`/yokai turn`) and steer a headless run (`/yokai steer`); not a second method beside junji.
- **baku skill** (ideation): [`skills/baku/`](skills/baku/) — a conversation agent for the chaos before a plan. It files a session's ideas quietly by topic under `.baku/<session id>/` in the working directory, opens a thread when a topic has grown, survives compaction through two hooks in its front matter, and tracks the runs (investigation, junji plan, yokai execution) that threads start. Framework [ADR-0022](docs/adr/0022-baku-ideation-skill.md).
- **koi** is the product umbrella, the `.koi/` convention, and the **`koi` executable**
  ([`crates/koi/`](crates/koi/), framework [ADR-0015](docs/adr/0015-koi-cli.md)): `koi setup` (terminal
  wizard: detects coding agents, installs the junji skill and the optional yokai helper and baku skills from the
  release's `koi-skills.tar.gz`, optionally installs yokai of the same version), `koi update` (a live screen too, ADR-0018), `koi doctor`,
  `koi board status|move` (the JSON board tool), `koi baku` (read-only views of baku sessions, ADR-0022), bare `koi` (a read-only status panel, ADR-0017), `koi agents list|install|update|remove` (ACP agents
  from the public ACP registry, checksummed, never installed during a run; ADR-0073), and
  `koi try <ref>` / `koi try --off` (for contributors: koi and yokai built from a git ref, run in
  place of the installed release; ADR-0021).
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
  - `crates/koi/` — the `koi` binary (setup wizard, update, doctor, board CLI, `agents` installer,
    and `baku`, the read-only session reader in `src/baku.rs`).
    The wizard's screen is `src/setup/wizard.rs`, the update's `src/update/screen.rs`, the bare
    `koi` panel `src/status.rs`; their step list is `src/progress.rs` and their look `src/ui.rs`
    (framework ADR-0016/0017/0018). The panel, `koi doctor` and `koi agents` share the row layout
    and the stream printer in `src/panel.rs` (ADR-0019).
  - `crates/koi-board/` — the one JSON board implementation (status, move, locked atomic edits) that
    `koi board` and yokai share.
  - `crates/koi-shared/` — agent and skill-folder detection, release asset URLs, the daily
    release notice, the ACP registry types plus agent resolution (`registry`, `acp_agents`), and
    the tryout record both binaries read at startup (`tryout`), shared by koi and yokai.
- [`skills/`](skills/) — the exported skills:
  - `skills/junji/` — the **junji** method skill: thin `SKILL.md` + `verbs/` (progressive
    disclosure), `templates/`, thin `references/`
    (autonomous-driver), and `scripts/` (zero-dependency Node 18+ CommonJS: `create-html-plan.cjs`). The board
    tool is `koi board`, not a script. Everything in this folder ships to users (also as the release's
    `koi-skills.tar.gz`, built by `scripts/package-skills.sh`), so links out of it stay absolute URLs.
  - `skills/yokai/` — the yokai helper skill.
  - `skills/baku/` — the baku ideation skill: `SKILL.md` (core rules in its first 5,000 tokens, which is what survives compaction), `references/` (runs, harvest), `voice/` (baku's terms per language; the prose rules come from getkoi's `pt-br` and `en-us` skills, read by path) and `templates/`. `templates/INDEX.md` and the `#<topic>` tag of `templates/MEMORY.md` are the format `crates/koi/src/baku.rs` parses; change both together.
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
  `junji`, `yokai` and `baku` Claude Code plugins; [`.codex-plugin/plugin.json`](.codex-plugin/plugin.json)
  and [`.agents/plugins/marketplace.json`](.agents/plugins/marketplace.json) publish one Codex plugin with every skill.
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

`./install.sh` release-builds and installs the `koi` and `yokai` binaries into `~/.cargo/bin`
(`--with-sandbox-artifacts` also builds the Linux sandbox ELF). How users install a release is in the
[README](README.md); how a release is cut is in [RELEASE.md](RELEASE.md). One repository, one version
and one `vX.Y.Z` tag cover the crates, the skills, the skills archive and the plugin manifests
(framework ADR-0014/0015). To try `koi setup` locally, build the archive with
`bash scripts/package-skills.sh` and pass `--skills-archive`, always with a temporary `HOME`.
To run a branch as the machine's koi, `koi try <ref>` builds it and `koi try --off` returns to the
installed release ([CONTRIBUTING.md](CONTRIBUTING.md)).

The site in [`site/`](site/) is a TanStack Start project built with Nitro, on Node 24 and pnpm 12: from
`site/`, `pnpm install --frozen-lockfile`, then `pnpm dev` / `pnpm run check` / `pnpm test` /
`pnpm run build` / `pnpm start`. Its `/releases.json` route is what `koi update` reads (framework ADR-0020). Docs prose lives in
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

- **Skills.** Keep `skills/`, the plugin entries in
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
- **Ownership between junji, yokai and koi.** Before changing yokai's preparation wizard, settings
  files, gate review, phase assessments or turn prompts, or what a junji verb may require from
  yokai, read [`crates/yokai/AGENTS.md`](crates/yokai/AGENTS.md).
- **Writing for agents.** Skills, prompts and this file are read by agents on every run. State the
  target behaviour, end a step on a checkable "Done when", and keep each rule in one place.
