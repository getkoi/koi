//! Watch cockpit: a [`SupervisorEvent`] view over [`crate::watch::run_watch`].
//!
//! Layout: header · context gauge · inbox · stream · footer. Default palette is
//! `terminal`. Hours via `--theme` / `[t]`. Keys `[q]` `[x]` `[r]` `[p]` `[t]`;
//! the footer names them on the right (`q quit` · `x abort` · `r retry` ·
//! `p poll` · `t theme`).

use crate::approval::{parse_line, ChannelApprover, Decision, Stop};
use crate::cli::ThemeArg;
use crate::dispatch::Inherit;
use crate::host::Gh;
use crate::inbox::ThreadState;
use crate::watch::{
    format_header, run_watch, Control, HeaderStatus, InboxRow, Overlay, SupervisorEvent,
};
use anyhow::Result;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc::{unbounded_channel, Receiver, UnboundedSender};
use tori::{NativeAcpConnector, ProgressEvent, PROGRESS_CHANNEL_CAP};

use ratatui::{
    crossterm::event::{self, Event, KeyCode, KeyEventKind},
    layout::{Alignment, Constraint, Direction, Layout, Margin, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Clear, LineGauge, Paragraph},
    Frame,
};

const LOG_LINE_CAP: usize = 300;
const LOG_BYTE_BUDGET: usize = 256 * 1024;
const CUR_BYTE_CAP: usize = 64 * 1024;
const CTX_WARN: f64 = 0.70;
const CTX_ALERT: f64 = 0.85;
/// Right-side key cheat sheet. All ASCII; width is [`FOOTER_LEGEND`].len().
const FOOTER_LEGEND: &str = "q quit  x abort  r retry  p poll  t theme ";

#[derive(Clone, Copy)]
struct Theme {
    name: &'static str,
    bg: Color,
    working: Color,
    agent: Color,
    host: Color,
    file: Color,
    think: Color,
    quiet: Color,
    halt: Color,
    parked: Color,
    mute: Color,
    rule: Color,
    border: Color,
    gauge_lo: (u8, u8, u8),
    gauge_mid: (u8, u8, u8),
    gauge_hi: (u8, u8, u8),
    grad_a: (u8, u8, u8),
    grad_b: (u8, u8, u8),
}

const YORU: Theme = Theme {
    name: "yoru",
    bg: Color::Rgb(19, 26, 42),
    working: Color::Rgb(210, 170, 247),
    agent: Color::Rgb(203, 197, 236),
    host: Color::Rgb(126, 212, 222),
    file: Color::Rgb(137, 206, 187),
    think: Color::Rgb(86, 94, 110),
    quiet: Color::Rgb(149, 216, 152),
    halt: Color::Rgb(223, 74, 93),
    parked: Color::Rgb(246, 210, 151),
    mute: Color::Rgb(171, 166, 198),
    rule: Color::Rgb(64, 72, 88),
    border: Color::Rgb(64, 72, 88),
    gauge_lo: (149, 216, 152),
    gauge_mid: (246, 210, 151),
    gauge_hi: (223, 74, 93),
    grad_a: (210, 170, 247),
    grad_b: (251, 203, 255),
};

const YOI: Theme = Theme {
    name: "yoi",
    bg: Color::Rgb(35, 40, 57),
    working: Color::Rgb(208, 163, 232),
    agent: Color::Rgb(213, 202, 241),
    host: Color::Rgb(126, 212, 222),
    file: Color::Rgb(137, 206, 187),
    think: Color::Rgb(104, 110, 128),
    quiet: Color::Rgb(141, 209, 148),
    halt: Color::Rgb(237, 87, 101),
    parked: Color::Rgb(238, 204, 144),
    mute: Color::Rgb(174, 165, 196),
    rule: Color::Rgb(76, 82, 99),
    border: Color::Rgb(76, 82, 99),
    gauge_lo: (141, 209, 148),
    gauge_mid: (238, 204, 144),
    gauge_hi: (237, 87, 101),
    grad_a: (208, 163, 232),
    grad_b: (247, 196, 245),
};

const ASA: Theme = Theme {
    name: "asa",
    bg: Color::Rgb(53, 54, 72),
    working: Color::Rgb(211, 155, 212),
    agent: Color::Rgb(214, 193, 230),
    host: Color::Rgb(126, 212, 222),
    file: Color::Rgb(137, 206, 187),
    think: Color::Rgb(113, 115, 133),
    quiet: Color::Rgb(131, 203, 145),
    halt: Color::Rgb(245, 95, 98),
    parked: Color::Rgb(230, 198, 137),
    mute: Color::Rgb(180, 163, 193),
    rule: Color::Rgb(91, 92, 109),
    border: Color::Rgb(91, 92, 109),
    gauge_lo: (131, 203, 145),
    gauge_mid: (230, 198, 137),
    gauge_hi: (245, 95, 98),
    grad_a: (211, 155, 212),
    grad_b: (248, 188, 227),
};

const HIRU: Theme = Theme {
    name: "hiru",
    bg: Color::Rgb(229, 237, 255),
    working: Color::Rgb(103, 67, 125),
    agent: Color::Rgb(58, 60, 76),
    host: Color::Rgb(2, 113, 122),
    file: Color::Rgb(37, 107, 91),
    think: Color::Rgb(146, 152, 166),
    quiet: Color::Rgb(33, 101, 45),
    halt: Color::Rgb(173, 16, 52),
    parked: Color::Rgb(133, 101, 43),
    mute: Color::Rgb(85, 87, 104),
    rule: Color::Rgb(180, 186, 202),
    border: Color::Rgb(180, 186, 202),
    gauge_lo: (33, 101, 45),
    gauge_mid: (133, 101, 43),
    gauge_hi: (173, 16, 52),
    grad_a: (103, 67, 125),
    grad_b: (141, 94, 143),
};

