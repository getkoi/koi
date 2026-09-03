//! Interactive UI on `/dev/tty` so stdout can carry a selected path.

use anyhow::Result;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::Terminal;
use std::fs::File;
use std::io;

pub fn on_tty<F, T>(mut tty: File, f: F) -> Result<T>
where
    F: FnOnce(&mut Terminal<CrosstermBackend<File>>) -> Result<T>,
{
    enable_raw_mode()?;
    execute!(tty, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(tty);
    let mut terminal = Terminal::new(backend)?;
    let res = f(&mut terminal);
    let _ = execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    );
    let _ = disable_raw_mode();
    res
}

pub fn on_stdout<F, T>(f: F) -> Result<T>
where
    F: FnOnce(&mut ratatui::DefaultTerminal) -> Result<T>,
{
    let mut terminal = ratatui::init();
    execute!(io::stdout(), EnableMouseCapture)?;
    let res = f(&mut terminal);
    let _ = execute!(io::stdout(), DisableMouseCapture);
    ratatui::restore();
    res
}
