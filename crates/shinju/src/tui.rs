//! Two-pane browse TUI (caches | worktrees). Enter prints a worktree path.

use crate::home::Home;
use crate::list::{self, CacheInfo, Inventory, WorktreeInfo};
use crate::size::format_bytes;
use anyhow::{anyhow, bail, Result};
use ratatui::crossterm::event::{
    self, Event, KeyCode, KeyEventKind, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph};
use ratatui::{Frame, Terminal};
use std::fs::OpenOptions;
use std::io::{self, IsTerminal};
use std::path::PathBuf;
use std::time::Duration;

const ACCENT: Color = Color::Rgb(0xcb, 0xa6, 0xf7);
const BONE: Color = Color::Rgb(0xc0, 0xca, 0xf5);
const MUTED: Color = Color::Rgb(0x56, 0x5f, 0x89);

enum Pane {
    Caches,
    Worktrees,
}

struct State {
    inv: Inventory,
    pane: Pane,
    caches: ListState,
    trees: ListState,
    status: String,
    left: Rect,
    right: Rect,
}

impl State {
    fn new(inv: Inventory) -> Self {
        let mut caches = ListState::default();
        if !inv.caches.is_empty() {
            caches.select(Some(0));
        }
        let mut trees = ListState::default();
        let has_trees = inv.caches.first().is_some_and(|c| !c.worktrees.is_empty());
        if has_trees {
            trees.select(Some(0));
        }
        Self {
            inv,
            pane: if has_trees {
                Pane::Worktrees
            } else {
                Pane::Caches
            },
            caches,
            trees,
            status: String::new(),
            left: Rect::default(),
            right: Rect::default(),
        }
    }

    fn selected_cache(&self) -> Option<&CacheInfo> {
        self.caches.selected().and_then(|i| self.inv.caches.get(i))
    }

    fn selected_worktree(&self) -> Option<&WorktreeInfo> {
        let c = self.selected_cache()?;
        self.trees.selected().and_then(|i| c.worktrees.get(i))
    }

    fn clamp_tree_sel(&mut self) {
        let n = self
            .selected_cache()
            .map(|c| c.worktrees.len())
            .unwrap_or(0);
        if n == 0 {
            self.trees.select(None);
        } else if self.trees.selected().is_none_or(|i| i >= n) {
            self.trees.select(Some(0));
        }
    }

    fn move_sel(&mut self, delta: i32) {
        match self.pane {
            Pane::Caches => {
                let n = self.inv.caches.len();
                if n == 0 {
                    return;
                }
                // One cache: arrows cannot move the left pane, so drive worktrees
                // the same way `sj switch` does.
                if n == 1 {
                    self.pane = Pane::Worktrees;
                    self.move_trees(delta);
                    return;
                }
                let i = self.caches.selected().unwrap_or(0) as i32;
                let next = (i + delta).clamp(0, n as i32 - 1) as usize;
                self.caches.select(Some(next));
                self.clamp_tree_sel();
            }
            Pane::Worktrees => self.move_trees(delta),
        }
    }

    fn move_trees(&mut self, delta: i32) {
        let n = self
            .selected_cache()
            .map(|c| c.worktrees.len())
            .unwrap_or(0);
        if n == 0 {
            return;
        }
        let i = self.trees.selected().unwrap_or(0) as i32;
        let next = (i + delta).clamp(0, n as i32 - 1) as usize;
        self.trees.select(Some(next));
    }

    fn click(&mut self, col: u16, row: u16) {
        let contains = |r: Rect| {
            col >= r.x
                && col < r.x.saturating_add(r.width)
                && row >= r.y
                && row < r.y.saturating_add(r.height)
        };
        if contains(self.left) {
            self.pane = Pane::Caches;
            if let Some(i) = row_index(self.left, row, self.inv.caches.len()) {
                self.caches.select(Some(i));
                self.clamp_tree_sel();
            }
        } else if contains(self.right) {
            self.pane = Pane::Worktrees;
            let n = self
                .selected_cache()
                .map(|c| c.worktrees.len())
                .unwrap_or(0);
            if let Some(i) = row_index(self.right, row, n) {
                self.trees.select(Some(i));
            }
        }
    }
}

fn row_index(area: Rect, row: u16, len: usize) -> Option<usize> {
    if len == 0 || row <= area.y {
        return None;
    }
    let inner_y = row.saturating_sub(area.y.saturating_add(1));
    let i = inner_y as usize;
    if i < len {
        Some(i)
    } else {
        None
    }
}

/// Browse caches and worktrees. `Some(path)` if Enter selected a worktree.
pub fn run(home: &Home) -> Result<Option<PathBuf>> {
    let inv = list::collect(home, false)?;
    let mut state = State::new(inv);
    match OpenOptions::new().read(true).write(true).open("/dev/tty") {
        Ok(tty) => crate::tty::on_tty(tty, |term| loop_ui(home, term, &mut state)),
        Err(_) if io::stdout().is_terminal() => {
            crate::tty::on_stdout(|term| loop_ui(home, term, &mut state))
        }
        Err(_) => bail!("sj needs a TTY"),
    }
}