const TERMINAL: Theme = Theme {
    name: "terminal",
    bg: Color::Reset,
    working: Color::Magenta,
    agent: Color::Reset,
    host: Color::Cyan,
    file: Color::LightCyan,
    think: Color::DarkGray,
    quiet: Color::Green,
    halt: Color::Red,
    parked: Color::Yellow,
    mute: Color::DarkGray,
    rule: Color::DarkGray,
    border: Color::DarkGray,
    gauge_lo: (0, 0, 0),
    gauge_mid: (0, 0, 0),
    gauge_hi: (0, 0, 0),
    grad_a: (1, 0, 0),
    grad_b: (0, 1, 0),
};

impl Theme {
    fn is_terminal(self) -> bool {
        matches!(self.name, "terminal")
    }
}

const THEMES: &[Theme] = &[TERMINAL, YORU, YOI, ASA, HIRU];

fn theme_idx_for(hour: ThemeArg) -> usize {
    match hour {
        ThemeArg::Terminal => 0,
        ThemeArg::Yoru => 1,
        ThemeArg::Yoi => 2,
        ThemeArg::Asa => 3,
        ThemeArg::Hiru => 4,
    }
}

fn append_capped(buf: &mut String, chunk: &str, cap: usize) {
    if chunk.is_empty() || cap == 0 {
        return;
    }
    if buf.ends_with('…') && buf.len() >= cap {
        return;
    }
    let room = cap.saturating_sub(buf.len());
    if chunk.len() <= room {
        buf.push_str(chunk);
        return;
    }
    let ellipsis = '…';
    let budget = cap.saturating_sub(ellipsis.len_utf8());
    if buf.len() > budget {
        while !buf.is_empty() && buf.len() > budget {
            buf.pop();
        }
        if !buf.ends_with(ellipsis) {
            buf.push(ellipsis);
        }
        return;
    }
    let take = budget.saturating_sub(buf.len());
    let mut end = take.min(chunk.len());
    while end > 0 && !chunk.is_char_boundary(end) {
        end -= 1;
    }
    buf.push_str(&chunk[..end]);
    buf.push(ellipsis);
}

#[derive(Clone)]
enum Entry {
    Agent(String),
    Thought(String),
    Tool(String),
    File(String),
    Model(String),
    Notice(String),
    Raw(String),
    Host(String),
    Status(String),
}

impl Entry {
    fn retained_bytes(&self) -> usize {
        match self {
            Entry::Agent(s)
            | Entry::Thought(s)
            | Entry::Tool(s)
            | Entry::File(s)
            | Entry::Model(s)
            | Entry::Notice(s)
            | Entry::Raw(s)
            | Entry::Host(s)
            | Entry::Status(s) => s.len(),
        }
    }
}

struct UiState {
    theme_idx: usize,
    guarded: bool,
    agent: String,
    model: Option<String>,
    cost_usd: f64,
    pr: u32,
    status: HeaderStatus,
    inbox: Vec<InboxRow>,
    log: VecDeque<Entry>,
    log_bytes: usize,
    cur: String,
    cur_thought: String,
    ctx_used: u64,
    ctx_size: u64,
    last_poll: Option<u64>,
    turn_live: bool,
    awaiting: Option<Stop>,
    quit_confirm: bool,
    working_id: Option<String>,
    stream_scroll: usize,
    stream_follow: bool,
    dirty: bool,
}

impl UiState {
    fn new(theme: ThemeArg, guarded: bool) -> Self {
        Self {
            theme_idx: theme_idx_for(theme),
            guarded,
            agent: "claude".into(),
            model: None,
            cost_usd: 0.0,
            pr: 0,
            status: HeaderStatus::Quiet { parked: 0 },
            inbox: Vec::new(),
            log: VecDeque::new(),
            log_bytes: 0,
            cur: String::new(),
            cur_thought: String::new(),
            ctx_used: 0,
            ctx_size: 0,
            last_poll: None,
            turn_live: false,
            awaiting: None,
            quit_confirm: false,
            working_id: None,
            stream_scroll: 0,
            stream_follow: true,
            dirty: true,
        }
    }

    fn theme(&self) -> Theme {
        THEMES[self.theme_idx % THEMES.len()]
    }

    fn switch_theme(&mut self) {
        self.theme_idx = (self.theme_idx + 1) % THEMES.len();
        self.dirty = true;
    }

    fn clear_stream(&mut self) {
        self.log.clear();
        self.log_bytes = 0;
        self.cur.clear();
        self.cur_thought.clear();
        self.stream_scroll = 0;
        self.stream_follow = true;
        self.dirty = true;
    }

    fn flush_cur(&mut self) {
        if !self.cur.is_empty() {
            let t = std::mem::take(&mut self.cur);
            self.push(Entry::Agent(t));
        }
    }

    fn flush_thought(&mut self) {
        if !self.cur_thought.is_empty() {
            let t = std::mem::take(&mut self.cur_thought);
            self.push(Entry::Thought(t));
        }
    }

    fn flush_both(&mut self) {
        self.flush_cur();
        self.flush_thought();
    }

    fn push(&mut self, e: Entry) {
        self.log_bytes += e.retained_bytes();
        self.log.push_back(e);
        while self.log.len() > LOG_LINE_CAP || self.log_bytes > LOG_BYTE_BUDGET {
            if let Some(old) = self.log.pop_front() {
                self.log_bytes = self.log_bytes.saturating_sub(old.retained_bytes());
            } else {
                break;
            }
        }
        self.dirty = true;
    }

