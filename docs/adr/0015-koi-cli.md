# The koi CLI: one installer, one board implementation

Status: accepted. Supersedes the "no Koi executable" and Node board-script parts of framework
[ADR-0007](0007-independent-junji-and-yokai-setup.md) and [ADR-0014](0014-one-repository.md).

## Context

Through 1.0.0-alpha.1, installing koi took two unrelated commands: `npx skills add getkoi/koi
--skill junji` for the method (any commit of `main`, needing Node) and `yokai-installer.sh` for the
driver (a pinned release). Nothing checked that the skill and the binary matched, `yokai-update` did
not touch skills, and `yokai doctor` carried skill hints that had nothing to do with project
readiness. The board had two implementations: yokai's Rust reader and writer, and the skill's Node
script `junji-tools.cjs`, kept in step by tests on both sides and a hand-written clap imitation, with
different locks (a directory `flock` versus a `.move.lock` file).

## Decision

1. **A `koi` executable** (`crates/koi`) ships next to `yokai` in every release, at the same version.
   Its commands are `koi setup`, `koi update`, `koi doctor`, `koi board status|move` and `--version`.
   It installs and diagnoses; it never prepares a project or writes Yokai settings, which stay
   `yokai setup` (ADR-0007's ownership boundary is otherwise unchanged).
2. **Installer.** The user-facing installer is dist's shell installer for the `koi` package,
   `koi-installer.sh`. A piped `curl | sh` has no terminal to prompt on, so the installer ends by
   telling the user to run `koi setup` (dist `install-success-msg`) instead of running it.
3. **Yokai is installed by its own release installer.** `koi setup` (default yes) downloads and runs
   `yokai-installer.sh` of koi's exact version. dist builds one archive and installer per package and
   has no bundling of two packages into one installer; reusing yokai's installer keeps yokai in the
   standard dist layout (next to koi, with its own install receipt), so `koi update` can update it with
   the same library, and nothing in koi depends on archive layouts.
4. **Skills come from the release.** dist builds an extra artifact, `koi-skills.tar.gz`
   (`scripts/package-skills.sh`: `junji/` and `yokai/` at the root). `koi setup` detects Claude Code,
   Codex, Cursor, OpenCode and Gemini CLI (config folder or program on PATH), lets the user pick
   agents and the optional helper skill, and copies the skills into each agent's user skill folder.
   It verifies the archive against `koi-skills.tar.gz.sha256` from the same release and refuses an
   archive whose skills carry another version. `npx skills add` stays an offered
   alternative when Node exists. `--yes` and flags make setup non-interactive; without a terminal and
   without `--yes` it refuses to guess. The interactive screen is described in
   [ADR-0016](0016-koi-setup-screen.md).
   Setup never installs for an agent nobody chose: the wizard lists every known agent, preselects
   the detected ones and, when none is detected, says so and still lets the user pick; `--yes`
   without `--agent` installs for detected agents only, and when none is detected it fails (exit 1)
   naming the folders and programs it looked for and an example `koi setup --agent claude`.
5. **Updates are explicit.** On a terminal `koi update` is a live screen
   ([ADR-0018](0018-koi-update-screen.md)). It reads the newest release from the koi site and runs the release installers over the
   installs their receipts name ([ADR-0020](0020-koi-update-release-list.md)): it updates
   koi (following prereleases while koi is a prerelease), moves yokai to exactly the same tag, then
   runs the new binary's `koi setup --sync`, which re-copies koi-managed skill folders (real folders,
   not symlinks) whose version differs. With no koi-managed copy it says so (pointing at `koi setup`,
   or naming the symlink or plugin copy koi does not manage) rather than reporting a match. koi and yokai print "koi X available — run `koi update`" at
   most once a day from a cache refreshed by a detached `curl`; never in CI, headless runs, the
   sandbox or without a terminal, and never installing anything.
6. **One board implementation.** `crates/koi-board` holds the board model and operations (status,
   one-step move, locked atomic read-modify-write that preserves unknown fields and key order). `koi
   board` and yokai both use it; the Node script and its tests are deleted and their cases ported to
   Rust (`crates/koi/tests/board.rs`), keeping flags, JSON output, messages and exit codes (0, 1, 2).
   Moves now take the same directory lock as yokai.
7. **The junji skill requires koi.** Skill text calls `koi board status|move`. When `koi` is not on
   PATH the agent stops, shows the version-pinned `koi-installer.sh` command (kept current by
   release-please) and waits; it edits card fields by hand only if the user explicitly declines.
   Unattended yokai turns, which cannot ask (for example inside the sandbox, where only the Linux
   `yokai` is copied), still make the same card edits by hand.
8. **Doctors.** `koi doctor` reports koi and yokai versions and whether they match, PATH problems
   (missing folder, shadowing copies), every agent's skills and their versions against koi, the
   board's progress, and, inside a project, runs `yokai doctor` instead of duplicating its checks.
   Each installed skill copy is one line naming every agent that reads it, detected or not
   (`~/.agents/skills` is shared by Codex, Cursor, OpenCode and Gemini CLI, and `koi setup --agent
   codex` creates no `~/.codex`); detected agents that see no copy get their own line.
   `yokai doctor` keeps project readiness and only points at `koi setup`/`koi doctor` for skills.
   Agent and skill-folder detection lives in `crates/koi-shared`, used by both.

## Consequences

- One command installs everything at one version, and `koi doctor` can say when anything drifts.
- Junji's board commands no longer need Node, but the skill now needs `koi` on PATH; agents that
  cannot run it ask the user instead of silently editing JSON.
- JSON numbers keep their written form (`1.0` stays `1.0`), unlike the Node script.
- `scripts/package-skills.sh` also writes `koi-skills.tar.gz.sha256`, published as a second extra
  artifact. `koi setup` and `koi update` download it and verify the archive before extracting; a
  missing, malformed or mismatching checksum fails closed and installs nothing.
- Released `koi` binaries download `koi-skills.tar.gz` and `yokai-installer.sh` by name: keep those
  asset names stable, like the sandbox's Linux archives.
- Docs, the site and the junji skill show `curl … koi-installer.sh | sh` then `koi setup`; updates are
  `koi update`.