fn loop_ui<B: ratatui::backend::Backend>(
    home: &Home,
    terminal: &mut Terminal<B>,
    state: &mut State,
) -> Result<Option<PathBuf>> {
    loop {
        terminal
            .draw(|f| draw(f, state))
            .map_err(|e| anyhow!("{e}"))?;
        if !event::poll(Duration::from_millis(250))? {
            continue;
        }
        match event::read()? {
            Event::Key(k) if matches!(k.kind, KeyEventKind::Press | KeyEventKind::Repeat) => {
                match k.code {
                    KeyCode::Char('q') | KeyCode::Esc => return Ok(None),
                    KeyCode::Enter | KeyCode::Char('\n') | KeyCode::Char('\r') => {
                        if let Some(wt) = state.selected_worktree() {
                            return Ok(Some(wt.path.clone()));
                        }
                        state.status = "no worktree".into();
                    }
                    KeyCode::Char('f') => match list::collect(home, true) {
                        Ok(inv) => {
                            state.inv = inv;
                            if state.caches.selected().is_none() && !state.inv.caches.is_empty() {
                                state.caches.select(Some(0));
                            }
                            state.clamp_tree_sel();
                            state.status = "fetched".into();
                        }
                        Err(e) => state.status = format!("fetch failed: {e}"),
                    },
                    KeyCode::Tab => {
                        state.pane = match state.pane {
                            Pane::Caches => Pane::Worktrees,
                            Pane::Worktrees => Pane::Caches,
                        };
                    }
                    KeyCode::Left => state.pane = Pane::Caches,
                    KeyCode::Right => state.pane = Pane::Worktrees,
                    KeyCode::Up | KeyCode::Char('k') => state.move_sel(-1),
                    KeyCode::Down | KeyCode::Char('j') => state.move_sel(1),
                    _ => {}
                }
            }
            Event::Mouse(m) => handle_mouse(state, m),
            Event::Resize(_, _) => {}
            _ => {}
        }
    }
}

fn handle_mouse(state: &mut State, mouse: MouseEvent) {
    match mouse.kind {
        MouseEventKind::Down(MouseButton::Left) => state.click(mouse.column, mouse.row),
        MouseEventKind::ScrollUp => state.move_sel(-1),
        MouseEventKind::ScrollDown => state.move_sel(1),
        _ => {}
    }
}

fn draw(f: &mut Frame, state: &mut State) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(3),
            Constraint::Length(1),
        ])
        .split(f.area());
    let header = Line::from(vec![
        Span::styled(
            " shinju ",
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" {}", state.inv.home.display()),
            Style::default().fg(MUTED),
        ),
    ]);
    f.render_widget(Paragraph::new(header), chunks[0]);

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(38), Constraint::Percentage(62)])
        .split(chunks[1]);
    state.left = body[0];
    state.right = body[1];

    let left_title = match state.pane {
        Pane::Caches => " caches ",
        Pane::Worktrees => " caches",
    };
    let right_title = match state.pane {
        Pane::Caches => " worktrees",
        Pane::Worktrees => " worktrees ",
    };
    let left_block = Block::default()
        .borders(Borders::ALL)
        .title(left_title)
        .border_style(pane_border(matches!(state.pane, Pane::Caches)));
    let right_block = Block::default()
        .borders(Borders::ALL)
        .title(right_title)
        .border_style(pane_border(matches!(state.pane, Pane::Worktrees)));

    let cache_items: Vec<ListItem> = if state.inv.caches.is_empty() {
        vec![ListItem::new(Span::styled(
            "sj add <url>",
            Style::default().fg(MUTED),
        ))]
    } else {
        state
            .inv
            .caches
            .iter()
            .map(|c| ListItem::new(format!("{}  {}", c.name, format_bytes(c.size_bytes))))
            .collect()
    };
    let caches = List::new(cache_items)
        .block(left_block)
        .highlight_style(
            Style::default()
                .fg(BONE)
                .bg(Color::Rgb(0x41, 0x48, 0x68))
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("› ");
    f.render_stateful_widget(caches, body[0], &mut state.caches);

    let tree_items: Vec<ListItem> = match state.selected_cache() {
        None => vec![ListItem::new(Span::styled(
            "no cache",
            Style::default().fg(MUTED),
        ))],
        Some(c) if c.worktrees.is_empty() => vec![ListItem::new(Span::styled(
            "sj new <repo> <task>",
            Style::default().fg(MUTED),
        ))],
        Some(c) => c
            .worktrees
            .iter()
            .map(|w| {
                let koi = if w.koi { " koi" } else { "" };
                ListItem::new(format!(
                    "{}  {}  {}{}",
                    w.task,
                    format_bytes(w.size_bytes),
                    w.status.as_str(),
                    koi
                ))
            })
            .collect(),
    };
    let trees = List::new(tree_items)
        .block(right_block)
        .highlight_style(
            Style::default()
                .fg(BONE)
                .bg(Color::Rgb(0x41, 0x48, 0x68))
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("› ");
    f.render_stateful_widget(trees, body[1], &mut state.trees);

    let path = state
        .selected_worktree()
        .map(|w| w.path.display().to_string())
        .or_else(|| state.selected_cache().map(|c| c.path.display().to_string()))
        .unwrap_or_default();
    let extra = if state.status.is_empty() {
        String::new()
    } else {
        format!(" · {}", state.status)
    };
    let footer = Line::from(vec![
        chip("[enter]", "switch"),
        chip("[←→]/[tab]", "pane"),
        chip("[f]", "fetch"),
        chip("[q]", "quit"),
        Span::styled(format!("  {path}{extra}"), Style::default().fg(MUTED)),
    ]);
    f.render_widget(Paragraph::new(footer), chunks[2]);
}

fn pane_border(active: bool) -> Style {
    if active {
        Style::default().fg(ACCENT)
    } else {
        Style::default().fg(MUTED)
    }
}

fn chip<'a>(key: &'a str, label: &'a str) -> Span<'a> {
    Span::styled(format!(" {key} {label} "), Style::default().fg(BONE))
}
