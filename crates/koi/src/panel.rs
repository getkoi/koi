//! Rows in sections: the layout the bare `koi` panel, `koi doctor` and `koi agents` share
//! (framework ADR-0017, ADR-0019), and the printer that writes such lines to a stream.
//!
//! A row is a mark, a name, a version, a short state and a note. Rows state facts; the command
//! that fixes one goes in a `Next` block under the sections.

use crate::ui::{self, accent, bad, bold, ink, mute, ok, span, warn};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;
use std::io::{IsTerminal, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// `✓`: installed and current.
    Good,
    /// `↑`: works, but something newer or matching exists.
    Behind,
    /// `⚠`: works for now, and needs a look.
    Warn,
    /// `·`: not there, and that is allowed.
    Absent,
    /// `✗`: broken, or required and not there.
    Bad,
}

impl Mark {
    pub fn glyph(self) -> &'static str {
        match self {
            Mark::Good => "✓",
            Mark::Behind => "↑",
            Mark::Warn => "⚠",
            Mark::Absent => "·",
            Mark::Bad => "✗",
        }
    }

    pub fn style(self) -> Style {
        match self {
            Mark::Good => ok(),
            Mark::Behind | Mark::Warn => warn(),
            Mark::Absent => mute(),
            Mark::Bad => bad(),
        }
    }

    /// Whether the row's note stays grey: nothing in it asks for attention.
    fn quiet(self) -> bool {
        matches!(self, Mark::Good | Mark::Absent)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub mark: Mark,
    pub name: String,
    pub version: String,
    pub place: String,
    pub note: String,
}