    fn apply_progress(&mut self, p: ProgressEvent) {
        match p {
            ProgressEvent::Usage { used, size } => {
                self.ctx_used = used;
                self.ctx_size = size;
                self.dirty = true;
            }
            ProgressEvent::ContextWindow { size } => {
                self.ctx_size = size;
                self.dirty = true;
            }
            ProgressEvent::AgentText(t) => {
                self.flush_thought();
                self.awaiting = None;
                for (i, part) in t.split_inclusive('\n').enumerate() {
                    if i > 0 {
                        self.flush_cur();
                    }
                    let strip = part.strip_suffix('\n');
                    append_capped(&mut self.cur, strip.unwrap_or(part), CUR_BYTE_CAP);
                    if strip.is_some() {
                        self.flush_cur();
                    }
                }
                self.dirty = true;
            }
            ProgressEvent::Thought(t) => {
                self.flush_cur();
                self.awaiting = None;
                for (i, part) in t.split_inclusive('\n').enumerate() {
                    if i > 0 {
                        self.flush_thought();
                    }
                    let strip = part.strip_suffix('\n');
                    append_capped(&mut self.cur_thought, strip.unwrap_or(part), CUR_BYTE_CAP);
                    if strip.is_some() {
                        self.flush_thought();
                    }
                }
                self.dirty = true;
            }
            ProgressEvent::ToolCall { name, .. } => {
                self.flush_both();
                self.awaiting = None;
                self.push(Entry::Tool(name));
            }
            ProgressEvent::FileEdit { path } => {
                self.flush_both();
                self.awaiting = None;
                self.push(Entry::File(path));
            }
            ProgressEvent::Model(m) => {
                self.flush_both();
                self.model = Some(m.clone());
                self.push(Entry::Model(m));
            }
            ProgressEvent::Notice(n) => {
                self.flush_both();
                self.push(Entry::Notice(n));
            }
            ProgressEvent::Raw(r) => {
                self.flush_both();
                self.push(Entry::Raw(r.chars().take(200).collect()));
            }
        }
    }

    fn apply_event(&mut self, ev: SupervisorEvent) {
        match ev {
            SupervisorEvent::Header {
                agent,
                model,
                cost_usd,
                pr,
                status,
            } => {
                if matches!(status, HeaderStatus::Working)
                    && matches!(self.status, HeaderStatus::Quiet { .. })
                {
                    self.clear_stream();
                }
                if matches!(status, HeaderStatus::Quiet { .. }) {
                    self.turn_live = false;
                    self.awaiting = None;
                }
                self.agent = agent;
                self.model = model;
                self.cost_usd = cost_usd;
                self.pr = pr;
                self.status = status;
                self.dirty = true;
            }
            SupervisorEvent::Inbox(rows) => {
                if let Some(id) = rows
                    .iter()
                    .find(|r| r.state == ThreadState::Working)
                    .map(|r| r.id.clone())
                {
                    if self.working_id.as_deref() != Some(id.as_str()) {
                        self.clear_stream();
                        self.working_id = Some(id);
                    }
                }
                self.inbox = rows;
                self.dirty = true;
            }
            SupervisorEvent::Watching => {
                self.flush_both();
                self.turn_live = false;
                self.awaiting = None;
                self.push(Entry::Status("watching".into()));
            }
            SupervisorEvent::Poll { seconds } => {
                self.last_poll = Some(seconds);
                self.dirty = true;
            }
            SupervisorEvent::HostVerify => {
                self.flush_both();
                self.turn_live = false;
                self.push(Entry::Host("host  verify".into()));
            }
            SupervisorEvent::HostCheck => {
                self.flush_both();
                self.turn_live = false;
                self.push(Entry::Host("host  check".into()));
            }
            SupervisorEvent::HostPublish => {
                self.flush_both();
                self.turn_live = false;
                self.push(Entry::Host("host  publish (uncancellable)".into()));
            }
            SupervisorEvent::HostFfPush => {
                self.flush_both();
                self.turn_live = false;
                self.push(Entry::Host("host  ff-push".into()));
            }
            SupervisorEvent::HostOid { detail } => {
                self.flush_both();
                self.turn_live = false;
                self.push(Entry::Host(format!("host  oid {detail}")));
            }
            SupervisorEvent::HostReply => {
                self.flush_both();
                self.turn_live = false;
                self.push(Entry::Host("host  reply".into()));
            }
            SupervisorEvent::HostLog(line) => {
                self.flush_both();
                self.turn_live = false;
                self.push(Entry::Host(line));
            }
            SupervisorEvent::Progress(p) => self.apply_progress(p),
            SupervisorEvent::Parked { id, reason } => {
                self.flush_both();
                self.turn_live = false;
                self.awaiting = None;
                patch_inbox(
                    &mut self.inbox,
                    &id,
                    ThreadState::Parked,
                    Some(reason.clone()),
                );
                self.push(Entry::Status(format!("parked {id} — {reason}")));
            }
            SupervisorEvent::Replied { id } => {
                self.flush_both();
                self.turn_live = false;
                self.awaiting = None;
                patch_inbox(&mut self.inbox, &id, ThreadState::Replied, None);
                self.push(Entry::Status(format!("replied {id}")));
            }
            SupervisorEvent::Halted(r) => {
                self.flush_both();
                self.turn_live = false;
                self.awaiting = None;
                self.push(Entry::Status(format!("halt — {r}")));
            }
            SupervisorEvent::Awaiting(stop) => {
                self.flush_both();
                self.turn_live = false;
                self.awaiting = Some(stop);
                self.dirty = true;
            }
            SupervisorEvent::TurnLive(live) => {
                self.turn_live = live;
                if live {
                    self.awaiting = None;
                }
                self.dirty = true;
            }
        }
    }

