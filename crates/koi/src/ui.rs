//! The look of koi's interactive screens (framework ADR-0016): a theme made of the terminal's
//! own colours, a spinner, a progress rule, the header rule and the logo.
//!
//! Everything here returns ratatui lines and spans; nothing draws or reads the terminal.

use anyhow::{Context as _, Result};
use ratatui::backend::Backend;
use ratatui::crossterm::cursor::MoveTo;
use ratatui::crossterm::execute;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::{DefaultTerminal, Frame, Terminal, TerminalOptions, Viewport};
use std::process::ExitCode;
use std::sync::OnceLock;
use std::time::Duration;

/// Rows of a live region: the welcome logo plus a margin above and below.
pub const HEIGHT: u16 = 16;
pub const TAGLINE: &str = "Long engineering work, carried across sessions.";
/// The logo's width in columns on a welcome screen and in the banner it leaves behind.
const WELCOME_LOGO: usize = 28;
const BANNER_LOGO: usize = 20;
/// The least width that fits the welcome logo beside its text.
const WELCOME_WIDTH: u16 = 84;

/// Set to a non-empty value to stop animation: no welcome screen, no reveals, a still spinner.
pub const REDUCED_MOTION_ENV: &str = "KOI_REDUCED_MOTION";

const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/// Whether the user asked for no animation.
pub fn reduced_motion() -> bool {
    static REDUCED: OnceLock<bool> = OnceLock::new();
    *REDUCED.get_or_init(|| std::env::var_os(REDUCED_MOTION_ENV).is_some_and(|v| !v.is_empty()))
}

fn colour(color: Color) -> Style {
    static PLAIN: OnceLock<bool> = OnceLock::new();
    if *PLAIN.get_or_init(crate::no_color) {
        Style::new()
    } else {
        Style::new().fg(color)
    }
}

// The theme uses the emulator's ANSI slots, like yokai's `terminal` palette, so it follows the
// user's theme. Under NO_COLOR only weight and dimming remain.

pub fn ink() -> Style {
    Style::new()
}
pub fn bold() -> Style {
    Style::new().add_modifier(Modifier::BOLD)
}
pub fn mute() -> Style {
    if crate::no_color() {
        Style::new().add_modifier(Modifier::DIM)
    } else {
        Style::new().fg(Color::DarkGray)
    }
}
pub fn accent() -> Style {
    colour(Color::Cyan)
}
pub fn ok() -> Style {
    colour(Color::Green)
}
pub fn warn() -> Style {
    colour(Color::Yellow)
}
pub fn bad() -> Style {
    colour(Color::Red)
}
/// The chosen side of a two-way choice.
pub fn chosen() -> Style {
    Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD)
}

pub fn span(text: impl Into<String>, style: Style) -> Span<'static> {
    Span::styled(text.into(), style)
}

/// The spinner frame at `t`; one fixed frame under reduced motion.
pub fn spinner(t: Duration) -> &'static str {
    if reduced_motion() {
        return "•";
    }
    SPINNER[(t.as_millis() / 80) as usize % SPINNER.len()]
}

/// Smoothstep: 0 at 0, 1 at 1, flat at both ends.
pub fn ease(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A thin progress rule, `width` cells wide, with half-cell steps.
pub fn bar(p: f64, width: usize) -> Vec<Span<'static>> {
    let cells = p.clamp(0.0, 1.0) * width as f64;
    let full = (cells.floor() as usize).min(width);
    let half = full < width && cells - full as f64 >= 0.5;
    let filled = format!("{}{}", "━".repeat(full), if half { "╸" } else { "" });
    let rest = width - full - usize::from(half);
    vec![span(filled, accent()), span("─".repeat(rest), mute())]
}

/// The header rule: `koi`, a rule with the koi swimming along it, and `right`.
pub fn header(width: u16, t: Duration, right: &str) -> Line<'static> {
    let label = " koi ";
    let rule = (width as usize).saturating_sub(label.len() + right.chars().count() + 3);
    let fish = "><>";
    let pos = if rule > fish.len() && !reduced_motion() {
        (t.as_millis() as usize / 140) % (rule - fish.len())
    } else {
        0
    };
    let after = rule.saturating_sub(pos + fish.len());
    let mut spans = vec![span(label, bold()), span("─".repeat(pos), mute())];
    if rule >= fish.len() {
        spans.push(span(fish, accent()));
    }
    spans.push(span("─".repeat(after), mute()));
    spans.push(span(format!(" {right} "), mute()));
    Line::from(spans)
}

/// `1.3s`.
pub fn secs(d: Duration) -> String {
    format!("{:.1}s", d.as_secs_f64())
}

// ── logo: the site's two koi, seen from above, circling in braille dots ─────────────────
//
// Like the pond on the site: one koi is white with ink patches (sumi), the other is scaled
// grey with a white head (gin). They are drawn from a formula, in the terminal's own ink, so
// the logo follows any theme and needs no colour support.