impl Row {
    pub fn new(
        mark: Mark,
        name: impl Into<String>,
        version: impl Into<String>,
        place: impl Into<String>,
        note: impl Into<String>,
    ) -> Self {
        Self {
            mark,
            name: name.into(),
            version: version.into(),
            place: place.into(),
            note: note.into(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Section {
    pub title: &'static str,
    /// A few grey words beside the title; may be empty.
    pub hint: &'static str,
    pub rows: Vec<Row>,
}

/// `text` in exactly `width` columns: padded, or cut with an ellipsis.
pub fn fit(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return format!("{text:<width$}");
    }
    let cut: String = text.chars().take(width.saturating_sub(1)).collect();
    format!("{cut}…")
}

/// The columns before the name: the indent, the mark and a space.
const MARK_WIDTH: usize = 6;
/// The name column: wide enough for `yokai helper`, wider when a section needs it.
const NAME_MIN: usize = 14;
const NAME_MAX: usize = 26;
/// The version column: as wide as the longest version shown, within these.
const VERSION_MIN: usize = 8;
const VERSION_MAX: usize = 18;
/// The widest the place column gets.
const PLACE_MAX: usize = 26;

/// The sections as lines. Names and versions line up across sections, places within one. A note that
/// does not fit beside its row in `width` columns goes on a line of its own under it, so
/// nothing is cut at the right edge; with no `width` (not a terminal) every row is one line.
pub fn section_lines(sections: &[Section], width: Option<u16>) -> Vec<Line<'static>> {
    let longest = |cells: &mut dyn Iterator<Item = &String>| {
        cells.map(|c| c.chars().count()).max().unwrap_or(0)
    };
    let rows = || sections.iter().flat_map(|s| &s.rows);
    let name_width = (longest(&mut rows().map(|r| &r.name)) + 2).clamp(NAME_MIN, NAME_MAX);
    let version_width =
        (longest(&mut rows().map(|r| &r.version)) + 2).clamp(VERSION_MIN, VERSION_MAX);
    let mut lines = Vec::new();
    for section in sections {
        lines.push(Line::default());
        let mut title = vec![span(format!("  {}", section.title), mute())];
        if !section.hint.is_empty() {
            title.push(span(format!("  {}", section.hint), mute()));
        }
        lines.push(Line::from(title));
        let place_width = longest(&mut section.rows.iter().map(|r| &r.place)).min(PLACE_MAX) + 2;
        let note_at = MARK_WIDTH + name_width + version_width + place_width;
        for row in &section.rows {
            let style = row.mark.style();
            let note_style = if row.mark.quiet() { mute() } else { style };
            let beside = width.is_none_or(|w| note_at + row.note.chars().count() <= usize::from(w));
            let mut spans = vec![
                span(format!("    {} ", row.mark.glyph()), style),
                span(
                    fit(&row.name, name_width),
                    if row.mark == Mark::Absent {
                        mute()
                    } else {
                        ink()
                    },
                ),
                span(fit(&row.version, version_width), ink()),
                span(fit(&row.place, place_width), mute()),
            ];
            if beside {
                spans.push(span(row.note.clone(), note_style));
            }
            lines.push(Line::from(spans));
            if !beside {
                lines.push(Line::from(vec![
                    span(" ".repeat(MARK_WIDTH + name_width), ink()),
                    span(row.note.clone(), note_style),
                ]));
            }
        }
    }
    lines
}

/// What to run, and why, under the sections: `label` once, then one command per line.
pub fn next_lines(label: &str, steps: &[(String, String)]) -> Vec<Line<'static>> {
    let command_width = steps
        .iter()
        .map(|(c, _)| c.chars().count())
        .max()
        .unwrap_or(0);
    let label_width = label.chars().count() + 4;
    steps
        .iter()
        .enumerate()
        .map(|(i, (command, why))| {
            let lead = if i == 0 {
                format!("  {label}  ")
            } else {
                " ".repeat(label_width)
            };
            Line::from(vec![
                span(lead, mute()),
                span(fit(command, command_width), accent()),
                span(format!("   {why}"), mute()),
            ])
        })
        .collect()
}

/// One line of a command's own telling: a mark, what it is about, and the rest in grey.
pub fn said(mark: Mark, head: impl Into<String>, rest: impl Into<String>) -> Line<'static> {
    let rest = rest.into();
    let mut spans = vec![
        span(format!("  {} ", mark.glyph()), mark.style()),
        span(
            head.into(),
            if mark == Mark::Absent { mute() } else { bold() },
        ),
    ];
    if !rest.is_empty() {
        spans.push(span(format!("  {rest}"), mute()));
    }
    Line::from(spans)
}

/// The SGR sequence for `style`, from the few things koi's theme uses.
fn sgr(style: Style) -> String {
    let mut codes: Vec<&str> = Vec::new();
    for (modifier, code) in [
        (Modifier::BOLD, "1"),
        (Modifier::DIM, "2"),
        (Modifier::REVERSED, "7"),
    ] {
        if style.add_modifier.contains(modifier) {
            codes.push(code);
        }
    }
    codes.extend(match style.fg {
        Some(Color::Red) => Some("31"),
        Some(Color::Green) => Some("32"),
        Some(Color::Yellow) => Some("33"),
        Some(Color::Cyan) => Some("36"),
        Some(Color::DarkGray) => Some("90"),
        _ => None,
    });
    if codes.is_empty() {
        String::new()
    } else {
        format!("\x1b[{}m", codes.join(";"))
    }
}

fn styled(line: &Line) -> String {
    let mut text = String::new();
    for s in &line.spans {
        let code = sgr(s.style);
        if code.is_empty() {
            text.push_str(&s.content);
        } else {
            text.push_str(&format!("{code}{}\x1b[0m", s.content));
        }
    }
    text
}

fn plain(line: &Line) -> String {
    let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
    text.trim_end().to_string()
}

/// How long a whole report takes to appear, at most.
const REVEAL: Duration = Duration::from_millis(420);
/// The pause between two rows of a short report.
const ROW_BEAT: Duration = Duration::from_millis(14);

/// How long work runs before its spinner appears.
const SPIN_AFTER: Duration = Duration::from_millis(150);

