//! **The Sentinel** — mugen's courtyard guardian (armored samurai) in half-block
//! pixel art (ADR-0008's "purposeful, on-brand motion" made literal). Landing hero,
//! OG card, and mood-anchor. yokai's own mark is **The Kitsune** — see [`crate::kitsune`].
//!
//! The art is a faithful, quantized transcription of `site/public/yoru-sentinel.svg`:
//! each source pixel maps to one of seven roles (four armour greys · dark lacquer ·
//! blood · glowing accent), and every two vertical pixels collapse into a single
//! terminal cell via the upper-half-block `▀` (foreground = top pixel, background =
//! bottom pixel) — so a 34×38 pixel grid renders in a legible **34×19** cells.
//!
//! Yoru palette consts are the asset-pipeline source of truth
//! (`scripts/sentinel/generate.mjs` parses them). Other hours remap void + accent;
//! armor and blood lacquer stay shared across hours (DESIGN.md). Also exports
//! `void_for` / `accent_gradient` used by the TUI chrome and The Kitsune splash.

use crate::config::ThemeHour;
use ratatui::{buffer::Buffer, layout::Rect, style::Color, widgets::Widget};
use std::sync::LazyLock;

/// The sentinel, one role-char per source pixel — the single source of truth for the
/// figure's *shape*, shared verbatim with the asset pipeline (`scripts/sentinel/`),
/// which renders the same grid to the site's SVG and PNGs. Edit `sentinel.pixels` (or
/// regenerate it from artwork via `scripts/sentinel/import-svg.mjs`), then run
/// `node scripts/sentinel/generate.mjs` to keep the TUI and the site in lockstep.
///
/// Leading spaces are load-bearing (they place the figure); trailing spaces are trimmed
/// and treated as transparent, so the art survives whitespace-stripping editors.
///
/// Roles: `.` outline/shadow · `:` dark armour · `=` mid armour · `#` bright steel ·
/// `r` dark lacquer · `R` blood · `e` accent (eyes). Space = transparent.
const ART: &str = include_str!("sentinel.pixels");

/// Pre-split art rows — avoids reallocating every splash frame.
static ART_ROWS: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| ART.lines().filter(|l| !l.is_empty()).collect());

/// Yoru void — title-card ground for the deep-night hour (DESIGN.md: Void).
/// Parsed by `scripts/sentinel/generate.mjs` — keep the name `VOID`.
pub const VOID: Color = Color::Rgb(26, 27, 38);

pub const YOI_VOID: Color = Color::Rgb(36, 39, 58);
pub const ASA_VOID: Color = Color::Rgb(48, 52, 70);
pub const HIRU_VOID: Color = Color::Rgb(239, 241, 245);

/// Sakura-mauve accent gradient endpoints for the title-card wordmark.
pub const ACCENT: (u8, u8, u8) = (203, 166, 247);
pub const ACCENT_CORE: (u8, u8, u8) = (245, 194, 231);
pub const HIRU_ACCENT: (u8, u8, u8) = (136, 57, 239);
pub const HIRU_ACCENT_CORE: (u8, u8, u8) = (234, 118, 203);

// ── Shared armour / lacquer + accent eye (pipeline-parsed names). ──
const OUTLINE: Color = Color::Rgb(65, 72, 104);
const ARMOR_DARK: Color = Color::Rgb(86, 95, 137);
const ARMOR_MID: Color = Color::Rgb(122, 130, 160);
const ARMOR_LIGHT: Color = Color::Rgb(169, 177, 214);
const LACQUER: Color = Color::Rgb(180, 60, 70);
const BLOOD: Color = Color::Rgb(230, 69, 83);
/// Keep the name `ACCENT_EYE` for generate.mjs (was EMBER_EYE).
const ACCENT_EYE: Color = Color::Rgb(203, 166, 247);
const HIRU_EYE: Color = Color::Rgb(136, 57, 239);

/// Backdrop for one Sentinel hour.
pub fn void_for(hour: ThemeHour) -> Color {
    match hour {
        ThemeHour::Yoru => VOID,
        ThemeHour::Yoi => YOI_VOID,
        ThemeHour::Asa => ASA_VOID,
        ThemeHour::Hiru => HIRU_VOID,
    }
}

