# The interactive `koi setup` draws its own screen

Status: accepted. Replaces the sentence "Prompts use `inquire`; `NO_COLOR` selects a plain render"
of framework [ADR-0015](0015-koi-cli.md); the rest of ADR-0015 stands.

## Context

`koi setup` is the first thing a new user runs. It asked four `inquire` prompts one after another
and then printed plain lines while it installed, so the user saw neither what was detected before
the first question nor how far the install was. yokai already draws its cockpit with ratatui and
tachyonfx, with a palette made of the terminal's own colours.

## Decision

1. **A live region, not a full screen.** Interactive `koi setup` (a terminal, no `--yes`) draws
   with ratatui in an inline viewport of 16 rows under the cursor. It never takes the alternate
   screen. Each finished stage leaves one line in the scrollback, and the last frame is the summary
   with the next command, so the terminal keeps a readable record.
2. **Stages.** Welcome (the logo and the version, 3.4 s, Enter skips), the detected agents, which
   agents get the junji skill, the optional parts (the yokai driver, the yokai helper skill, and
   release archive or `npx` when `npx` exists and `--source` did not choose), then the install.
   There is no separate "Proceed?" question: Enter on the options screen installs, and Esc, `q` or
   Ctrl-C before that leaves without changing anything. Flags still set the defaults, and
   `--no-yokai` and `--source` still remove their question.
3. **One list of steps for both modes.** `setup::steps` turns the plan into steps (fetch and verify
   the archive, one copy per skill and folder, `npx`, the yokai installer) and `setup::Runner` runs
   one. `--yes` runs them in order and prints the lines it always printed. The screen runs them on
   a worker thread, captures what `npx` and the yokai installer print, and shows that output only
   when the step fails. A failed step stops the install, exits 1 and names the step.
4. **Progress is real.** The screen shows which step is running, how long each finished one took and
   how many are done. It shows no byte counts, because downloads go through `curl` without progress.
   It follows the worker no faster than one step every 140 ms so a fast install can be read.
5. **Theme and logo.** `crates/koi/src/ui.rs` holds the look: the terminal's ANSI colours (like
   yokai's `terminal` palette), so the screen follows the user's theme. The logo is the site's two
   koi seen from above, computed from a formula and drawn in braille dots in the terminal's text
   colour, so it needs no colour support and no image.
6. **Plain and still modes.** `NO_COLOR` removes colour and keeps weight, dimming and glyphs; every
   state also has a glyph or a word. `KOI_REDUCED_MOTION=1` removes the welcome, the reveals and the
   detection animation and holds the spinner still. Under 84 columns the welcome shows no logo.
   Without a terminal, or with `--yes`, nothing changes: plain lines, no ratatui.

## Consequences

- koi depends on ratatui and tachyonfx (the versions yokai uses) and no longer on `inquire`.
- The screen's answers (`Answers`) and progress (`Progress`) are tested without a terminal, and each
  stage is drawn into a test backend at several widths. The real terminal path has no automated
  test; `examples/videos` still records `koi setup --yes`.
- yokai's cockpit keeps its own theme code. Sharing one UI crate between koi and yokai is a later
  decision, to take when a second koi command draws a screen.