/// Writes lines to a stream: styled, paced and sized to the window on a terminal, plain text
/// anywhere else. The words are the same in both.
pub struct Printer<'a> {
    out: &'a mut dyn Write,
    terminal: bool,
    head: Option<Head>,
}

/// The header rule already on screen, so a spinner can move the koi along it.
struct Head {
    right: String,
    /// Terminal rows printed under the rule.
    below: usize,
    /// How long the koi has swum so far; it carries on from one spinner to the next.
    swum: Duration,
}

impl<'a> Printer<'a> {
    /// For the process's stdout.
    pub fn stdout(out: &'a mut std::io::Stdout) -> Self {
        let terminal = out.is_terminal();
        Self {
            out,
            terminal,
            head: None,
        }
    }

    /// For any other stream: plain text, no pauses.
    #[cfg(test)]
    pub fn plain(out: &'a mut dyn Write) -> Self {
        Self {
            out,
            terminal: false,
            head: None,
        }
    }

    /// The window's width; `None` when the output is not a terminal.
    pub fn width(&self) -> Option<u16> {
        self.terminal
            .then(|| ratatui::crossterm::terminal::size().map_or(80, |(w, _)| w))
    }

    pub fn line(&mut self, line: Line<'static>) -> std::io::Result<()> {
        if self.terminal {
            let width = self.width().unwrap_or(80).max(1) as usize;
            if let Some(head) = &mut self.head {
                head.below += line.width().div_ceil(width).max(1);
            }
            writeln!(self.out, "{}", styled(&line))
        } else {
            writeln!(self.out, "{}", plain(&line))
        }
    }

    /// Prints `lines` one row at a time, so a report reads from the top.
    pub fn lines(&mut self, lines: Vec<Line<'static>>) -> std::io::Result<()> {
        let pause = if self.terminal && !ui::reduced_motion() {
            ROW_BEAT.min(REVEAL / lines.len().max(1) as u32)
        } else {
            Duration::ZERO
        };
        for line in lines {
            self.line(line)?;
            if !pause.is_zero() {
                self.out.flush()?;
                std::thread::sleep(pause);
            }
        }
        self.out.flush()
    }

    /// The header rule of a command's output: `koi ><>──── right`.
    pub fn header(&mut self, right: &str) -> std::io::Result<()> {
        let width = self.width().unwrap_or(80);
        self.lines(vec![
            Line::default(),
            ui::header(width, Duration::ZERO, right),
        ])?;
        self.head = Some(Head {
            right: right.to_string(),
            below: 0,
            swum: Duration::ZERO,
        });
        Ok(())
    }

    /// How many rows up the header rule is, when it is still in the window to redraw.
    fn head_above(&self) -> Option<usize> {
        let head = self.head.as_ref()?;
        let (_, height) = ratatui::crossterm::terminal::size().ok()?;
        let up = head.below + 1;
        (!ui::reduced_motion() && up < height as usize).then_some(up)
    }

