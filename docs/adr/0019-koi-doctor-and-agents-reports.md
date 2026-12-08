# `koi doctor` and `koi agents` print the panel's rows, in a terminal and in a pipe

Status: accepted. Adds to framework [ADR-0015](0015-koi-cli.md) and uses the layout of
[ADR-0017](0017-bare-koi-status.md).

## Context

`koi doctor` printed one `mark label: sentence` line per check, with the fix inside the sentence.
Ten stale skill copies repeated one command ten times, nothing said whether the install was ready
until the exit code, and `koi agents list` was a second, uncoloured table. `koi agents install` went
silent while it downloaded. Both looked unlike `koi setup`, `koi update` and the bare `koi` panel.

## Decision

1. **One layout, in `crates/koi/src/panel.rs`.** A row is a mark, a name, a version, a state in a
   few words and a note; rows sit in titled sections. The bare `koi` panel, `koi doctor` and
   `koi agents list` build `panel::Row`s and render them with `panel::section_lines`. Names and
   versions line up across sections, and a note that does not fit goes under its row.
2. **Rows state facts; fixes go in one `Next` block.** `koi doctor` ends with a verdict (`✓ Ready`,
   `⚠ Ready with N warnings`, `✗ Not ready`) and each fixing command once, with every reason to run
   it. The exit code is unchanged: 1 for a `✗` row or a failing `yokai doctor`, else 0.
3. **The same words everywhere.** `panel::Printer` writes colour, a 14 ms row reveal (420 ms at most
   for a whole report) and the window's width only when stdout is a terminal. In a pipe the text is
   the same, without escape codes, pauses or wrapped notes, so tests and scripts read what a person
   reads. `NO_COLOR` and `KOI_REDUCED_MOTION` apply as in ADR-0016.
4. **`koi agents` actions say each step with a mark**, and show a spinner with the seconds while the
   registry loads or an agent installs. The spinner appears after 150 ms and only in a terminal.
   While it runs, the koi swims along the header rule, as it does in `koi setup`: the printer
   redraws that one row in place, and only while the rule is still inside the window. The koi
   stays where it stopped. Reduced motion keeps it at the start of the rule.
5. **`yokai doctor` keeps its own output.** Inside a junji project `koi doctor` prints a
   `Project checks` title and runs it with the terminal inherited; yokai owns that report.

## Consequences

- The line format of `koi doctor` and `koi agents` changed. Nothing in the repository parsed it; the
  tests in `crates/koi/tests/setup.rs` now match rows.
- `agents::doctor_rows` replaces `agents::doctor_lines`, and `doctor::skill_rows` replaces
  `doctor::skill_lines`.
- The bare `koi` panel still prints through a ratatui inline viewport (ADR-0017); only its row
  layout moved to `panel.rs`.
