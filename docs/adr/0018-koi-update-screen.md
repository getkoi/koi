# `koi update` is drawn as a live screen, with the same welcome as `koi setup`

Status: accepted. Adds to framework [ADR-0015](0015-koi-cli.md) and uses the look of
[ADR-0016](0016-koi-setup-screen.md).

## Context

`koi update` printed one line, went silent while the release downloaded, then printed what the
updater and `koi setup --sync` said. It showed no progress, had no summary of what moved, and looked
unlike `koi setup` and the bare `koi` panel.

## Decision

1. **On a terminal, `koi update` opens like `koi setup`.** The two koi swim in beside "Updating koi"
   for 2.6 seconds (the setup's welcome lasts 3.4), then the banner stays in the scrollback. Enter
   skips the welcome. Esc, `q` or Ctrl-C during it leaves with nothing changed, because the update
   only starts when the welcome ends.
2. **Three steps, in a live region.** `koi`, `yokai` and `skills`, each with a spinner while it
   runs and, once done, what it found: `1.0.0 → 1.1.0`, `is the newest release`, `matches`,
   `2 copies refreshed to 1.1.0`. A step with nothing to work on is marked `·`, and a yokai that
   could not be updated `⚠`; neither stops the update.
3. **A failure stops the list.** The failed step is marked, the screen says the later steps did not
   run, and the reason is the command's error, as in the setup.
4. **A summary stays.** "koi is updated" or "koi is up to date", the three rows, a reminder to
   restart the agent when something changed, and `koi doctor`.
5. **The steps are the same without a terminal.** When stdin or stdout is not a terminal the same
   three steps print the plain lines `koi update` always printed, and `koi setup --sync` writes its
   own lines. On the screen that command's output is captured and reported in one line.
6. **`KOI_REDUCED_MOTION` and `NO_COLOR` apply.** With reduced motion there is no welcome and no
   reveal; the banner is printed and the steps start.

## Consequences

- The step list, the welcome, the banner and the live region are shared: `src/progress.rs` holds
  the worker and its rows, `src/ui.rs` the welcome, the banner and `ui::live`. `koi setup` uses the
  same code.
- The one-line skills report is read from the text `koi setup --sync` prints. A newer koi that
  words it differently has its first line shown as is.
- The update still cannot be cancelled cleanly once it started: Ctrl-C leaves and says to run
  `koi update` again.
- The screen is tested on its text with canned steps; a real update has no automated test.
