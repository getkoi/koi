//! Interactive UI on `/dev/tty` so stdout can carry a selected path.

use anyhow::Result;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::Terminal;
use std::fs::File;
use std::io;

pub const ACCENT: Color = Color::Rgb(0xcb, 0xa6, 0xf7);
pub const BONE: Color = Color::Rgb(0xc0, 0xca, 0xf5);
pub const MUTED: Color = Color::Rgb(0x56, 0x5f, 0x89);
const HIGHLIGHT_BG: Color = Color::Rgb(0x41, 0x48, 0x68);

pub fn list_highlight() -> Style {
    Style::default()
        .fg(BONE)
        .bg(HIGHLIGHT_BG)
        .add_modifier(Modifier::BOLD)
}

pub fn row_index(area: Rect, row: u16, len: usize) -> Option<usize> {
    if len == 0 || row <= area.y {
        return None;
    }
    let i = row.saturating_sub(area.y.saturating_add(1)) as usize;
    (i < len).then_some(i)
}

struct RawModeGuard;

impl RawModeGuard {
    fn enter() -> Result<Self> {
        enable_raw_mode()?;
        Ok(Self)
    }
}

impl Drop for RawModeGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
    }
}

pub fn on_tty<F, T>(mut tty: File, f: F) -> Result<T>
where
    F: FnOnce(&mut Terminal<CrosstermBackend<File>>) -> Result<T>,
{
    let _raw = RawModeGuard::enter()?;
    execute!(tty, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(tty);
    let mut terminal = Terminal::new(backend)?;
    let res = f(&mut terminal);
    let _ = execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    );
    res
}

struct StdoutUiGuard;

impl Drop for StdoutUiGuard {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), DisableMouseCapture);
        ratatui::restore();
    }
}

pub fn on_stdout<F, T>(f: F) -> Result<T>
where
    F: FnOnce(&mut ratatui::DefaultTerminal) -> Result<T>,
{
    let mut terminal = ratatui::init();
    let _guard = StdoutUiGuard;
    execute!(io::stdout(), EnableMouseCapture)?;
    f(&mut terminal)
}
