//! The **Ember Sentinel** — junji's guardian mascot, an armored samurai rendered in
//! half-block pixel art (ADR-0008's "purposeful, on-brand motion" made literal).
//!
//! The art is a faithful, quantized transcription of `site/public/ember-sentinel.svg`:
//! each source pixel maps to one of seven roles (four armour greys · dark lacquer ·
//! blood · glowing ember), and every two vertical pixels collapse into a single
//! terminal cell via the upper-half-block `▀` (foreground = top pixel, background =
//! bottom pixel) — so a 34×38 pixel grid renders in a legible **34×19** cells.
//!
//! The palette is deliberately *brighter* than the source: the SVG is dark-on-light
//! (a figure that reads against a pale page), whereas the cockpit ground is near-black,
//! so the greys are lifted to steel tones that hold their edges on the void. The
//! identity colours (ember eyes, blood cords) trace back to `DESIGN.md`.

use ratatui::{buffer::Buffer, layout::Rect, style::Color, widgets::Widget};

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
/// `r` dark lacquer · `R` blood · `e` ember (eyes). Space = transparent.
const ART: &str = include_str!("sentinel.pixels");

/// The void the sentinel emerges from — the title-card ground, painted regardless of
/// the active cockpit theme so the guardian always reads (see `DESIGN.md`: Void).
pub const VOID: Color = Color::Rgb(14, 15, 18);

/// The wordmark gradient endpoints for the title card: ember → ember-core, so "junji"
/// under the sentinel glows in the mascot's own light rather than the cockpit's teal.
pub const EMBER: (u8, u8, u8) = (255, 122, 84);
pub const EMBER_CORE: (u8, u8, u8) = (255, 176, 132);

// ── The role palette, lifted to steel so the figure holds on the near-black void. ──
// This is the single source of truth for the sentinel's *colours*: the asset pipeline
// (`scripts/sentinel/generate.mjs`) parses these `Color::Rgb(..)` literals by name, so
// recolouring here reflows into the site's SVG and PNGs on the next generate. Keep the
// names (OUTLINE, ARMOR_DARK, ARMOR_MID, ARMOR_LIGHT, LACQUER, BLOOD, EMBER_EYE, VOID).
const OUTLINE: Color = Color::Rgb(44, 47, 54); // deep rim / interior shadow
const ARMOR_DARK: Color = Color::Rgb(78, 83, 94);
const ARMOR_MID: Color = Color::Rgb(120, 127, 142);
const ARMOR_LIGHT: Color = Color::Rgb(178, 186, 202); // metal catching the light
const LACQUER: Color = Color::Rgb(150, 40, 46); // dark blood lacquer (horn base, cords)
const BLOOD: Color = Color::Rgb(198, 52, 58); // brighter lacquer
const EMBER_EYE: Color = Color::Rgb(255, 120, 82); // the glow

/// Map a role char to its colour; `None` is transparent (the void shows through).
const fn color_for(c: char) -> Option<Color> {
    match c {
        '.' => Some(OUTLINE),
        ':' => Some(ARMOR_DARK),
        '=' => Some(ARMOR_MID),
        '#' => Some(ARMOR_LIGHT),
        'r' => Some(LACQUER),
        'R' => Some(BLOOD),
        'e' => Some(EMBER_EYE),
        _ => None,
    }
}

/// The Ember Sentinel as a ratatui widget. Renders from its top-left corner and clips
/// to both the given `area` and the buffer, so it never panics in a cramped terminal
/// (it simply shows the top-left slice that fits). Center it by handing it an
/// exactly-`WIDTH`×`HEIGHT` rect.
#[derive(Debug, Clone, Copy, Default)]
pub struct SentinelMascot;

impl SentinelMascot {
    /// Rendered width in cells (one cell per source column).
    pub const WIDTH: u16 = 34;
    /// Rendered height in cells (two source rows per cell via the half block).
    pub const HEIGHT: u16 = 19;

    pub const fn new() -> Self {
        Self
    }
}

impl Widget for SentinelMascot {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let rows: Vec<&str> = ART.lines().filter(|l| !l.is_empty()).collect();
        // Two source rows per terminal cell: the top pixel is the cell's foreground
        // (upper half block), the bottom pixel its background (the lower half).
        let cell_rows = rows.len().div_ceil(2);
        for cy in 0..cell_rows {
            let y = area.top() + cy as u16;
            if y >= area.bottom() || y >= buf.area.bottom() {
                break;
            }
            let top: Vec<char> = rows.get(cy * 2).copied().unwrap_or("").chars().collect();
            let bot: Vec<char> = rows
                .get(cy * 2 + 1)
                .copied()
                .unwrap_or("")
                .chars()
                .collect();
            let cols = top.len().max(bot.len());
            for cx in 0..cols {
                let x = area.left() + cx as u16;
                if x >= area.right() || x >= buf.area.right() {
                    break;
                }
                let ct = color_for(top.get(cx).copied().unwrap_or(' '));
                let cb = color_for(bot.get(cx).copied().unwrap_or(' '));
                let cell = &mut buf[(x, y)];
                match (ct, cb) {
                    // Both transparent: leave the painted backdrop untouched.
                    (None, None) => {}
                    // Top pixel only — upper half block, lower half is the backdrop.
                    (Some(t), None) => {
                        cell.set_char('▀');
                        cell.fg = t;
                    }
                    // Bottom pixel only — lower half block, upper half is the backdrop.
                    (None, Some(b)) => {
                        cell.set_char('▄');
                        cell.fg = b;
                    }
                    // Both pixels — one full cell split by the half block.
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

    /// The art stays within its declared cell footprint — `WIDTH` columns and
    /// `HEIGHT` cells (⌈rows/2⌉) — so callers can center it by its constants.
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

    /// Rendering into an exact-size buffer draws the figure (some ember, some steel)
    /// and never panics.
    #[test]
    fn renders_the_figure() {
        let (w, h) = (SentinelMascot::WIDTH, SentinelMascot::HEIGHT);
        let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
        SentinelMascot::new().render(buf.area, &mut buf);

        let has_ember = buf
            .content
            .iter()
            .any(|c| c.fg == EMBER_EYE || c.bg == EMBER_EYE);
        let has_steel = buf
            .content
            .iter()
            .any(|c| c.fg == ARMOR_LIGHT || c.bg == ARMOR_LIGHT);
        let has_glyph = buf.content.iter().any(|c| c.symbol() == "▀");
        assert!(has_ember, "the sentinel must have its glowing ember eyes");
        assert!(has_steel, "the sentinel must have bright steel armour");
        assert!(has_glyph, "the figure renders with half-block glyphs");
    }

    /// A buffer far too small to hold the sentinel must not panic — it clips to what
    /// fits, mirroring ratatui's own mascot behaviour.
    #[test]
    fn render_in_minimal_buffer_does_not_panic() {
        let mut buf = Buffer::empty(Rect::new(0, 0, 1, 1));
        SentinelMascot::new().render(buf.area, &mut buf);
    }
}
