//! ratatui terminal UI — a live cockpit over the supervisor.
//!
//! Layout: header (agent · model · mode · cost) · phases | agent log · footer
//! (controls / gated prompt). Keys: [space] advance · [a] toggle auto · [g]
//! approve gated · [q]/Esc quit. The UI is just another `SupervisorEvent`
//! consumer; the supervisor runs in a `drive` task and is steered via `Control`.

use crate::config::RunConfig;
use crate::connector::{AgentConnector, ProgressEvent};
use crate::domain::{Phase, PhaseStatus, RunRecord};
use crate::supervisor::{Control, Supervisor, SupervisorEvent};
use crate::{ledger, worklog};
use anyhow::Result;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use ratatui::{
    crossterm::event::{self, Event, KeyCode, KeyEventKind},
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, List, ListItem, Paragraph, Wrap},
    Frame,
};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

const LOG_CAP: usize = 1000;

struct UiState {
    cfg: RunConfig,
    phases: Vec<Phase>,
    ledger: Vec<RunRecord>,
    log: VecDeque<String>,
    status: String,
    auto: bool,
    running: Option<String>,
    /// The model the running (or last) phase reported; shown in the header.
    model: Option<String>,
    awaiting_gated: Option<(String, String)>,
    total_cost: f64,
    total_tokens: u64,
    done: bool,
    /// Partial agent-text line being streamed (flushed on newline / next event).
    cur: String,
}

impl UiState {
    fn new(cfg: RunConfig) -> Self {
        let auto = cfg.auto;
        let mut s = Self {
            cfg,
            phases: Vec::new(),
            ledger: Vec::new(),
            log: VecDeque::new(),
            status: "starting…".to_string(),
            auto,
            running: None,
            model: None,
            awaiting_gated: None,
            total_cost: 0.0,
            total_tokens: 0,
            done: false,
            cur: String::new(),
        };
        s.refresh_phases();
        s.refresh_ledger();
        s
    }

    fn refresh_phases(&mut self) {
        if let Ok(p) = worklog::parse(&self.cfg.worklog_path()) {
            self.phases = p;
        }
    }

    fn refresh_ledger(&mut self) {
        self.ledger = ledger::read(&self.cfg.ledger_path());
    }

    fn push(&mut self, line: impl Into<String>) {
        self.log.push_back(line.into());
        while self.log.len() > LOG_CAP {
            self.log.pop_front();
        }
    }

    /// Append streamed agent text, flushing complete lines into the log.
    fn accumulate(&mut self, t: &str) {
        self.cur.push_str(t);
        while let Some(i) = self.cur.find('\n') {
            let line = self.cur[..i].trim_end().to_string();
            self.cur.replace_range(..=i, "");
            self.push(line);
        }
    }

    /// Flush any partial agent-text line into the log.
    fn flush_cur(&mut self) {
        if !self.cur.is_empty() {
            let line = std::mem::take(&mut self.cur);
            self.push(line.trim_end().to_string());
        }
    }

