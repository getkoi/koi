# One repository for koi

Status: accepted. Supersedes framework [ADR-0011](0011-junji-repository.md). The Node board script,
"only `yokai` ships as a binary" and the skill install sources are superseded by
[ADR-0015](0015-koi-cli.md): `koi board` replaces the script and `koi setup` installs the skills from
the release.

## Context

While koi was private, its parts lived in three repositories: getkoi/koi (the Yokai driver, Tori
and the framework ADRs), getkoi/junji (the method skill, the `junji-tools` Rust binary and the
method ADRs) and getkoi/site (the website). Each had its own version line and release plan. Before
the first public release that split cost more than it bought: a change to the board format, its
driver reader, its skill writer and its public guide touched three repositories and three reviews,
and the release had to tag two of them on the same day with matching notes. Users also had to learn
two install sources, `getkoi/junji` for the method and `getkoi/koi` for everything else.

## Decision

koi is one repository, getkoi/koi:

- `skills/junji/` and `skills/yokai/` are the installable skills. `npx skills add getkoi/koi --skill junji`
  (or `--skill yokai`) installs one; Claude Code installs them as the `junji` and `yokai` plugins of
  the `getkoi` marketplace (`.claude-plugin/marketplace.json`), and Codex as one `koi` plugin
  (`.codex-plugin/plugin.json`, listed in `.agents/plugins/marketplace.json`).
- `crates/` holds the Rust workspace: `yokai` (the only released binary) and `tori`.
- `site/` is the website (Vercel root directory `site/`).
- Decisions stay outside the installed skills: framework ADRs in `docs/adr/`, method ADRs in
  `docs/adr/junji/`, driver ADRs in `crates/yokai/docs/adr/`. Installed skill folders contain only
  what an agent reads, and their links out stay absolute URLs.
- One version covers everything: release-please keeps a single root component and tags `vX.Y.Z`.
  The release bumps the crate versions, the skill `SKILL.md` versions, the board script, the plugin
  manifests and `CHANGELOG.md` together. The first public release is 1.0.0.
- The JSON board tool ships inside the junji skill as a zero-dependency Node script,
  `skills/junji/scripts/junji-tools.cjs` (`board status`, `board move`, same flags, output, exit
  codes and messages as the former binary). Skill text invokes it as
  `node <junji-skill>/scripts/junji-tools.cjs board …` and keeps the fallback of editing the same
  card fields when the script or Node is unavailable. Nothing junji-related is a release binary.
- The package check that guarded the skill's templates and quoted spans became a `node --test`
  suite in `tests/junji/`, next to the board script's tests. The `junji-tools` crate is deleted.
- getkoi/junji and getkoi/site are archived with a pointer here.

## Consequences

- A cross-cutting change is one pull request, and CI path filters keep site-only or skill-only
  changes from running the Rust jobs.
- Users see one source and one version: a `v1.0.0` Yokai and the 1.0.0 skills come from the same
  commit. A skill-only fix also bumps the Yokai version; that is accepted.
- The board tool needs Node 18 or newer where an agent runs the skill. Agents that cannot run Node
  fall back to editing card fields, as they did without the binary. Node has no portable advisory
  file lock, so the script serializes moves with an exclusive `BOARD.json.move.lock` file and does
  not take Yokai's directory lock; Yokai never writes the board during an agent turn, so the two
  do not race in practice. JSON floats such as `1.0` are rewritten as `1`.
- Junji still installs and runs without Yokai, and Yokai still reads repository files, never the
  installed skill.
- Pre-1.0 history of getkoi/junji and getkoi/site stays in their archives; this repository's
  changelog starts at the merge that made it the single source.
