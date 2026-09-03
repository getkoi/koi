//! `sj switch` picker: UI on `/dev/tty`, selected path on stdout.

use crate::home::Home;
use crate::list::{self, WorktreeInfo};
use crate::tty::{self, ACCENT, BONE, MUTED};
use anyhow::{anyhow, bail, Result};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, MouseButton, MouseEventKind};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph};
use ratatui::{Frame, Terminal};
use std::fs::OpenOptions;
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use std::time::Duration;

/// Print JSON of worktrees, newest directory mtime first.
pub fn write_json(home: &Home, mut out: impl Write) -> Result<()> {
    let inv = list::collect(home, false)?;
    let rows: Vec<&WorktreeInfo> = inv.worktrees_by_mtime();
    serde_json::to_writer_pretty(&mut out, &rows)?;
    writeln!(out)?;
    Ok(())
}

/// Interactive picker. Returns the selected path, or `None` if cancelled.
pub fn pick(home: &Home) -> Result<Option<PathBuf>> {
    let inv = list::collect(home, false)?;
    let rows = inv.worktrees_by_mtime();
    if rows.is_empty() {
        bail!("no worktrees — sj new <repo> <task> first");
    }
    pick_rows(&rows)
}

fn pick_rows(rows: &[&WorktreeInfo]) -> Result<Option<PathBuf>> {
    match OpenOptions::new().read(true).write(true).open("/dev/tty") {
        Ok(tty) => crate::tty::on_tty(tty, |term| run_picker(term, rows)),
        Err(_) if io::stdout().is_terminal() => {
            crate::tty::on_stdout(|term| run_picker(term, rows))
        }
        Err(_) => bail!("sj switch needs a TTY (or pass --json)"),
    }
}

struct Picker<'a> {
    rows: &'a [&'a WorktreeInfo],
    state: ListState,
    list_area: Rect,
}

fn run_picker<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
    rows: &[&WorktreeInfo],
) -> Result<Option<PathBuf>> {
    let mut p = Picker {
        rows,
        state: ListState::default().with_selected(Some(0)),
        list_area: Rect::default(),
    };
    loop {
        terminal
            .draw(|f| draw_picker(f, &mut p))
            .map_err(|e| anyhow!("{e}"))?;
        if !event::poll(Duration::from_millis(250))? {
            continue;
        }
        match event::read()? {
            Event::Key(k) if matches!(k.kind, KeyEventKind::Press | KeyEventKind::Repeat) => {
                match k.code {
                    KeyCode::Esc | KeyCode::Char('q') => return Ok(None),
                    KeyCode::Enter | KeyCode::Char('\n') | KeyCode::Char('\r') => {
                        return Ok(selected_path(&p));
                    }
                    KeyCode::Up | KeyCode::Char('k') => move_p(&mut p, -1),
                    KeyCode::Down | KeyCode::Char('j') => move_p(&mut p, 1),
                    _ => {}
                }
            }
            Event::Mouse(m) => match m.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    if let Some(i) = tty::row_index(p.list_area, m.row, p.rows.len()) {
                        p.state.select(Some(i));
                        return Ok(selected_path(&p));
                    }
                }
                MouseEventKind::ScrollUp => move_p(&mut p, -1),
                MouseEventKind::ScrollDown => move_p(&mut p, 1),
                _ => {}
            },
            Event::Resize(_, _) => {}
            _ => {}
        }
    }
}

fn selected_path(p: &Picker<'_>) -> Option<PathBuf> {
    p.state
        .selected()
        .and_then(|i| p.rows.get(i))
        .map(|w| w.path.clone())
}

fn move_p(p: &mut Picker<'_>, delta: i32) {
    let n = p.rows.len() as i32;
    if n == 0 {
        return;
    }
    let i = p.state.selected().unwrap_or(0) as i32;
    p.state.select(Some((i + delta).clamp(0, n - 1) as usize));
}

fn draw_picker(f: &mut Frame, p: &mut Picker<'_>) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(3),
            Constraint::Length(1),
        ])
        .split(f.area());
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                " shinju switch ",
                Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
            ),
            Span::styled(" most recent first", Style::default().fg(MUTED)),
        ])),
        chunks[0],
    );
    p.list_area = chunks[1];
    let items: Vec<ListItem> = p
        .rows
        .iter()
        .map(|w| ListItem::new(format!("{}/{}  {}", w.repo, w.task, w.path.display())))
        .collect();
    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" worktrees ")
                .border_style(Style::default().fg(ACCENT)),
        )
        .highlight_style(tty::list_highlight())
        .highlight_symbol("› ");
    f.render_stateful_widget(list, chunks[1], &mut p.state);
    f.render_widget(
        Paragraph::new(Line::from(vec![Span::styled(
            " [enter]/click select  [q] cancel ",
            Style::default().fg(BONE),
        )])),
        chunks[2],
    );
}