    fn apply_event(&mut self, ev: SupervisorEvent) {
        // Flush streamed agent text before any non-text event so ordering holds.
        if !matches!(ev, SupervisorEvent::Progress(ProgressEvent::AgentText(_))) {
            self.flush_cur();
        }
        match ev {
            SupervisorEvent::Log(m) => self.push(format!("· {m}")),
            SupervisorEvent::ModeChanged { auto } => {
                self.auto = auto;
                self.status = if auto { "auto".into() } else { "step".into() };
            }
            SupervisorEvent::AwaitingAdvance => {
                self.running = None;
                if self.awaiting_gated.is_none() {
                    self.status = "waiting — [space] to advance".into();
                }
            }
            SupervisorEvent::AwaitingGated { id, title } => {
                self.running = None;
                self.status = format!("🔒 {id} gated");
                self.awaiting_gated = Some((id, title));
            }
            SupervisorEvent::PhaseStarted { id, title } => {
                self.awaiting_gated = None;
                self.running = Some(id.clone());
                self.status = format!("running {id}");
                self.refresh_phases();
                self.push(format!("▶ {id} — {title}"));
            }
            SupervisorEvent::Progress(p) => match p {
                ProgressEvent::AgentText(t) => self.accumulate(&t),
                ProgressEvent::ToolCall { name, detail } => {
                    if detail.is_empty() {
                        self.push(format!("⚙ {name}"));
                    } else {
                        self.push(format!("⚙ {name} · {detail}"));
                    }
                }
                ProgressEvent::FileEdit { path } => self.push(format!("✎ {path}")),
                ProgressEvent::Model(m) => {
                    self.push(format!("⊙ model: {m}"));
                    self.model = Some(m);
                }
                ProgressEvent::Notice(n) => self.push(format!("… {n}")),
                ProgressEvent::Raw(r) => {
                    let r: String = r.chars().take(200).collect();
                    self.push(format!("? {r}"));
                }
            },
            SupervisorEvent::PhaseVerified {
                id,
                gate_passed,
                advanced,
                commit_made,
                cost_usd,
                tokens,
            } => {
                self.running = None;
                self.total_cost += cost_usd.unwrap_or(0.0);
                self.total_tokens += tokens.unwrap_or(0);
                self.refresh_phases();
                self.refresh_ledger();
                self.push(format!(
                    "✔ {id} — advanced={advanced} commit={commit_made} gate={}",
                    if gate_passed { "green" } else { "red" }
                ));
            }
            SupervisorEvent::Halted(r) => {
                self.running = None;
                self.status = format!("HALT — {r}");
                self.push(format!("⚠ {r}"));
            }
            SupervisorEvent::Completed => {
                self.running = None;
                self.done = true;
                self.status = "complete — no pending phases".into();
                self.push("✓ complete".to_string());
            }
        }
    }
}

/// Compact token count: `18.0k`, `950`, `1.2M`.
fn fmt_tokens(n: u64) -> String {
    match n {
        0 => "0".to_string(),
        n if n >= 1_000_000 => format!("{:.1}M", n as f64 / 1_000_000.0),
        n if n >= 1_000 => format!("{:.1}k", n as f64 / 1_000.0),
        n => n.to_string(),
    }
}

/// One ledger row: outcome mark · phase · cost · tokens.
fn ledger_line(r: &RunRecord) -> String {
    let mark = if r.advanced && r.commit_made && r.gate_passed {
        "✔"
    } else {
        "✗"
    };
    let cost = r
        .cost_usd
        .map(|c| format!("${c:.4}"))
        .unwrap_or_else(|| "—".into());
    let toks = r.tokens.map(fmt_tokens).unwrap_or_else(|| "—".into());
    let model = r.model.as_deref().unwrap_or("—");
    format!("{mark} {}  {model}  {cost}  {toks}", r.phase)
}

fn glyph(p: &Phase) -> &'static str {
    let lock = if p.gated { "🔒" } else { "  " };
    let s = match p.status {
        PhaseStatus::Pending => "⬜",
        PhaseStatus::InProgress => "🟡",
        PhaseStatus::Done => "✅",
    };
    // Two-glyph prefix; leak a tiny static via match to keep &'static str.
    match (lock, s) {
        ("🔒", "⬜") => "🔒⬜",
        ("🔒", "🟡") => "🔒🟡",
        ("🔒", "✅") => "🔒✅",
        (_, "🟡") => "  🟡",
        (_, "✅") => "  ✅",
        _ => "  ⬜",
    }
}