    fn scroll_by(&mut self, delta: i32, page: u16) {
        let vis = page as usize;
        let max = self.log.len().saturating_sub(vis);
        if delta < 0 {
            self.stream_follow = false;
            self.stream_scroll = (self.stream_scroll + (-delta) as usize).min(max);
        } else {
            self.stream_scroll = self.stream_scroll.saturating_sub(delta as usize);
            if self.stream_scroll == 0 {
                self.stream_follow = true;
            }
        }
        self.dirty = true;
    }
}

enum InputOutcome {
    Quit,
    Continue,
}

fn handle_key(
    state: &mut UiState,
    code: KeyCode,
    ctrl_tx: &UnboundedSender<Control>,
    decision_tx: Option<&std::sync::mpsc::Sender<Decision>>,
) -> InputOutcome {
    if state.quit_confirm {
        match code {
            KeyCode::Char('y') | KeyCode::Char('Y') => {
                let _ = ctrl_tx.send(Control::Quit);
                return InputOutcome::Quit;
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc | KeyCode::Char('q') => {
                state.quit_confirm = false;
                state.dirty = true;
            }
            _ => {}
        }
        return InputOutcome::Continue;
    }
    match code {
        KeyCode::Char('q') | KeyCode::Esc => {
            state.quit_confirm = true;
            state.dirty = true;
        }
        KeyCode::Char('x') => {
            if state.turn_live {
                let _ = ctrl_tx.send(Control::Abort);
            }
        }
        KeyCode::Char('r') => {
            let _ = ctrl_tx.send(Control::RetryParked);
        }
        KeyCode::Char('p') => {
            let _ = ctrl_tx.send(Control::PollNow);
        }
        KeyCode::Char('t') => {
            state.switch_theme();
        }
        KeyCode::Char('y') | KeyCode::Char('Y') => {
            if state.awaiting.is_some() {
                if let Some(tx) = decision_tx {
                    let _ = tx.send(parse_line("y"));
                }
                state.awaiting = None;
                state.dirty = true;
            }
        }
        KeyCode::Char('n') | KeyCode::Char('N') => {
            if state.awaiting.is_some() {
                if let Some(tx) = decision_tx {
                    let _ = tx.send(parse_line("n"));
                }
                state.awaiting = None;
                state.dirty = true;
            }
        }
        KeyCode::Up => state.scroll_by(-1, 1),
        KeyCode::Down => state.scroll_by(1, 1),
        KeyCode::PageUp => state.scroll_by(-10, 10),
        KeyCode::PageDown => state.scroll_by(10, 10),
        _ => {}
    }
    InputOutcome::Continue
}

fn handle_input(
    state: &mut UiState,
    ctrl_tx: &UnboundedSender<Control>,
    decision_tx: Option<&std::sync::mpsc::Sender<Decision>>,
    ev: Event,
) -> InputOutcome {
    match ev {
        Event::Key(k) if k.kind == KeyEventKind::Press => {
            handle_key(state, k.code, ctrl_tx, decision_tx)
        }
        Event::Resize(_, _) => {
            state.dirty = true;
            InputOutcome::Continue
        }
        _ => InputOutcome::Continue,
    }
}

fn fg(c: Color) -> Style {
    Style::default().fg(c)
}
fn bold(c: Color) -> Style {
    Style::default().fg(c).add_modifier(Modifier::BOLD)
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8
}

fn gradient_spans(text: &str, a: (u8, u8, u8), b: (u8, u8, u8)) -> Vec<Span<'static>> {
    let count = text.chars().count();
    let last = count.saturating_sub(1).max(1) as f32;
    text.chars()
        .enumerate()
        .map(|(i, ch)| {
            let t = i as f32 / last;
            let c = Color::Rgb(
                lerp_u8(a.0, b.0, t),
                lerp_u8(a.1, b.1, t),
                lerp_u8(a.2, b.2, t),
            );
            Span::styled(
                ch.to_string(),
                Style::default().fg(c).add_modifier(Modifier::BOLD),
            )
        })
        .collect()
}

fn wordmark_spans(th: &Theme) -> Vec<Span<'static>> {
    if th.is_terminal() {
        vec![Span::styled("komori".to_string(), bold(th.working))]
    } else {
        gradient_spans("komori", th.grad_a, th.grad_b)
    }
}

fn ctx_ratio(used: u64, size: u64) -> f64 {
    if size == 0 {
        0.0
    } else {
        (used as f64 / size as f64).clamp(0.0, 1.0)
    }
}

fn ctx_color(th: &Theme, ratio: f64) -> Color {
    if th.is_terminal() {
        return if ratio < CTX_WARN {
            Color::Green
        } else if ratio < CTX_ALERT {
            Color::Yellow
        } else {
            Color::Red
        };
    }
    let lerp = |a: (u8, u8, u8), b: (u8, u8, u8), t: f64| {
        let t = t.clamp(0.0, 1.0) as f32;
        Color::Rgb(
            lerp_u8(a.0, b.0, t),
            lerp_u8(a.1, b.1, t),
            lerp_u8(a.2, b.2, t),
        )
    };
    if ratio < CTX_WARN {
        lerp(th.gauge_lo, th.gauge_mid, ratio / CTX_WARN)
    } else {
        lerp(
            th.gauge_mid,
            th.gauge_hi,
            (ratio - CTX_WARN) / (1.0 - CTX_WARN),
        )
    }
}