/// Where the two koi are. Lengths are in units of the logo's half width.
#[derive(Clone, Copy)]
pub struct Pond {
    /// The angle of the first koi's head, in radians; the other is half a turn away.
    pub head: f64,
    /// The radius of the circle they swim.
    pub ring: f64,
    /// Seconds, for the tail beat and the ripples.
    pub t: f64,
    pub ripples: bool,
}

impl Pond {
    /// The two koi at rest, for a still.
    pub const STILL: Pond = Pond {
        head: 0.6,
        ring: KOI_RING,
        t: 0.0,
        ripples: false,
    };

    /// The pond `t` into an entrance that lasts `total`: the koi come in from outside the
    /// frame on a closing spiral, then keep circling, and pass `STILL` when `t` is `total`.
    pub fn entering(t: Duration, total: Duration) -> Pond {
        let settle = 1.0 - ease(t.as_secs_f64() / 1.6);
        Pond {
            head: Pond::STILL.head + 0.8 * (t.as_secs_f64() - total.as_secs_f64()) - 1.8 * settle,
            ring: KOI_RING + 0.75 * settle,
            t: t.as_secs_f64(),
            ripples: true,
        }
    }
}

const KOI_RING: f64 = 0.6;
/// The arc one koi covers, head to tail tip, in radians.
const KOI_SPAN: f64 = 2.55;
/// Half the body's width at its widest.
const KOI_WIDTH: f64 = 0.17;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Koi {
    Sumi,
    Gin,
}

/// Half the body's width at `s` (0 the snout, 1 the tail tip), as a share of `KOI_WIDTH`.
fn koi_profile(s: f64) -> f64 {
    if s < 0.1 {
        0.85 * (s / 0.1).sqrt()
    } else if s < 0.3 {
        0.85 + 0.15 * (s - 0.1) / 0.2
    } else if s < 0.74 {
        1.0 - 0.74 * ease((s - 0.3) / 0.44)
    } else {
        0.26 + 1.05 * (s - 0.74) / 0.26
    }
}

/// Whether the dot at (`x`, `y`) from the centre is inked by this koi. `dot` is one dot's
/// size and (`ix`, `iy`) its place on the grid, for the stipple.
fn koi_ink(koi: Koi, pond: Pond, x: f64, y: f64, dot: f64, ix: usize, iy: usize) -> bool {
    let head = pond.head
        + if koi == Koi::Gin {
            std::f64::consts::PI
        } else {
            0.0
        };
    let s = (head - y.atan2(x)).rem_euclid(std::f64::consts::TAU) / KOI_SPAN;
    if s > 1.0 {
        return false;
    }
    // The body bends in a wave that grows toward the tail.
    let beat = std::f64::consts::TAU * 1.2 * s - 8.0 * pond.t + head;
    let spine = pond.ring + (0.008 + 0.075 * s * s) * beat.sin();
    let side = x.hypot(y) - spine;
    let away = side.abs();
    let half = KOI_WIDTH * koi_profile(s);
    let stipple = (ix + iy).is_multiple_of(2);
    let sparse = (ix + 2 * iy).is_multiple_of(4);

    if away <= half {
        let edge = half - away < 1.1 * dot;
        if s > 0.74 {
            // The tail fin: an outline, a few rays, and a fork at the tip.
            let fork = s > 0.9 && away < half * (s - 0.9) / 0.1 * 0.55;
            return !fork && (edge || sparse);
        }
        return edge
            || match koi {
                Koi::Sumi => {
                    (0.15..0.31).contains(&s) && side > -0.25 * half
                        || (0.39..0.6).contains(&s) && side < 0.3 * half
                        || (0.67..0.74).contains(&s)
                }
                Koi::Gin => s > 0.17 && stipple,
            };
    }
    // The pectoral fins sweep out and back from behind the head.
    if (0.16..0.42).contains(&s) {
        let u = (s - 0.16) / 0.26;
        let reach = 0.85 * KOI_WIDTH * if u < 0.3 { u / 0.3 } else { (1.0 - u) / 0.7 };
        let out = away - half;
        if out <= reach {
            return reach - out < 1.1 * dot || sparse;
        }
    }
    false
}

/// Whether a ripple passes through this dot: two dashed rings that spread and start again.
fn ripple_ink(pond: Pond, x: f64, y: f64, dot: f64) -> bool {
    if !pond.ripples {
        return false;
    }
    let (rho, phi) = (x.hypot(y), y.atan2(x));
    (0..2).any(|k| {
        let r = 0.08 + 0.9 * (pond.t * 0.16 + k as f64 * 0.5).fract();
        (rho - r).abs() < 0.55 * dot && (phi * 7.0 + r * 9.0 + k as f64).sin() > 0.35
    })
}