fn ui(f: &mut Frame, s: &UiState) {
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .split(f.area());

    // Header
    let mode = if s.auto { "AUTO" } else { "STEP" };
    let model = s.model.as_deref().unwrap_or("—");
    let header = Paragraph::new(Line::from(format!(
        " junji   {} · {model}   mode={mode}   cost=${:.4}   tok={}   {} ",
        s.cfg.agent,
        s.total_cost,
        fmt_tokens(s.total_tokens),
        s.status
    )))
    .block(Block::bordered());
    f.render_widget(header, outer[0]);

    // Body
    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .split(outer[1]);

    // Left column: phases (top) over recent runs from the ledger (bottom).
    let left = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
        .split(body[0]);

    let items: Vec<ListItem> = s
        .phases
        .iter()
        .map(|p| {
            let text = format!("{} {} — {}", glyph(p), p.id, p.title);
            let mut style = Style::default();
            if s.running.as_deref() == Some(p.id.as_str()) {
                style = style.fg(Color::Yellow).add_modifier(Modifier::BOLD);
            }
            ListItem::new(Line::from(text)).style(style)
        })
        .collect();
    f.render_widget(
        List::new(items).block(Block::bordered().title("phases")),
        left[0],
    );

    // Recent runs (ledger), newest last, scrolled to the bottom.
    let runs: Vec<Line> = s
        .ledger
        .iter()
        .map(|r| Line::from(ledger_line(r)))
        .collect();
    let runs_h = left[1].height.saturating_sub(2);
    let runs_scroll = (runs.len() as u16).saturating_sub(runs_h);
    let ledger_pane = Paragraph::new(runs)
        .block(Block::bordered().title("runs (ledger)"))
        .scroll((runs_scroll, 0));
    f.render_widget(ledger_pane, left[1]);

    // Streaming agent log, scrolled to the bottom.
    let lines: Vec<Line> = s.log.iter().map(|l| Line::from(l.as_str())).collect();
    let inner_h = body[1].height.saturating_sub(2);
    let scroll = (lines.len() as u16).saturating_sub(inner_h);
    let log = Paragraph::new(lines)
        .block(Block::bordered().title("agent"))
        .wrap(Wrap { trim: false })
        .scroll((scroll, 0));
    f.render_widget(log, body[1]);

    // Footer
    let footer = if let Some((id, _)) = &s.awaiting_gated {
        format!(" 🔒 {id} needs approval — [g] run it · [q] quit ")
    } else if s.done {
        " done — [q] quit ".to_string()
    } else {
        " [space] advance  [a] auto/step  [x] abort  [g] approve gated  [q] quit ".to_string()
    };
    f.render_widget(Paragraph::new(footer).block(Block::bordered()), outer[2]);
}

/// Spawn a blocking thread that forwards key presses to the async loop.
fn spawn_input(key_tx: UnboundedSender<Event>, quit: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        while !quit.load(Ordering::Relaxed) {
            match event::poll(Duration::from_millis(100)) {
                Ok(true) => {
                    if let Ok(ev) = event::read() {
                        if key_tx.send(ev).is_err() {
                            break;
                        }
                    }
                }
                Ok(false) => {}
                Err(_) => break,
            }
        }
    });
}

pub async fn run(cfg: RunConfig, connector: Box<dyn AgentConnector>) -> Result<()> {
    let start_auto = cfg.auto;
    let sup = Supervisor::new(cfg.clone(), connector);

    let (ev_tx, mut ev_rx) = unbounded_channel::<SupervisorEvent>();
    let (ctrl_tx, ctrl_rx) = unbounded_channel::<Control>();
    let drive = tokio::spawn(sup.drive(ctrl_rx, ev_tx, start_auto));

    let (key_tx, mut key_rx) = unbounded_channel::<Event>();
    let quit = Arc::new(AtomicBool::new(false));
    spawn_input(key_tx, quit.clone());

    let mut terminal = ratatui::init();
    let mut state = UiState::new(cfg);
    let mut tick = tokio::time::interval(Duration::from_millis(120));

    let res: Result<()> = 'main: loop {
        if let Err(e) = terminal.draw(|f| ui(f, &state)) {
            break 'main Err(e.into());
        }
        tokio::select! {
            _ = tick.tick() => {}
            Some(ev) = ev_rx.recv() => state.apply_event(ev),
            Some(Event::Key(k)) = key_rx.recv() => {
                if k.kind == KeyEventKind::Press {
                    match k.code {
                        KeyCode::Char('q') | KeyCode::Esc => {
                            let _ = ctrl_tx.send(Control::Quit);
                            break 'main Ok(());
                        }
                        KeyCode::Char(' ') => { let _ = ctrl_tx.send(Control::Proceed); }
                        KeyCode::Char('a') => { let _ = ctrl_tx.send(Control::ToggleAuto); }
                        KeyCode::Char('x') => { let _ = ctrl_tx.send(Control::Abort); }
                        KeyCode::Char('g') => {
                            let _ = ctrl_tx.send(Control::ApproveGated);
                            state.awaiting_gated = None;
                        }
                        _ => {}
                    }
                }
            }
        }
    };

    quit.store(true, Ordering::Relaxed);
    ratatui::restore();
    drive.abort();
    res
}