/// Wordmark gradient endpoints for the given hour.
pub fn accent_gradient(hour: ThemeHour) -> ((u8, u8, u8), (u8, u8, u8)) {
    match hour {
        ThemeHour::Hiru => (HIRU_ACCENT, HIRU_ACCENT_CORE),
        _ => (ACCENT, ACCENT_CORE),
    }
}

fn eye_for(hour: ThemeHour) -> Color {
    match hour {
        ThemeHour::Hiru => HIRU_EYE,
        _ => ACCENT_EYE,
    }
}

fn color_for(c: char, hour: ThemeHour) -> Option<Color> {
    match c {
        '.' => Some(OUTLINE),
        ':' => Some(ARMOR_DARK),
        '=' => Some(ARMOR_MID),
        '#' => Some(ARMOR_LIGHT),
        'r' => Some(LACQUER),
        'R' => Some(BLOOD),
        'e' => Some(eye_for(hour)),
        _ => None,
    }
}

/// The Sentinel as a ratatui widget. Renders from its top-left corner and clips
/// to both the given `area` and the buffer. Eyes and transparent cells follow
/// the active hour.
#[derive(Debug, Clone, Copy)]
pub struct SentinelMascot {
    hour: ThemeHour,
}

impl Default for SentinelMascot {
    fn default() -> Self {
        Self::new(ThemeHour::Yoru)
    }
}

impl SentinelMascot {
    /// Rendered width in cells (one cell per source column).
    pub const WIDTH: u16 = 34;
    /// Rendered height in cells (two source rows per cell via the half block).
    pub const HEIGHT: u16 = 19;

    pub const fn new(hour: ThemeHour) -> Self {
        Self { hour }
    }
}

impl Widget for SentinelMascot {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let rows = ART_ROWS.as_slice();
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
                let ct = color_for(top_chars.get(cx).copied().unwrap_or(' '), self.hour);
                let cb = color_for(bot_chars.get(cx).copied().unwrap_or(' '), self.hour);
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
            widest as u16 <= SentinelMascot::WIDTH,
            "art is {widest} cols wide, WIDTH says {}",
            SentinelMascot::WIDTH
        );
        assert_eq!(
            (rows.len() as u16).div_ceil(2),
            SentinelMascot::HEIGHT,
            "HEIGHT must be ⌈rows/2⌉"
        );
    }

    #[test]
    fn renders_the_figure_yoru() {
        let (w, h) = (SentinelMascot::WIDTH, SentinelMascot::HEIGHT);
        let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
        SentinelMascot::new(ThemeHour::Yoru).render(buf.area, &mut buf);

        let has_accent = buf
            .content
            .iter()
            .any(|c| c.fg == ACCENT_EYE || c.bg == ACCENT_EYE);
        let has_steel = buf
            .content
            .iter()
            .any(|c| c.fg == ARMOR_LIGHT || c.bg == ARMOR_LIGHT);
        let has_glyph = buf.content.iter().any(|c| c.symbol() == "▀");
        assert!(has_accent, "yoru hour must have glowing sakura eyes");
        assert!(has_steel, "the sentinel must have bright steel armour");
        assert!(has_glyph, "the figure renders with half-block glyphs");
    }

    #[test]
    fn renders_hiru_eyes_on_day_hour() {
        let (w, h) = (SentinelMascot::WIDTH, SentinelMascot::HEIGHT);
        let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
        SentinelMascot::new(ThemeHour::Hiru).render(buf.area, &mut buf);
        let has_hiru = buf
            .content
            .iter()
            .any(|c| c.fg == HIRU_EYE || c.bg == HIRU_EYE);
        assert!(has_hiru, "hiru hour must paint sakura-violet eyes");
    }

    #[test]
    fn render_in_minimal_buffer_does_not_panic() {
        let mut buf = Buffer::empty(Rect::new(0, 0, 1, 1));
        SentinelMascot::new(ThemeHour::Yoru).render(buf.area, &mut buf);
    }
}