fn entry_line(th: &Theme, e: &Entry) -> Line<'static> {
    let rail = match e {
        Entry::Host(_) | Entry::Tool(_) => th.host,
        Entry::Thought(_) => th.think,
        Entry::File(_) => th.file,
        Entry::Status(s) if s.starts_with("halt") => th.halt,
        Entry::Status(s) if s.starts_with("parked") => th.parked,
        Entry::Status(_) => th.mute,
        _ => th.working,
    };
    let bar = |spans: Vec<Span<'static>>| {
        let mut v = vec![Span::styled("▎ ", fg(rail))];
        v.extend(spans);
        Line::from(v)
    };
    match e {
        Entry::Agent(t) => bar(vec![Span::styled(t.clone(), fg(th.agent))]),
        Entry::Thought(t) => bar(vec![
            Span::styled("✻ ", fg(th.think)),
            Span::styled(
                t.clone(),
                Style::default().fg(th.think).add_modifier(Modifier::ITALIC),
            ),
        ]),
        Entry::Tool(t) => bar(vec![
            Span::styled("⚙ ", bold(th.host)),
            Span::styled(t.clone(), fg(th.host)),
        ]),
        Entry::File(p) => bar(vec![
            Span::styled("✎ ", bold(th.file)),
            Span::styled(p.clone(), fg(th.file)),
        ]),
        Entry::Model(m) => bar(vec![
            Span::styled("⊙ ", fg(th.mute)),
            Span::styled(format!("model {m}"), fg(th.mute)),
        ]),
        Entry::Notice(n) => bar(vec![
            Span::styled("… ", fg(th.mute)),
            Span::styled(n.clone(), fg(th.mute)),
        ]),
        Entry::Raw(r) => bar(vec![Span::styled(format!("? {r}"), fg(th.mute))]),
        Entry::Host(t) => bar(vec![
            Span::styled("host  ", bold(th.host)),
            Span::styled(t.trim_start_matches("host  ").to_string(), fg(th.host)),
        ]),
        Entry::Status(t) => {
            let c = if t.starts_with("halt") {
                th.halt
            } else if t.starts_with("parked") {
                th.parked
            } else {
                th.mute
            };
            bar(vec![Span::styled(t.clone(), fg(c))])
        }
    }
}

fn patch_inbox(rows: &mut [InboxRow], id: &str, state: ThreadState, reason: Option<String>) {
    if let Some(row) = rows.iter_mut().find(|r| r.id == id) {
        row.state = state;
        row.reason = match state {
            ThreadState::Parked | ThreadState::Halted => reason,
            _ => None,
        };
    }
}

fn inbox_glyph(state: ThreadState) -> &'static str {
    match state {
        ThreadState::Unseen => "○",
        ThreadState::Working => "●",
        ThreadState::Replied => "·",
        ThreadState::Parked => "░",
        ThreadState::Halted => "×",
    }
}

fn inbox_color(th: &Theme, state: ThreadState) -> Color {
    match state {
        ThreadState::Unseen => th.mute,
        ThreadState::Working => th.working,
        ThreadState::Replied => th.mute,
        ThreadState::Parked => th.parked,
        ThreadState::Halted => th.halt,
    }
}

fn status_color(th: &Theme, status: &HeaderStatus) -> Color {
    match status {
        HeaderStatus::Working => th.working,
        HeaderStatus::Quiet { .. } => th.quiet,
    }
}