/// The logo, `cols` columns by `cols / 2` rows: two braille dots across and four down a cell.
pub fn logo_lines(cols: usize, pond: Pond) -> Vec<Line<'static>> {
    const BITS: [[u32; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];
    let dots = cols * 2;
    let dot = 2.0 / dots as f64;
    (0..cols / 2)
        .map(|row| {
            let cells = (0..cols).map(|col| {
                let (mut bits, mut fish) = (0, false);
                for (dy, row_bits) in BITS.iter().enumerate() {
                    for (dx, bit) in row_bits.iter().enumerate() {
                        let (ix, iy) = (col * 2 + dx, row * 4 + dy);
                        let x = (ix as f64 + 0.5) * dot - 1.0;
                        let y = (iy as f64 + 0.5) * dot - 1.0;
                        if [Koi::Sumi, Koi::Gin]
                            .iter()
                            .any(|koi| koi_ink(*koi, pond, x, y, dot, ix, iy))
                        {
                            bits |= bit;
                            fish = true;
                        } else if ripple_ink(pond, x, y, dot) {
                            bits |= bit;
                        }
                    }
                }
                let glyph = match char::from_u32(0x2800 + bits) {
                    Some(c) if bits != 0 => c,
                    _ => ' ',
                };
                span(glyph.to_string(), if fish { ink() } else { mute() })
            });
            Line::from(cells.collect::<Vec<_>>())
        })
        .collect()
}

/// Puts `right` beside `left`, which is `width` columns wide.
pub fn beside(
    left: Vec<Line<'static>>,
    width: usize,
    right: Vec<Line<'static>>,
) -> Vec<Line<'static>> {
    let rows = left.len().max(right.len());
    let mut left = left.into_iter();
    let mut right = right.into_iter();
    (0..rows)
        .map(|_| {
            let mut spans = vec![span("  ", ink())];
            match left.next() {
                Some(line) => spans.extend(line.spans),
                None => spans.push(span(" ".repeat(width), ink())),
            }
            spans.push(span("   ", ink()));
            spans.extend(right.next().unwrap_or_default().spans);
            Line::from(spans)
        })
        .collect()
}

/// A welcome screen: the two koi swim in and circle for `total` while `greeting` types itself,
/// then the tagline, the version and what the command is `doing` appear.
pub fn welcome(f: &mut Frame, t: Duration, total: Duration, greeting: &str, doing: &str) {
    // The beats were set for the setup's 3.4 seconds; a shorter welcome keeps their proportions.
    let ms = (t.as_secs_f64() / total.as_secs_f64().max(0.001) * 3400.0) as u64;
    let typed = (ms.saturating_sub(350) / 45).min(greeting.len() as u64) as usize;
    let mut first = vec![span(&greeting[..typed], bold())];
    if typed < greeting.len() {
        first.push(span("▏", accent()));
    }
    let after = |at: u64, line: Line<'static>| if ms > at { line } else { Line::default() };
    let text = vec![
        Line::from(first),
        Line::default(),
        after(1250, Line::from(span(TAGLINE, ink()))),
        after(
            1550,
            Line::from(span(format!("version {}", crate::VERSION), mute())),
        ),
        Line::default(),
        after(
            2000,
            Line::from(vec![
                span(format!("{} ", spinner(t)), accent()),
                span(doing.to_string(), ink()),
                span("   enter to skip", mute()),
            ]),
        ),
    ];
    let rows = text.len() as u16;
    let area = f.area();
    let side = WELCOME_LOGO as u16;
    let (x, y) = if area.width >= WELCOME_WIDTH {
        let logo = Rect::new(area.x + 3, area.y + 1, side, side / 2).intersection(area);
        f.render_widget(
            Paragraph::new(logo_lines(WELCOME_LOGO, Pond::entering(t, total))),
            logo,
        );
        (
            logo.right() + 4,
            logo.y + (side / 2).saturating_sub(rows) / 2,
        )
    } else {
        (area.x + 2, area.y + 1)
    };
    let text_area = Rect::new(x, y, area.right().saturating_sub(x), rows);
    f.render_widget(Paragraph::new(text), text_area.intersection(area));
}

/// What a command leaves at the top of its output: the still logo beside its name and version.
pub fn banner(width: u16, command: &str) -> Vec<Line<'static>> {
    let title = Line::from(vec![
        span(command.to_string(), bold()),
        span(format!("  {}", crate::VERSION), mute()),
    ]);
    let tagline = Line::from(span(TAGLINE, mute()));
    if (width as usize) < BANNER_LOGO + 5 + TAGLINE.len() {
        let indent = |line: Line<'static>| {
            let mut spans = vec![span("  ", ink())];
            spans.extend(line.spans);
            Line::from(spans)
        };
        return vec![
            Line::default(),
            indent(title),
            indent(tagline),
            Line::default(),
        ];
    }
    let mut text = vec![Line::default(); BANNER_LOGO / 4 - 1];
    text.extend([title, tagline]);
    let mut lines = vec![Line::default()];
    lines.extend(beside(
        logo_lines(BANNER_LOGO, Pond::STILL),
        BANNER_LOGO,
        text,
    ));
    lines.push(Line::default());
    lines
}

