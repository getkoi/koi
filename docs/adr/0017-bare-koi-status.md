# `koi` with no command shows what is installed and what to do next

Status: accepted. Adds to framework [ADR-0015](0015-koi-cli.md) and uses the look of
[ADR-0016](0016-koi-setup-screen.md).

## Context

`koi` with no command printed the help. A user who wanted to know whether the install was current
had to run `koi doctor` and read a line per check, and nothing said which command to run next.

## Decision

1. **Bare `koi` in a terminal prints a status panel**: koi's version and a newer release when one is
   known, the skills (one row per skill and version, with the agents that read it), the yokai
   driver, the ACP agents that resolve, and the junji board in the current directory. Without a
   terminal on stdout it prints the long help to stderr and exits 2, as a missing command always did.
2. **One next step.** The panel ends with a single command, the most urgent of: `koi setup` when no
   agent has the junji skill; `koi update` for a newer release or a yokai at another version;
   `koi setup --sync` for a stale skill; `koi setup --agent <id>` for a detected agent without
   junji; `koi agents install` or `update`; the board's next action; otherwise `/junji begin`.
3. **It reads and never changes.** The panel uses what `koi doctor` uses (`doctor::skills`,
   `agents::reported_names`, `koi_board::status`) and the daily release cache. It does not go
   online, does not run `yokai doctor` and always exits 0. `koi doctor` stays the full check, with
   PATH problems, project checks and a failing exit code.
4. **The release notice moves into the panel.** Bare `koi` shows the newer release in its first
   line and spends the once-a-day stderr notice, which also refreshes the cache in the background.
5. **Plain output in the scrollback.** The lines are printed above a one-row ratatui inline
   viewport, so a tall panel scrolls like any output and nothing stays live. Rows appear 14 ms apart;
   `KOI_REDUCED_MOTION` prints them at once and `NO_COLOR` removes colour. A note that does not fit
   beside its row goes on the line under it.

## Consequences

- `arg_required_else_help` is gone from the top-level command; subcommands that need arguments
  (`koi board`) keep it.
- `doctor::skill_lines` and `agents::doctor_lines` now format data that the panel also reads, so the
  two reports cannot disagree about what is installed.
- The panel is tested on its data and its text; drawing it in a real terminal has no automated test.
