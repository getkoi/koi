//! **The Kitsune** — yokai's mark: a three-quarter kitsune mask in half-block
//! pixel art.
//!
//! Shape lives in `kitsune.pixels` (full splash) and `kitsune-mark.pixels` (compact
//! header glyph). Colours are theme tokens shared with The Sentinel's lacquer /
//! steel ladder (DESIGN.md): pale face, blood markings, dark cords, cool outline.
//! Face and markings stay shared across hours; only the splash void follows the
//! hour. Eyes are outline — no sakura accent glow.
//!
//! Asset pipeline: `scripts/kitsune/` (`import-svg.mjs` → `.pixels`, then
//! `generate.mjs` → `site/public/yoru-kitsune.svg`).

use crate::config::ThemeHour;
use ratatui::{buffer::Buffer, layout::Rect, style::Color, widgets::Widget};
use std::sync::LazyLock;

/// Full splash figure — one role-char per source pixel.
///
/// Roles: `.` outline · `:` face shade · `=` face mid · `#` face bright ·
/// `r` dark lacquer (cords / ear recess) · `R` blood (markings). Space = transparent.
const ART: &str = include_str!("kitsune.pixels");

/// Compact header glyph (fits one cockpit header row).
const MARK: &str = include_str!("kitsune-mark.pixels");

static ART_ROWS: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| ART.lines().filter(|l| !l.is_empty()).collect());

static MARK_ROWS: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| MARK.lines().filter(|l| !l.is_empty()).collect());

/// Yoru void — title-card ground. Parsed by `scripts/kitsune/generate.mjs`.
pub const VOID: Color = Color::Rgb(19, 26, 42);

// ── Shared face / lacquer (pipeline-parsed names). ──
const OUTLINE: Color = Color::Rgb(64, 72, 88);
const FACE_DARK: Color = Color::Rgb(122, 120, 145);
const FACE_MID: Color = Color::Rgb(171, 166, 198);
const FACE_BRIGHT: Color = Color::Rgb(203, 197, 236);
const LACQUER: Color = Color::Rgb(128, 32, 48);
const BLOOD: Color = Color::Rgb(223, 74, 93);

fn color_for(c: char) -> Option<Color> {
    match c {
        '.' => Some(OUTLINE),
        ':' => Some(FACE_DARK),
        '=' => Some(FACE_MID),
        '#' => Some(FACE_BRIGHT),
        'r' => Some(LACQUER),
        'R' => Some(BLOOD),
        _ => None,
    }
}

fn render_rows(rows: &[&str], area: Rect, buf: &mut Buffer) {
    let cell_rows = rows.len().div_ceil(2);
    for cy in 0..cell_rows {
        let y = area.top() + cy as u16;
        if y >= area.bottom() || y >= buf.area.bottom() {
            break;
        }
        let top = rows.get(cy * 2).copied().unwrap_or("");
        let bot = rows.get(cy * 2 + 1).copied().unwrap_or("");
        let cols = top.chars().count().max(bot.chars().count());
        let top_chars: Vec<char> = top.chars().collect();
        let bot_chars: Vec<char> = bot.chars().collect();
        for cx in 0..cols {
            let x = area.left() + cx as u16;
            if x >= area.right() || x >= buf.area.right() {
                break;
            }
            let ct = color_for(top_chars.get(cx).copied().unwrap_or(' '));
            let cb = color_for(bot_chars.get(cx).copied().unwrap_or(' '));
            let cell = &mut buf[(x, y)];
            match (ct, cb) {
                (None, None) => {}
                (Some(t), None) => {
                    cell.set_char('▀');
                    cell.fg = t;
                }
                (None, Some(b)) => {
                    cell.set_char('▄');
                    cell.fg = b;
                }
                (Some(t), Some(b)) => {
                    cell.set_char('▀');
                    cell.fg = t;
                    cell.bg = b;
                }
            }
        }
    }
}

/// The Kitsune splash figure.
#[derive(Debug, Clone, Copy)]
pub struct KitsuneMascot {
    _hour: ThemeHour,
}

impl Default for KitsuneMascot {
    fn default() -> Self {
        Self::new(ThemeHour::Yoru)
    }
}

impl KitsuneMascot {
    /// Rendered width in cells (one cell per source column).
    pub const WIDTH: u16 = 55;
    /// Rendered height in cells (two source rows per cell via the half block).
    pub const HEIGHT: u16 = 27;

    pub const fn new(hour: ThemeHour) -> Self {
        Self { _hour: hour }
    }
}

