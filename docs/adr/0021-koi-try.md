# `koi try` runs koi and yokai built from a git ref, in place of the installed release

Status: accepted. Adds to framework [ADR-0015](0015-koi-cli.md).

## Context

Testing a branch took four steps: check it out, `./install.sh`, `scripts/package-skills.sh`, then
`koi setup --skills-archive`. The build landed in `~/.cargo/bin`, beside or over the installed
release, and nothing recorded what had been replaced or how to return to it.

A branch has no release: no installer, no archive per machine. `koi update` cannot install one.
Only contributors need this, and they have a Rust toolchain.

## Decision

1. **`koi try <ref>` builds from source.** `<ref>` is a branch, a tag, a commit or a pull request
   number. It is fetched into the tryout folder's own clone (`<tryout>/src`) and built there with
   `cargo build --release --locked -p koi -p yokai`. The clone and its `target/` stay between
   tryouts, so the next build compiles only what changed.
2. **The ref comes from the checkout you are in.** Inside a koi checkout the ref is read from that
   checkout: its own branch first, then `origin/<ref>`. A branch that was never pushed can be
   tried; uncommitted changes are not part of it. Outside a checkout, and for a pull request
   number, the ref comes from GitHub. `--repo` names another path or URL.
3. **The installed release is not replaced.** The built binaries go to `<tryout>/bin`. The tryout
   folder is `$KOI_TRYOUT_DIR`, else `$XDG_DATA_HOME/koi/tryout`, else
   `~/.local/share/koi/tryout`.
4. **A record makes the tryout active.** `<tryout>/tryout.json` names the ref, the commit, the
   source and the replaced skills. When the installed `koi` or `yokai` starts and finds the
   record, it becomes the tryout's binary with the same arguments (`exec`). A person at a
   terminal gets one line on stderr saying so; `koi board` gets none, since agents run it.
5. **`koi try` and `koi update` are never handed over.** The installed koi runs them itself, so
   `koi try --off` works whatever the tried build is: a build that crashes, or one older than
   this command. `koi update` refuses while a tryout is active.
6. **Skills follow the ref.** Every koi-installed skill copy is replaced with the checkout's
   `skills/<name>`, with no version check. The copy that was there is kept in `<tryout>/skills`
   before it is replaced, and the record names it first. Skills that are symlinks or come from a
   plugin are left alone.
7. **A tryout's `koi setup` installs the ref's skills.** `koi try` packs the checkout's `skills/`
   as `<tryout>/koi-skills.tar.gz`, and the installed koi names it in `KOI_SKILLS_ARCHIVE` when it
   hands a command over. Without it the setup would download the skills archive of the release
   with the build's version: another commit's skills, missing any skill the ref adds, or no
   release at all. An archive the user named stays.
8. **`koi try --off` ends it.** It puts the kept skill copies back, deletes the record,
   `<tryout>/bin` and the packed skills. `--purge` also deletes the clone and its build cache.
   Bare `koi try` says what is active.
9. **A tryout's build says what it is.** Its `koi doctor` and bare `koi` panel show a `tryout`
   row with the ref and the commit, and `koi doctor` leaves out the PATH rows, which would report
   the installed binaries as shadowing it.

## Consequences

- yokai's startup reads one small file more. The sandbox's inner yokai skips it.
- Sandbox mode is not part of a tryout: the host yokai still downloads the released Linux yokai of
  its own version (driver ADR-0064). `YOKAI_LINUX_BINARY` names another.
- A tried build older than this decision has no `tryout` row; the stderr line is what says a
  tryout is running.
- A second `koi try` over an active one replaces the binaries and the skills, and keeps the first
  kept copies as the ones `--off` restores.
- A failed fetch or build leaves the active tryout, if any, as it was.
- A skill copy that `koi setup` adds during a tryout, for an agent that had none, is not one the
  tryout replaced: `--off` leaves it, at the ref's content. `koi setup` installs the release's again.
- The build cache is several hundred megabytes and stays until `--off --purge`.