/// Prints `lines` into the scrollback, above the live region.
pub fn print_above<B: Backend>(terminal: &mut Terminal<B>, lines: Vec<Line<'static>>) -> Result<()>
where
    B::Error: Send + Sync + 'static,
{
    terminal.insert_before(lines.len() as u16, |buf| {
        Paragraph::new(lines).render(buf.area, buf);
    })?;
    Ok(())
}

/// How a live screen ended: what to leave on screen, and the command's result.
pub struct End {
    pub lines: Vec<Line<'static>>,
    pub result: Result<ExitCode>,
}

/// Runs `drive` in a live region under the cursor, then leaves its last lines in place.
/// `unavailable` is what to say when the terminal cannot be opened.
pub fn live(
    unavailable: &'static str,
    drive: impl FnOnce(&mut DefaultTerminal) -> Result<End>,
) -> Result<ExitCode> {
    let mut terminal = ratatui::try_init_with_options(TerminalOptions {
        viewport: Viewport::Inline(HEIGHT),
    })
    .context(unavailable)?;
    let (lines, result) = match drive(&mut terminal) {
        Ok(end) => (end.lines, end.result),
        Err(e) => (Vec::new(), Err(e)),
    };
    // The last frame replaces the live region, so nothing scrolls at the end; the shell gets
    // the row right under it.
    let rows = lines.len() as u16 + 1;
    let mut top = 0;
    let drawn = terminal.draw(|f| {
        top = f.area().y;
        f.render_widget(Paragraph::new(lines), f.area());
    });
    ratatui::restore();
    drawn?;
    execute!(std::io::stdout(), MoveTo(0, top + rows))?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(spans: &[Span]) -> String {
        spans.iter().map(|s| s.content.as_ref()).collect()
    }

    #[test]
    fn bar_is_always_its_width() {
        for width in [0, 1, 7, 30] {
            for p in [-1.0, 0.0, 0.26, 0.5, 0.99, 1.0, 3.0] {
                assert_eq!(
                    text(&bar(p, width)).chars().count(),
                    width,
                    "{p} of {width}"
                );
            }
        }
        assert_eq!(text(&bar(0.5, 4)), "━━──");
        assert_eq!(text(&bar(0.4, 4)), "━╸──");
        assert_eq!(text(&bar(1.0, 4)), "━━━━");
    }

    #[test]
    fn header_fills_the_width_it_is_given() {
        for width in [10u16, 40, 80, 200] {
            let line = header(width, Duration::from_millis(900), "setup  ●○○○");
            let cells = text(&line.spans).chars().count();
            assert!(cells <= width as usize || width < 24, "{cells} in {width}");
        }
        let line = header(80, Duration::from_millis(900), "setup");
        assert_eq!(text(&line.spans).chars().count(), 79);
    }

    #[test]
    fn logo_is_a_grid_of_braille_with_two_koi_in_it() {
        let lines = logo_lines(28, Pond::STILL);
        assert_eq!(lines.len(), 14);
        let mut inked = 0;
        for line in &lines {
            let row = text(&line.spans);
            assert_eq!(row.chars().count(), 28);
            assert!(row
                .chars()
                .all(|c| c == ' ' || ('\u{2801}'..='\u{28ff}').contains(&c)));
            inked += row.chars().filter(|c| *c != ' ').count();
        }
        assert!(inked > 60, "only {inked} inked cells");
        // The koi are half a turn apart, so the still looks the same turned upside down.
        let cells: Vec<bool> = lines
            .iter()
            .flat_map(|l| text(&l.spans).chars().map(|c| c != ' ').collect::<Vec<_>>())
            .collect();
        let turned: Vec<bool> = cells.iter().rev().copied().collect();
        let same = cells.iter().zip(&turned).filter(|(a, b)| a == b).count();
        assert!(same * 10 > cells.len() * 8, "{same} of {}", cells.len());
    }

    #[test]
    fn entrance_ends_on_the_still() {
        let total = Duration::from_millis(3400);
        let end = Pond::entering(total, total);
        assert!((end.head - Pond::STILL.head).abs() < 1e-9);
        assert!((end.ring - Pond::STILL.ring).abs() < 1e-9);
        let start = Pond::entering(Duration::ZERO, total);
        assert!(start.ring > 1.2, "starts outside the frame");
    }
}