impl Widget for KitsuneMascot {
    fn render(self, area: Rect, buf: &mut Buffer) {
        render_rows(ART_ROWS.as_slice(), area, buf);
    }
}

/// Compact Kitsune glyph for the cockpit header (one cell tall).
#[derive(Debug, Clone, Copy, Default)]
pub struct KitsuneMark;

impl KitsuneMark {
    pub const WIDTH: u16 = 8;
    pub const HEIGHT: u16 = 1;

    pub const fn new() -> Self {
        Self
    }
}

impl Widget for KitsuneMark {
    fn render(self, area: Rect, buf: &mut Buffer) {
        render_rows(MARK_ROWS.as_slice(), area, buf);
    }
}

/// A stationary Kitsune with staggered blinking pixels while a job runs.
/// Short slots use the same effect on the header glyph. `None` disables blinking.
pub struct KitsuneLoader {
    pub frame: Option<u128>,
}

impl KitsuneLoader {
    pub const WIDTH: u16 = 19;
    pub const HEIGHT: u16 = 9;
    pub const COMPACT_WIDTH: u16 = KitsuneMark::WIDTH;
}

impl Widget for KitsuneLoader {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let (rows, scale, width) = if area.width >= Self::WIDTH && area.height >= Self::HEIGHT {
            (ART_ROWS.as_slice(), 3, Self::WIDTH)
        } else {
            (MARK_ROWS.as_slice(), 1, KitsuneMark::WIDTH)
        };
        // Blink a scattered group every half second; keep the outline steady.
        let blinking = self.frame.map(|frame| (frame / 2 % 16) as u16);
        for cy in 0..area.height.min(Self::HEIGHT) {
            for cx in 0..area.width.min(width) {
                let pixel = |row: u16| {
                    let role = *rows
                        .get((row * scale) as usize)?
                        .as_bytes()
                        .get((cx * scale) as usize)? as char;
                    if role != '.' && blinking == Some((cx * 13 + row * 7) % 16) {
                        None
                    } else {
                        color_for(role)
                    }
                };
                let cell = &mut buf[(area.x + cx, area.y + cy)];
                match (pixel(cy * 2), pixel(cy * 2 + 1)) {
                    (Some(top), Some(bottom)) => {
                        cell.set_char('▀').set_fg(top).set_bg(bottom);
                    }
                    (Some(top), None) => {
                        cell.set_char('▀').set_fg(top);
                    }
                    (None, Some(bottom)) => {
                        cell.set_char('▄').set_fg(bottom);
                    }
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::layout::Rect;

    #[test]
    fn art_fits_declared_size() {
        let rows: Vec<&str> = ART.lines().filter(|l| !l.is_empty()).collect();
        let widest = rows.iter().map(|l| l.chars().count()).max().unwrap();
        assert!(
            widest as u16 <= KitsuneMascot::WIDTH,
            "art is {widest} cols wide, WIDTH says {}",
            KitsuneMascot::WIDTH
        );
        assert_eq!(
            (rows.len() as u16).div_ceil(2),
            KitsuneMascot::HEIGHT,
            "HEIGHT must be ⌈rows/2⌉"
        );
    }

    #[test]
    fn mark_fits_one_header_row() {
        let rows: Vec<&str> = MARK.lines().filter(|l| !l.is_empty()).collect();
        assert!(rows.len() <= 2, "mark must be at most one half-block row");
        let widest = rows.iter().map(|l| l.chars().count()).max().unwrap();
        assert!(widest as u16 <= KitsuneMark::WIDTH);
    }

    #[test]
    fn renders_blood_and_face() {
        let (w, h) = (KitsuneMascot::WIDTH, KitsuneMascot::HEIGHT);
        let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
        KitsuneMascot::new(ThemeHour::Yoru).render(buf.area, &mut buf);

        let has_blood = buf.content.iter().any(|c| c.fg == BLOOD || c.bg == BLOOD);
        let has_face = buf
            .content
            .iter()
            .any(|c| c.fg == FACE_BRIGHT || c.bg == FACE_BRIGHT);
        let has_glyph = buf.content.iter().any(|c| c.symbol() == "▀");
        assert!(has_blood, "the kitsune must have blood-lacquer markings");
        assert!(has_face, "the kitsune must have a pale face");
        assert!(has_glyph, "the figure renders with half-block glyphs");
    }

    #[test]
    fn render_in_minimal_buffer_does_not_panic() {
        let mut buf = Buffer::empty(Rect::new(0, 0, 1, 1));
        KitsuneMascot::new(ThemeHour::Yoru).render(buf.area, &mut buf);
        KitsuneMark::new().render(buf.area, &mut buf);
    }
}