fn ui(f: &mut Frame, s: &mut UiState) {
    let th = s.theme();
    f.render_widget(Block::default().style(Style::default().bg(th.bg)), f.area());

    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(8),
            Constraint::Min(3),
            Constraint::Length(3),
        ])
        .split(f.area());
    let (header_a, ctx_a, inbox_a, stream_a, footer_a) =
        (outer[0], outer[1], outer[2], outer[3], outer[4]);

    let model = s.model.clone();
    let header_text = format_header(&s.agent, model.as_deref(), s.cost_usd, s.pr, &s.status);
    let rest = header_text
        .strip_prefix("komori")
        .unwrap_or(header_text.as_str())
        .to_string();
    let mut hspans = wordmark_spans(&th);
    hspans.push(Span::styled(rest, fg(status_color(&th, &s.status))));
    f.render_widget(
        Paragraph::new(Line::from(hspans)).block(Block::bordered().border_style(fg(th.border))),
        header_a,
    );

    let ratio = ctx_ratio(s.ctx_used, s.ctx_size);
    let ctx_block = Block::bordered()
        .title(Line::from(Span::styled(" context ", bold(th.agent))))
        .border_style(fg(th.border));
    let ctx_inner = ctx_block.inner(ctx_a).inner(Margin::new(1, 0));
    f.render_widget(ctx_block, ctx_a);
    f.render_widget(
        LineGauge::default()
            .label("")
            .ratio(ratio)
            .filled_style(fg(ctx_color(&th, ratio)).add_modifier(Modifier::BOLD))
            .unfilled_style(fg(th.rule))
            .filled_symbol("━")
            .unfilled_symbol("─"),
        ctx_inner,
    );

    let inbox_lines: Vec<Line> = s
        .inbox
        .iter()
        .map(|row| {
            let glyph = inbox_glyph(row.state);
            let path = row.path.as_deref().unwrap_or("(none)");
            let c = inbox_color(&th, row.state);
            let mut spans = vec![
                Span::styled(format!("{glyph} "), bold(c)),
                Span::styled(format!("{path} "), fg(th.agent)),
                Span::styled(row.subject.clone(), fg(th.mute)),
            ];
            if matches!(row.state, ThreadState::Parked | ThreadState::Halted) {
                if let Some(reason) = &row.reason {
                    spans.push(Span::styled(format!(" {reason}"), fg(th.mute)));
                }
            }
            Line::from(spans)
        })
        .collect();
    f.render_widget(
        Paragraph::new(inbox_lines).block(
            Block::bordered()
                .title(Line::from(Span::styled(" inbox ", bold(th.agent))))
                .border_style(fg(th.border)),
        ),
        inbox_a,
    );

    let stream_block = Block::bordered()
        .title(Line::from(Span::styled(" stream ", bold(th.agent))))
        .border_style(fg(th.border));
    let stream_inner = stream_block.inner(stream_a);
    f.render_widget(stream_block, stream_a);
    let vis = stream_inner.height as usize;
    let total = s.log.len();
    let start = if s.stream_follow {
        total.saturating_sub(vis)
    } else {
        total.saturating_sub(vis).saturating_sub(s.stream_scroll)
    };
    let lines: Vec<Line> = s
        .log
        .iter()
        .skip(start)
        .take(vis)
        .map(|e| entry_line(&th, e))
        .collect();
    f.render_widget(Paragraph::new(lines), stream_inner);

    let launch = if s.guarded { "guarded" } else { "autonomous" };
    let mut fspans = vec![
        Span::styled(format!(" {launch} "), bold(th.working)),
        Span::styled(" [q] ", fg(th.mute)),
    ];
    if s.turn_live {
        fspans.push(Span::styled("[x] ", fg(th.halt)));
    }
    fspans.extend([
        Span::styled("[r] [p] [t] ", fg(th.mute)),
        Span::styled(format!("{} ", th.name), fg(th.working)),
    ]);
    if let Some(secs) = s.last_poll {
        fspans.push(Span::styled(format!("poll {secs}s "), fg(th.mute)));
    }
    fspans.push(Span::styled(format!("${:.2} ", s.cost_usd), fg(th.quiet)));
    if s.awaiting.is_some() {
        fspans.push(Span::styled("y approve · n deny ", bold(th.parked)));
    }

    let footer_block = Block::bordered().border_style(fg(th.border));
    let inner = footer_block.inner(footer_a);
    f.render_widget(footer_block, footer_a);
    let legend_w = FOOTER_LEGEND.len() as u16;
    if inner.width > legend_w {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(0), Constraint::Length(legend_w)])
            .split(inner);
        f.render_widget(Paragraph::new(Line::from(fspans)), cols[0]);
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(FOOTER_LEGEND, fg(th.mute))))
                .alignment(Alignment::Right),
            cols[1],
        );
    } else {
        f.render_widget(Paragraph::new(Line::from(fspans)), inner);
    }

    if s.quit_confirm {
        let area = centered(f.area(), 40, 5);
        f.render_widget(Clear, area);
        f.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(" leave the watch? ", bold(th.working))),
                Line::from(Span::styled(" y leave   n stay ", fg(th.mute))),
            ])
            .block(Block::bordered().border_style(fg(th.working))),
            area,
        );
    }
}

fn centered(area: Rect, w: u16, h: u16) -> Rect {
    Rect {
        x: area.x + area.width.saturating_sub(w) / 2,
        y: area.y + area.height.saturating_sub(h) / 2,
        width: w.min(area.width),
        height: h.min(area.height),
    }
}