    /// Runs `work` with a spinner, `label` and the seconds so far on the current row, and the
    /// koi swimming along the header rule; the row is empty again when `work` returns. Away
    /// from a terminal it only runs `work`.
    pub fn spin<T>(&mut self, label: &str, work: impl FnOnce() -> T) -> T {
        if !self.terminal {
            return work();
        }
        let _ = self.out.flush();
        let width = self.width().unwrap_or(80);
        let up = self.head_above();
        let (right, swum) = self
            .head
            .as_ref()
            .map_or((String::new(), Duration::ZERO), |h| {
                (h.right.clone(), h.swum)
            });
        let done = AtomicBool::new(false);
        let (result, swam) = std::thread::scope(|scope| {
            let drawing = scope.spawn(|| {
                let began = Instant::now();
                let mut out = std::io::stdout();
                let mut shown = Duration::ZERO;
                let mut drawn = false;
                while !done.load(Ordering::Relaxed) {
                    let t = began.elapsed();
                    // Work that is over at once shows no spinner at all.
                    if t < SPIN_AFTER {
                        std::thread::sleep(Duration::from_millis(10));
                        continue;
                    }
                    shown = t - SPIN_AFTER;
                    let row = Line::from(vec![
                        span(format!("  {} ", ui::spinner(t)), accent()),
                        span(label.to_string(), ink()),
                        span(format!("  {}", ui::secs(t)), mute()),
                    ]);
                    let mut frame = String::new();
                    if let Some(up) = up {
                        let rule = ui::header(width, swum + shown, &right);
                        frame = format!("\x1b[{up}A\r\x1b[2K{}\x1b[{up}B", styled(&rule));
                    }
                    let _ = write!(out, "{frame}\r\x1b[2K{}", styled(&row));
                    drawn = true;
                    let _ = out.flush();
                    std::thread::sleep(Duration::from_millis(80));
                }
                if drawn {
                    let _ = write!(out, "\r\x1b[2K");
                    let _ = out.flush();
                }
                shown
            });
            let result = work();
            done.store(true, Ordering::Relaxed);
            (result, drawing.join().unwrap_or_default())
        });
        if let Some(head) = &mut self.head {
            head.swum += swam;
        }
        result
    }
}

#[cfg(test)]
pub fn text(lines: &[Line]) -> String {
    lines.iter().map(plain).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_cells_are_cut_to_their_column() {
        assert_eq!(fit("junji", 8), "junji   ");
        assert_eq!(fit("Codex, Cursor, Gemini CLI", 10), "Codex, Cu…");
        assert_eq!(fit("été", 3), "été");
    }

    fn sections() -> Vec<Section> {
        vec![
            Section {
                title: "Skills",
                hint: "",
                rows: vec![Row::new(
                    Mark::Good,
                    "junji",
                    "1.0.0",
                    "current",
                    "Claude Code",
                )],
            },
            Section {
                title: "Unverified",
                hint: "install by id",
                rows: vec![Row::new(
                    Mark::Absent,
                    "github-copilot-cli",
                    "1.0.121",
                    "not installed",
                    "a note that is much too long to sit beside its row",
                )],
            },
        ]
    }

    #[test]
    fn names_line_up_across_sections_and_long_notes_go_under() {
        let shown = text(&section_lines(&sections(), Some(80)));
        assert_eq!(
            shown,
            "\n  Skills\n    ✓ junji               1.0.0    current  Claude Code\n\n  \
             Unverified  install by id\n    · github-copilot-cli  1.0.121  not installed\n\
             \x20                         a note that is much too long to sit beside its row"
        );
        for line in shown.lines() {
            assert!(line.chars().count() <= 80, "{line}");
        }
    }

    #[test]
    fn without_a_terminal_every_row_is_one_line() {
        let shown = text(&section_lines(&sections(), None));
        assert!(
            shown.contains("not installed  a note that is much too long"),
            "{shown}"
        );
    }

    #[test]
    fn next_names_its_label_once() {
        let steps = [
            (
                "koi update".to_string(),
                "yokai differs from koi".to_string(),
            ),
            (
                "koi setup --sync".to_string(),
                "a skill is behind".to_string(),
            ),
        ];
        assert_eq!(
            text(&next_lines("Next", &steps)),
            "  Next  koi update         yokai differs from koi\n        koi setup --sync   a \
             skill is behind"
        );
    }

    #[test]
    fn a_stream_that_is_no_terminal_gets_plain_text() {
        let mut out = Vec::new();
        let mut printer = Printer::plain(&mut out);
        printer
            .line(said(Mark::Good, "removed codex-acp 2.13.0", ""))
            .unwrap();
        assert_eq!(printer.spin("working", || 7), 7);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "  ✓ removed codex-acp 2.13.0\n"
        );
        assert!(!sgr(bold()).is_empty());
    }
}
