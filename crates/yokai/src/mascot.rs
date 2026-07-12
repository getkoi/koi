//! The **Sentinel** — yokai's guardian mascot, an armored samurai rendered in
//! half-block pixel art (ADR-0008's "purposeful, on-brand motion" made literal).
//!
//! The art is a faithful, quantized transcription of `site/public/ember-sentinel.svg`:
//! each source pixel maps to one of seven roles (four armour greys · dark lacquer ·
//! blood · glowing heat), and every two vertical pixels collapse into a single
//! terminal cell via the upper-half-block `▀` (foreground = top pixel, background =
//! bottom pixel) — so a 34×38 pixel grid renders in a legible **34×19** cells.
//!
//! Night (Ember) palette consts are the asset-pipeline source of truth
//! (`scripts/sentinel/generate.mjs` parses them). Day (Iris) remaps only void + heat;
//! armor and blood lacquer stay shared across hours (DESIGN.md).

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
/// `r` dark lacquer · `R` blood · `e` heat (eyes). Space = transparent.
const ART: &str = include_str!("sentinel.pixels");

/// Pre-split art rows — avoids reallocating every splash frame.
static ART_ROWS: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| ART.lines().filter(|l| !l.is_empty()).collect());

/// Night void — title-card ground for the Ember hour (DESIGN.md: Void).
/// Parsed by `scripts/sentinel/generate.mjs` — keep the name `VOID`.
pub const VOID: Color = Color::Rgb(14, 15, 18);

/// Day void — cool stone courtyard for the Iris hour.
pub const DAY_VOID: Color = Color::Rgb(244, 243, 248);

/// Ember heat gradient endpoints for the night title-card wordmark.
pub const EMBER: (u8, u8, u8) = (255, 122, 84);
pub const EMBER_CORE: (u8, u8, u8) = (255, 176, 132);

/// Iris heat gradient endpoints for the day title-card wordmark.
pub const IRIS: (u8, u8, u8) = (123, 92, 255);
pub const IRIS_CORE: (u8, u8, u8) = (168, 148, 255);

// ── Shared armour / lacquer (both hours) + night heat eye. ──
// Asset pipeline parses these `Color::Rgb(..)` literals by name — keep the names.
const OUTLINE: Color = Color::Rgb(44, 47, 54);
const ARMOR_DARK: Color = Color::Rgb(78, 83, 94);
const ARMOR_MID: Color = Color::Rgb(120, 127, 142);
const ARMOR_LIGHT: Color = Color::Rgb(178, 186, 202);
const LACQUER: Color = Color::Rgb(150, 40, 46);
const BLOOD: Color = Color::Rgb(198, 52, 58);
const EMBER_EYE: Color = Color::Rgb(255, 120, 82);
const IRIS_EYE: Color = Color::Rgb(123, 92, 255);

/// Backdrop + heat for one Sentinel hour.
pub fn void_for(hour: ThemeHour) -> Color {
    match hour {
        ThemeHour::Ember => VOID,
        ThemeHour::Iris => DAY_VOID,
    }
}

/// Wordmark gradient endpoints for the given hour.
pub fn heat_gradient(hour: ThemeHour) -> ((u8, u8, u8), (u8, u8, u8)) {
    match hour {
        ThemeHour::Ember => (EMBER, EMBER_CORE),
        ThemeHour::Iris => (IRIS, IRIS_CORE),
    }
}

fn eye_for(hour: ThemeHour) -> Color {
    match hour {
        ThemeHour::Ember => EMBER_EYE,
        ThemeHour::Iris => IRIS_EYE,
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
/// the active hour (Ember night / Iris day).
#[derive(Debug, Clone, Copy)]
pub struct SentinelMascot {
    hour: ThemeHour,
}

impl Default for SentinelMascot {
    fn default() -> Self {
        Self::new(ThemeHour::Ember)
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
    fn renders_the_figure_ember() {
        let (w, h) = (SentinelMascot::WIDTH, SentinelMascot::HEIGHT);
        let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
        SentinelMascot::new(ThemeHour::Ember).render(buf.area, &mut buf);

        let has_ember = buf
            .content
            .iter()
            .any(|c| c.fg == EMBER_EYE || c.bg == EMBER_EYE);
        let has_steel = buf
            .content
            .iter()
            .any(|c| c.fg == ARMOR_LIGHT || c.bg == ARMOR_LIGHT);
        let has_glyph = buf.content.iter().any(|c| c.symbol() == "▀");
        assert!(has_ember, "ember hour must have glowing ember eyes");
        assert!(has_steel, "the sentinel must have bright steel armour");
        assert!(has_glyph, "the figure renders with half-block glyphs");
    }

    #[test]
    fn renders_iris_eyes_on_day_hour() {
        let (w, h) = (SentinelMascot::WIDTH, SentinelMascot::HEIGHT);
        let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
        SentinelMascot::new(ThemeHour::Iris).render(buf.area, &mut buf);
        let has_iris = buf
            .content
            .iter()
            .any(|c| c.fg == IRIS_EYE || c.bg == IRIS_EYE);
        assert!(has_iris, "iris hour must paint violet eyes");
    }

    #[test]
    fn render_in_minimal_buffer_does_not_panic() {
        let mut buf = Buffer::empty(Rect::new(0, 0, 1, 1));
        SentinelMascot::new(ThemeHour::Ember).render(buf.area, &mut buf);
    }
}