fn spawn_input(tx: UnboundedSender<Event>, quit: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        while !quit.load(Ordering::Relaxed) {
            match event::poll(Duration::from_millis(100)) {
                Ok(true) => {
                    if let Ok(ev) = event::read() {
                        if tx.send(ev).is_err() {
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

fn drain_supervisor(
    state: &mut UiState,
    ev_rx: &mut Receiver<SupervisorEvent>,
    first: SupervisorEvent,
) {
    state.apply_event(first);
    while let Ok(ev) = ev_rx.try_recv() {
        state.apply_event(ev);
    }
}

/// Live cockpit. Same Watch as `--headless`; this task consumes the event channel.
pub async fn run(
    overlay: Overlay,
    inherit: Inherit,
    invoking: PathBuf,
    gh: Gh,
    worktrees_root: PathBuf,
) -> Result<()> {
    let guarded = overlay.guarded;
    let theme = overlay.theme;
    let (ev_tx, mut ev_rx) = tokio::sync::mpsc::channel(PROGRESS_CHANNEL_CAP);
    let (ctrl_tx, ctrl_rx) = unbounded_channel::<Control>();
    let (approver, decision_tx) = ChannelApprover::pair();
    let mut watch = tokio::spawn(async move {
        let extra: Option<Box<dyn crate::approval::Approver>> = if guarded {
            Some(Box::new(approver))
        } else {
            drop(approver);
            None
        };
        run_watch(
            overlay,
            inherit,
            &invoking,
            gh,
            Box::new(NativeAcpConnector),
            &worktrees_root,
            crate::watch::WatchIo {
                events: ev_tx,
                control: Some(ctrl_rx),
                extra_approver: extra,
            },
        )
        .await
    });

    let (input_tx, mut input_rx) = unbounded_channel::<Event>();
    let quit = Arc::new(AtomicBool::new(false));
    spawn_input(input_tx, quit.clone());

    let mut terminal = ratatui::init();
    let mut state = UiState::new(theme, guarded);
    let mut user_quit = false;
    let res: Result<()> = loop {
        if state.dirty {
            if let Err(e) = terminal.draw(|f| ui(f, &mut state)) {
                break Err(e.into());
            }
            state.dirty = false;
        }
        tokio::select! {
            Some(ev) = ev_rx.recv() => {
                drain_supervisor(&mut state, &mut ev_rx, ev);
            }
            Some(ev) = input_rx.recv() => {
                if matches!(
                    handle_input(&mut state, &ctrl_tx, Some(&decision_tx), ev),
                    InputOutcome::Quit
                ) {
                    user_quit = true;
                    break Ok(());
                }
            }
            watch_res = &mut watch => {
                break match watch_res {
                    Ok(Ok(())) => Ok(()),
                    Ok(Err(e)) => Err(e),
                    Err(e) if e.is_cancelled() => Ok(()),
                    Err(e) => Err(e.into()),
                };
            }
        }
    };

    quit.store(true, Ordering::Relaxed);
    ratatui::restore();
    if user_quit {
        let _ = ctrl_tx.send(Control::Quit);
        watch.abort();
        Ok(())
    } else {
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::watch::InboxRow;
    use ratatui::{backend::TestBackend, layout::Position, Terminal};
    use tokio::sync::mpsc::unbounded_channel;

    fn buf_text(term: &Terminal<TestBackend>) -> String {
        let buf = term.backend().buffer();
        let mut out = String::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                if let Some(c) = buf.cell(Position::new(x, y)) {
                    out.push_str(c.symbol());
                }
            }
            out.push('\n');
        }
        out
    }

    fn draw(state: &mut UiState, w: u16, h: u16) -> String {
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| ui(f, state)).unwrap();
        buf_text(&term)
    }

    fn row(id: &str, path: &str, state: ThreadState, subject: &str) -> InboxRow {
        InboxRow {
            id: id.into(),
            path: Some(path.into()),
            state,
            subject: subject.into(),
            reason: None,
        }
    }

    #[test]
    fn default_header_is_komori_quiet_not_yoru_or_victory() {
        let mut s = UiState::new(ThemeArg::Terminal, false);
        s.apply_event(SupervisorEvent::Header {
            agent: "claude".into(),
            model: Some("opus".into()),
            cost_usd: 0.5,
            pr: 142,
            status: HeaderStatus::Quiet { parked: 3 },
        });
        assert_eq!(s.theme().name, "terminal");
        let text = draw(&mut s, 100, 24);
        assert!(text.contains("komori"), "{text}");
        assert!(text.contains("QUIET"), "{text}");
        assert!(
            text.contains("3 parked") || text.contains("3 parked"),
            "{text}"
        );
        assert!(!text.contains("done"), "{text}");
        assert!(!text.contains("complete"), "{text}");
        assert!(!text.contains("merge-ready"), "{text}");
        assert!(!text.contains("yoru"), "{text}");
        assert!(text.contains("autonomous"), "{text}");
    }

    #[test]
    fn working_header_and_quiet_zero_parked() {
        let mut s = UiState::new(ThemeArg::Terminal, false);
        s.apply_event(SupervisorEvent::Header {
            agent: "claude".into(),
            model: None,
            cost_usd: 0.0,
            pr: 1,
            status: HeaderStatus::Working,
        });
        let text = draw(&mut s, 100, 24);
        assert!(text.contains("WORKING"), "{text}");
        assert!(!text.contains("done"), "{text}");
        s.apply_event(SupervisorEvent::Header {
            agent: "claude".into(),
            model: None,
            cost_usd: 0.0,
            pr: 1,
            status: HeaderStatus::Quiet { parked: 0 },
        });
        let text = draw(&mut s, 100, 24);
        assert!(text.contains("QUIET"), "{text}");
        assert!(!text.contains("parked"), "{text}");
    }

    #[test]
    fn inbox_glyphs_path_and_subject() {
        let mut s = UiState::new(ThemeArg::Terminal, false);
        s.apply_event(SupervisorEvent::Inbox(vec![
            row("PRRT_a", "src/a.rs", ThreadState::Unseen, "please look"),
            row("PRRT_b", "src/b.rs", ThreadState::Working, "in flight"),
            row("PRRT_c", "src/c.rs", ThreadState::Replied, "posted"),
            row("PRRT_d", "src/d.rs", ThreadState::Parked, "gave up"),
            row("PRRT_e", "src/e.rs", ThreadState::Halted, "auth"),
        ]));
        let text = draw(&mut s, 100, 24);
        assert!(text.contains("○"), "{text}");
        assert!(text.contains("●"), "{text}");
        assert!(
            text.contains("· src/c.rs"),
            "replied glyph must be on the inbox row, not only header dots: {text}"
        );
        assert!(text.contains("░"), "{text}");
        assert!(text.contains("×"), "{text}");
        assert!(text.contains("src/a.rs"), "{text}");
        assert!(text.contains("please look"), "{text}");
        assert!(text.contains("src/b.rs"), "{text}");
    }

    #[test]
    fn parked_inbox_row_shows_reason_after_subject() {
        let mut s = UiState::new(ThemeArg::Terminal, false);
        s.apply_event(SupervisorEvent::Inbox(vec![InboxRow {
            id: "PRRT_a".into(),
            path: Some("src/a.rs".into()),
            state: ThreadState::Parked,
            subject: "please look".into(),
            reason: Some("no commit".into()),
        }]));
        let text = draw(&mut s, 100, 24);
        assert!(text.contains("please look"), "{text}");
        assert!(text.contains("no commit"), "{text}");
    }

    #[test]
    fn host_lines_and_usage_is_side_band() {
        let mut s = UiState::new(ThemeArg::Terminal, false);
        s.apply_event(SupervisorEvent::HostFfPush);
        s.apply_event(SupervisorEvent::HostReply);
        s.apply_event(SupervisorEvent::Progress(ProgressEvent::Usage {
            used: 70_000,
            size: 100_000,
        }));
        assert_eq!(s.ctx_used, 70_000);
        assert_eq!(s.ctx_size, 100_000);
        let stream: String = s
            .log
            .iter()
            .map(|e| match e {
                Entry::Host(t)
                | Entry::Agent(t)
                | Entry::Thought(t)
                | Entry::Tool(t)
                | Entry::File(t)
                | Entry::Model(t)
                | Entry::Notice(t)
                | Entry::Raw(t)
                | Entry::Status(t) => t.clone(),
            })
            .collect();
        assert!(stream.contains("host  ff-push"), "{stream}");
        assert!(stream.contains("host  reply"), "{stream}");
        assert!(!stream.contains("70000"), "{stream}");
        assert!(!stream.contains("context"), "{stream}");
        let text = draw(&mut s, 100, 24);
        assert!(text.contains("host  ff-push"), "{text}");
        assert!(text.contains("host  reply"), "{text}");
    }

    #[test]
    fn t_cycles_theme_yoru_only_after_press() {
        let mut s = UiState::new(ThemeArg::Terminal, false);
        let (ctrl_tx, _rx) = unbounded_channel();
        assert_eq!(s.theme().name, "terminal");
        let text = draw(&mut s, 100, 24);
        assert!(!text.contains("yoru"), "{text}");
        handle_key(&mut s, KeyCode::Char('t'), &ctrl_tx, None);
        assert_eq!(s.theme().name, "yoru");
        let text = draw(&mut s, 100, 24);
        assert!(text.contains("yoru"), "{text}");
    }

    #[test]
    fn footer_lists_keys_and_quiet_omits_x() {
        let mut s = UiState::new(ThemeArg::Terminal, false);
        s.apply_event(SupervisorEvent::Header {
            agent: "claude".into(),
            model: None,
            cost_usd: 0.0,
            pr: 1,
            status: HeaderStatus::Working,
        });
        s.apply_event(SupervisorEvent::TurnLive(true));
        let text = draw(&mut s, 100, 24);
        assert!(text.contains("[q]"), "{text}");
        assert!(text.contains("[x]"), "{text}");
        assert!(text.contains("[r]"), "{text}");
        assert!(text.contains("[p]"), "{text}");
        assert!(text.contains("[t]"), "{text}");
        assert!(text.contains("q quit"), "{text}");
        assert!(text.contains("x abort"), "{text}");
        assert!(text.contains("r retry"), "{text}");
        assert!(text.contains("p poll"), "{text}");
        assert!(text.contains("t theme"), "{text}");

        s.apply_event(SupervisorEvent::Header {
            agent: "claude".into(),
            model: None,
            cost_usd: 0.0,
            pr: 1,
            status: HeaderStatus::Quiet { parked: 0 },
        });
        let (ctrl_tx, mut rx) = unbounded_channel();
        let text = draw(&mut s, 100, 24);
        assert!(text.contains("[q]"), "{text}");
        assert!(!text.contains("[x]"), "{text}");
        assert!(text.contains("[r]"), "{text}");
        assert!(text.contains("x abort"), "{text}");
        handle_key(&mut s, KeyCode::Char('x'), &ctrl_tx, None);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn abort_only_while_run_turn_live() {
        let mut s = UiState::new(ThemeArg::Terminal, false);
        s.apply_event(SupervisorEvent::Header {
            agent: "claude".into(),
            model: None,
            cost_usd: 0.0,
            pr: 1,
            status: HeaderStatus::Working,
        });
        s.apply_event(SupervisorEvent::Progress(ProgressEvent::AgentText(
            "hello\n".into(),
        )));
        let (ctrl_tx, mut rx) = unbounded_channel();
        let text = draw(&mut s, 100, 24);
        assert!(!text.contains("[x]"), "{text}");
        handle_key(&mut s, KeyCode::Char('x'), &ctrl_tx, None);
        assert!(rx.try_recv().is_err());

        s.apply_event(SupervisorEvent::TurnLive(true));
        let text = draw(&mut s, 100, 24);
        assert!(text.contains("[x]"), "{text}");
        handle_key(&mut s, KeyCode::Char('x'), &ctrl_tx, None);
        assert_eq!(rx.try_recv().unwrap(), Control::Abort);

        s.apply_event(SupervisorEvent::TurnLive(false));
        s.apply_event(SupervisorEvent::Progress(ProgressEvent::AgentText(
            "after turn\n".into(),
        )));
        s.apply_event(SupervisorEvent::HostFfPush);
        let text = draw(&mut s, 100, 24);
        assert!(!text.contains("[x]"), "{text}");
        handle_key(&mut s, KeyCode::Char('x'), &ctrl_tx, None);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn stray_y_does_not_approve_when_not_awaiting() {
        let mut s = UiState::new(ThemeArg::Terminal, true);
        let (ctrl_tx, _crx) = unbounded_channel();
        let (dtx, drx) = std::sync::mpsc::channel();
        handle_key(&mut s, KeyCode::Char('y'), &ctrl_tx, Some(&dtx));
        assert!(drx.try_recv().is_err());
        s.apply_event(SupervisorEvent::Awaiting(Stop::Dispatch {
            id: "PRRT_1".into(),
            path: None,
        }));
        handle_key(&mut s, KeyCode::Char('n'), &ctrl_tx, Some(&dtx));
        assert_eq!(drx.try_recv().unwrap(), parse_line("n"));
        assert_eq!(parse_line("n"), Decision::Deny);
    }

    #[test]
    fn tui_source_avoids_yokai_chrome_words() {
        let src = include_str!("tui.rs");
        let code = src.split("#[cfg(test)]").next().unwrap();
        assert!(!code.contains("kitsune"));
        assert!(!code.contains("phase rail"));
        assert!(!code.contains("backlog"));
        assert!(!code.contains("Build"));
        assert!(!code.contains("tachyonfx"));
        assert!(!code.contains("yokai::"));
        assert!(!code.contains("merge-ready"));
    }
}
