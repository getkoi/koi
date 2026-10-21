//! ratatui terminal UI — a live cockpit over the supervisor.
//!
//! On startup **The Kitsune** — yokai's mark ([`crate::kitsune`]) — coalesces out of
//! the void as a title card, holds for a beat, then dissolves into the cockpit as
//! it materializes in (any key or click skips it). `YOKAI_REDUCED_MOTION=1` (also
//! `true` or `yes`) skips that splash and both coalesces so the cockpit is immediate.
//! That splash is the **only** tachyonfx motion; the cockpit itself stays a calm,
//! snappy, read-only instrument.
//! A compact Kitsune glyph stays in the header beside the wordmark for the rest of
//! the run.
//!
//! Layout scales with the terminal. Short screens keep one line each for the header
//! (kitsune · yokai driver · junji method · status), the context gauge, the phase rail,
//! and the footer, so the agent stream gets the rest. Taller screens add borders.
//! The agent pane
//! is **attributed** (ADR-0008): every line is tied to its
//! phase → act → iteration context by a colour-keyed left rail, act/phase banners
//! mark transitions, and per-source glyphs separate the agent's own prose from
//! Build instrumentation (sensors, the judge) and tool/file/driver lines. The live
//! context shows in the pane's border title (`agent · P3 · BUILD · iter 2/3`).
//!
//! Post-splash UI snaps: no dissolves, pulse, or header flashes; `[t]` and the
//! context gauge jump immediately. Steady-state parks with no tick when nothing is
//! dirty, so an idle cockpit draws near-zero CPU (ADR-0008 / ADR-0034). The whole
//! palette is a swappable [`Theme`] (terminal default, then yoru · hiru). Hours
//! carry their own background; `terminal` inherits the emulator (ADR-0042). Keys (and matching)
//! mouse reframes): [w] switch the body view (cockpit → sessions → deliverable) ·
//! [t] cycle the theme · ↑/↓ (j/k) or a click focus a phase, whose plan and outcome
//! replace the live body unless it is the streamed phase · Esc/End back to the live
//! phase · PgUp/PgDn/Ctrl-u/Ctrl-d / wheel scroll the stream or detail pane
//! (or the deliverable tree/patch) · ←/→ pan the stream · [x] abort the in-flight
//! phase · [r] resume after abort or disconnect · [q] ask to quit (confirm in a popup) — escape
//! hatches and reframes only (ADR-0004 / ADR-0041); the run is autonomous, with no
//! pacing. The UI is just another `SupervisorEvent` consumer; the supervisor runs
//! in a `drive` task.

use crate::build::{SwarmKind, WorkItem};
use crate::config::{RoleKind, RunConfig, SandboxBackend, ThemeHour};
use crate::deliverable::{
    short_sha, DeliverableFocus, DeliverableMsg, DeliverableState, LoadState, TreeRow,
};
use crate::domain::{
    Act, BuildStrategy, Phase, PhaseStatus, RecoveryMode, RunRecord, SessionRecord,
};
use crate::highlight::HighlightPalette;
use crate::kitsune::{KitsuneMark, KitsuneMascot};
use crate::mascot;
use crate::supervisor::{Control, Supervisor, SupervisorEvent};
use crate::{backlog, ledger, sessions};
use anyhow::Result;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tori::{AgentConnector, ProgressEvent, PROGRESS_CHANNEL_CAP};

use ratatui::{
    crossterm::{
        event::{
            self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind,
            KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
        },
        execute,
    },
    layout::{Alignment, Constraint, Direction, Layout, Margin, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{
        Block, Clear, LineGauge, List, ListItem, Paragraph, Scrollbar, ScrollbarOrientation,
        ScrollbarState, Wrap,
    },
    Frame,
};
use tachyonfx::{fx, Duration as FxDuration, Effect, Interpolation};
mod phase_detail;
mod process;
use tokio::sync::mpsc::{unbounded_channel, Receiver, UnboundedSender};
use tokio::time::MissedTickBehavior;

/// Soft ceiling on agent-stream entries within the current phase (ADR-0025).
const LOG_LINE_CAP: usize = 300;
/// Hard budget on retained agent-stream text bytes within the current phase (ADR-0025).
const LOG_BYTE_BUDGET: usize = 256 * 1024;
/// Cap on in-flight `cur` / `cur_thought` before a newline flushes them (ADR-0025).
const CUR_BYTE_CAP: usize = 64 * 1024;
/// In-memory sessions ring — disk keeps the full append-only log (ADR-0025).
const SESSION_CAP: usize = 80;

/// How long The Kitsune title card holds before dissolving into the cockpit.
/// Long enough to register the guardian, short enough not to tax a tool run often.
const SPLASH_MS: u64 = 720;

/// `YOKAI_REDUCED_MOTION=1`, `true`, or `yes` skips the Kitsune splash and both coalesces.
fn reduced_motion_setting(value: Option<&str>) -> bool {
    matches!(value, Some("1" | "true" | "yes"))
}

fn reduced_motion_enabled() -> bool {
    reduced_motion_setting(std::env::var("YOKAI_REDUCED_MOTION").ok().as_deref())
}

fn intro_coalesce(reduced_motion: bool) -> Vec<Anim> {
    if reduced_motion {
        Vec::new()
    } else {
        vec![Anim {
            target: FxTarget::Full,
            fx: fx::coalesce((400, Interpolation::QuadOut)),
        }]
    }
}

/// Append `chunk` into `buf`, hard-capping at `cap` bytes with a trailing `…`
/// so a newline-free dump cannot bypass the stream ring (ADR-0025).
fn append_capped(buf: &mut String, chunk: &str, cap: usize) {
    if chunk.is_empty() || cap == 0 {
        return;
    }
    // Already truncated to the cap — ignore further chunks until a flush.
    if buf.ends_with('…') && buf.len() >= cap {
        return;
    }
    let room = cap.saturating_sub(buf.len());
    if chunk.len() <= room {
        buf.push_str(chunk);
        return;
    }
    // Leave room for the ellipsis marker when we must truncate.
    let ellipsis = '…';
    let ellipsis_len = ellipsis.len_utf8();
    let budget = cap.saturating_sub(ellipsis_len);
    if buf.len() > budget {
        // Truncate existing buffer to make room for …
        while !buf.is_empty() && buf.len() > budget {
            buf.pop();
        }
        // Ensure we land on a char boundary (pop already does).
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

/// Animation / coalesce frame budget while the agent stream is active (~15 FPS).
/// Draws are skipped when settled and idle; when animating or streaming, redraws
/// are capped to this period (ADR-0008 / ADR-0034).
const FRAME_MS: u64 = 66;
/// Quieter cockpit while waiting on a silent agent turn or sensors (~5 FPS).
const FRAME_MS_QUIET: u64 = 200;
/// After this much silence, drop to the quiet frame budget and show wait status.
const QUIET_AFTER: Duration = Duration::from_secs(1);

// ── Theming ──────────────────────────────────────────────────────────────────
// Every colour the cockpit draws lives in a `Theme`. The two visual axes the UI
// encodes are: acts colour the left rail (the "where in the phase" axis); source
// glyphs colour the line (the "what kind of line" axis) — together they answer
// "which act?" and "agent or judge?" at a glance. Hours also carry their own
// `bg`, so those cockpits look identical on any terminal. The `terminal` theme
// is the exception: `Color::Reset` + named ANSI so the emulator owns the ground
// (ADR-0042). The Kitsune drawing keeps its RGB tokens either way.
//
// To add a theme: define another `const … : Theme` below and append it to
// `THEMES`. `[t]` cycles the registry and snaps the palette immediately.

/// A complete cockpit palette. `Copy` so the active theme is cheap to read.
#[derive(Clone, Copy)]
pub struct Theme {
    /// Shown in the Theme chip so the active hour is named.
    pub name: &'static str,
    /// The whole-frame background — painted once so the theme is self-contained.
    pub bg: Color,
    // ── acts (the left-rail axis) ──
    pub plan: Color,  // Plan act
    pub build: Color, // Build act
    pub seal: Color,  // Seal act
    pub turn: Color,  // no act (driver) + accent (wordmark, keys)
    // ── source kinds (the line axis) ──
    pub agent: Color, // the agent's own prose (primary text)
    pub tool: Color,  // tool calls
    pub file: Color,  // file edits
    pub judge: Color, // judge instrumentation
    pub think: Color, // the agent's reasoning (thoughts)
    // ── status ──
    pub pass: Color, // a sensor/gate green
    pub fail: Color, // a sensor/gate red / halt
    pub run: Color,  // the running phase row (static highlight)
    pub done: Color, // a verified phase / completion
    pub halt: Color, // a halt
    // ── chrome ──
    pub driver: Color, // driver log lines / least-important text
    pub mute: Color,   // notices / model / secondary text
    pub rule: Color,   // banner rules, dim fills, the unfilled gauge track
    pub border: Color, // panel borders
    /// Full-row selection wash (accent-tinted charcoal).
    pub select: Color,
    // ── the context gauge degrade (green → amber → red as it fills) ──
    pub gauge_lo: (u8, u8, u8),
    pub gauge_mid: (u8, u8, u8),
    pub gauge_hi: (u8, u8, u8),
    // ── the wordmark gradient endpoints ──
    pub grad_a: (u8, u8, u8),
    pub grad_b: (u8, u8, u8),
}

/// yoru (夜) — deep night. Iron-cool void, sakura accent.
const YORU: Theme = Theme {
    name: "yoru",
    bg: Color::Rgb(19, 26, 42),
    plan: Color::Rgb(140, 186, 247),  // iron-cool blue
    build: Color::Rgb(246, 210, 151), // amber
    seal: Color::Rgb(149, 216, 152),  // jade
    turn: Color::Rgb(210, 170, 247),  // sakura accent
    agent: Color::Rgb(213, 202, 241), // remixed bone
    tool: Color::Rgb(126, 212, 222),  // sky
    file: Color::Rgb(137, 206, 187),  // teal
    judge: Color::Rgb(170, 186, 248), // cool lavender
    think: Color::Rgb(95, 102, 119),
    pass: Color::Rgb(149, 216, 152),
    fail: Color::Rgb(237, 87, 101),
    run: Color::Rgb(246, 210, 151),
    done: Color::Rgb(149, 216, 152),
    halt: Color::Rgb(237, 87, 101),
    driver: Color::Rgb(95, 102, 119),
    mute: Color::Rgb(174, 165, 196),
    rule: Color::Rgb(70, 77, 94),
    border: Color::Rgb(70, 77, 94),
    select: Color::Rgb(59, 43, 70),
    gauge_lo: (149, 216, 152),
    gauge_mid: (246, 210, 151),
    gauge_hi: (237, 87, 101),
    grad_a: (210, 170, 247),
    grad_b: (248, 188, 227),
};

/// hiru (昼) — day. Cool iron stone; AA-first accents.
const HIRU: Theme = Theme {
    name: "hiru",
    bg: Color::Rgb(229, 237, 255),
    plan: Color::Rgb(60, 90, 161),
    build: Color::Rgb(133, 101, 43),
    seal: Color::Rgb(33, 101, 45),
    turn: Color::Rgb(103, 67, 125),
    agent: Color::Rgb(58, 60, 76),
    tool: Color::Rgb(2, 113, 122),
    file: Color::Rgb(37, 107, 91),
    judge: Color::Rgb(92, 100, 156),
    think: Color::Rgb(146, 152, 166),
    pass: Color::Rgb(33, 101, 45),
    fail: Color::Rgb(173, 16, 52),
    run: Color::Rgb(133, 101, 43),
    done: Color::Rgb(33, 101, 45),
    halt: Color::Rgb(173, 16, 52),
    driver: Color::Rgb(146, 152, 166),
    mute: Color::Rgb(85, 87, 104),
    rule: Color::Rgb(180, 186, 202),
    border: Color::Rgb(180, 186, 202),
    select: Color::Rgb(236, 223, 243),
    gauge_lo: (33, 101, 45),
    gauge_mid: (133, 101, 43),
    gauge_hi: (173, 16, 52),
    grad_a: (103, 67, 125),
    grad_b: (141, 94, 143),
};

/// Follow the emulator: default fg/bg plus the 16 ANSI slots (ADR-0042).
/// RGB fields are unused; helpers branch on [`Theme::is_terminal`].
const TERMINAL: Theme = Theme {
    name: "terminal",
    bg: Color::Reset,
    plan: Color::LightBlue,
    build: Color::Yellow,
    seal: Color::LightGreen,
    turn: Color::Magenta,
    agent: Color::Reset,
    tool: Color::Cyan,
    file: Color::LightCyan,
    judge: Color::LightBlue,
    think: Color::DarkGray,
    pass: Color::Green,
    fail: Color::Red,
    run: Color::Yellow,
    done: Color::Green,
    halt: Color::Red,
    driver: Color::DarkGray,
    mute: Color::DarkGray,
    rule: Color::DarkGray,
    border: Color::DarkGray,
    select: Color::Reset,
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

/// The theme registry `[t]` cycles. Append to add a theme; index 0 is the default.
const THEMES: &[Theme] = &[TERMINAL, YORU, HIRU];

/// Shared palette for preparation and cockpit surfaces.
pub fn preparation_theme(hour: ThemeHour) -> Theme {
    THEMES[theme_idx_for(hour)]
}

fn theme_idx_for(hour: ThemeHour) -> usize {
    match hour {
        ThemeHour::Terminal => 0,
        ThemeHour::Yoru => 1,
        ThemeHour::Hiru => 2,
    }
}

fn hour_for_idx(idx: usize) -> ThemeHour {
    match idx % THEMES.len() {
        1 => ThemeHour::Yoru,
        2 => ThemeHour::Hiru,
        _ => ThemeHour::Terminal,
    }
}

/// Resolve the initial cockpit theme: `--theme` / `YOKAI_THEME`, else **terminal**.
pub fn resolve_theme_hour(override_hour: Option<ThemeHour>) -> ThemeHour {
    override_hour.unwrap_or(ThemeHour::Terminal)
}

/// A legible ink (near-black or near-white) for text set *on* a coloured pill —
/// chosen by the pill colour's relative luminance, so an act banner stays readable
/// whatever the theme paints the pill (amber wants dark ink; blue/teal want light).
fn readable_ink(c: Color) -> Color {
    match c {
        Color::Rgb(r, g, b) => {
            let lum = 0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b);
            if lum > 128.0 {
                Color::Rgb(17, 18, 28)
            } else {
                Color::Rgb(247, 248, 250)
            }
        }
        Color::Yellow
        | Color::LightYellow
        | Color::White
        | Color::Gray
        | Color::LightGreen
        | Color::LightCyan
        | Color::LightMagenta
        | Color::LightRed
        | Color::LightBlue => Color::Black,
        _ => Color::White,
    }
}

/// Linear blend of two bytes.
fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8
}

/// Which layout rect a splash effect plays over — resolved fresh each frame.
#[derive(Clone, Copy)]
enum FxTarget {
    /// Full-frame coalesce for the Kitsune intro / cockpit handoff only.
    Full,
}

/// A transient (one-shot) splash effect plus the pane it animates.
struct Anim {
    target: FxTarget,
    fx: Effect,
}

/// One attributed entry in the agent stream. Banners (`Phase`/`Act`/`Iter`) render
/// as full-width rules and reset the rail context; the rest render as a rail +
/// glyph + text, the glyph and colour keyed to the source.
#[derive(Clone)]
enum Entry {
    Phase {
        id: String,
        title: String,
    },
    Act(Act),
    Iter {
        n: u32,
        max: Option<u32>,
    },
    Agent(String),
    Thought(String),
    Tool(String),
    File(String),
    Model(String),
    Notice(String),
    Raw(String),
    Driver(String),
    Sensor {
        name: String,
        passed: bool,
    },
    Judge {
        blocking: usize,
        nits: usize,
    },
    Verified {
        id: String,
        gate: bool,
        advanced: bool,
        commit: bool,
    },
    Halt(String),
    System(String),
}

impl Entry {
    /// Bytes counted toward [`LOG_BYTE_BUDGET`] — string payloads only.
    fn retained_bytes(&self) -> usize {
        match self {
            Entry::Phase { id, title } => id.len() + title.len(),
            Entry::Act(_) => 0,
            Entry::Iter { .. } => 0,
            Entry::Agent(s)
            | Entry::Thought(s)
            | Entry::Tool(s)
            | Entry::File(s)
            | Entry::Model(s)
            | Entry::Notice(s)
            | Entry::Raw(s)
            | Entry::Driver(s)
            | Entry::Halt(s)
            | Entry::System(s) => s.len(),
            Entry::Sensor { name, .. } => name.len(),
            Entry::Judge { .. } => 0,
            Entry::Verified { id, .. } => id.len(),
        }
    }

    fn is_budget_notice(&self) -> bool {
        matches!(self, Entry::Driver(m) if m.contains("memory budget"))
    }
}

/// One ring-buffer line. `worker` tags fan-out output so the focused stream can
/// filter (ADR-0046).
struct LogItem {
    worker: Option<String>,
    entry: Entry,
}

impl LogItem {
    fn retained_bytes(&self) -> usize {
        self.entry.retained_bytes()
    }

    fn is_budget_notice(&self) -> bool {
        self.entry.is_budget_notice()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RosterStatus {
    Running,
    Done,
    Fail,
    Aborted,
}

struct RosterRow {
    id: String,
    title: String,
    status: RosterStatus,
    last_line: String,
    last_emit: Instant,
    cur: String,
    cur_thought: String,
    ctx_used: u64,
    ctx_size: u64,
    ctx_declared: u64,
    ctx_seen: bool,
    ctx_shown: f64,
    ctx_model: Option<String>,
}

struct SwarmRoster {
    kind: SwarmKind,
    rows: Vec<RosterRow>,
    /// Work-item id whose stream is showing. Sticky until a roster click (ADR-0046).
    focused: String,
    scroll_y: u16,
    scroll_x: u16,
    viewport_h: u16,
    viewport_w: u16,
    content_w: u16,
}

/// Which body the cockpit is showing. `[w]` cycles through them (window switch); the
/// shared header (with the live gauge) and footer stay put across views.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum View {
    /// The default: phases + recent runs | the attributed agent stream.
    Cockpit,
    /// Every session (ledger rows + the live one): what it ran, when, and a
    /// context-fill bar — the per-session view of the window the header gauges live.
    Sessions,
    /// Proving commits for a phase run — manifest + syntax-highlighted patch (ADR-0019).
    Deliverable,
}

impl View {
    /// The next view in the cycle — `[w]` walks this round-robin.
    fn next(self) -> Self {
        match self {
            View::Cockpit => View::Sessions,
            View::Sessions => View::Deliverable,
            View::Deliverable => View::Cockpit,
        }
    }
}

/// Last-frame hit regions for mouse reframes and escape-hatch chips (ADR-0041).
#[derive(Clone, Copy, Default)]
struct HitAreas {
    header: Rect,
    /// Footer zone covering the `[w]` hint.
    footer_w: Rect,
    /// Footer zone covering the `[t]` hint.
    footer_t: Rect,
    /// Stop or resume chip, when shown.
    footer_action: Option<Rect>,
    footer_prepare: Rect,
    footer_quit: Rect,
    stream: Option<Rect>,
    /// Deliverable left tree (inner content) — click selects a row (ADR-0019).
    deliverable_tree: Option<Rect>,
    /// Scroll offset applied when the tree was last painted (for click → row).
    deliverable_tree_scroll: u16,
    /// How many selectable tree rows were painted (excludes status footers).
    deliverable_tree_rows: u16,
    /// Deliverable right patch pane (inner) — wheel scrolls the patch.
    deliverable_patch: Option<Rect>,
    quit: Option<Rect>,
    /// Swarm roster pane (full bordered area) — click focuses a row (ADR-0046).
    swarm_roster: Option<Rect>,
    /// Vertical scroll applied when the roster was last painted (for click → row).
    swarm_roster_scroll: u16,
    /// Cockpit phase list (inner rows) — click focuses a phase.
    phases: Option<Rect>,
    /// First phase row painted when the list was last drawn (for click → row).
    phases_offset: usize,
    /// Cockpit detail pane for a focused phase — wheel scrolls it.
    detail: Option<Rect>,
}

struct UiState {
    cfg: RunConfig,
    /// Which body the cockpit shows; cycled by `[w]`.
    view: View,
    // ── theming ──
    /// Index into `THEMES` of the active theme; `[t]` advances it (snaps).
    theme_idx: usize,
    phases: Vec<Phase>,
    ledger: Vec<RunRecord>,
    /// Every recorded session (turn) — seeded from `sessions.jsonl`, appended live on
    /// `SessionRecorded`. The sessions view groups these under their phase (ADR-0009).
    sessions: Vec<SessionRecord>,
    sessions_scroll: u16,
    sessions_selected: Option<usize>,
    sessions_last_max: Option<u16>,
    session_contexts: std::collections::HashMap<(String, String), (Option<u64>, Option<u64>)>,
    /// None is the sequential turn; Some is a swarm work-item ID.
    live_sessions: std::collections::HashMap<Option<String>, (String, String)>,
    log: VecDeque<LogItem>,
    /// Sum of [`Entry::retained_bytes`] in `log` — kept in sync by [`Self::push`] /
    /// [`Self::clear_agent_stream`] for O(1) byte-budget eviction (ADR-0025).
    log_bytes: usize,
    /// Once per phase: we already told the watcher that older stream lines were dropped.
    stream_budget_notified: bool,
    status: String,
    running: Option<String>,
    /// The model the running (or last) phase reported; shown in the header.
    model: Option<String>,
    /// The agent for the live turn (ADR-0038); falls back to run default in the header.
    active_agent: Option<String>,
    total_cost: f64,
    total_tokens: u64,
    // ── live context-window gauge (per running model) ──
    /// Tokens currently in the running model's context window (last `usage_update`).
    ctx_used: u64,
    /// The running model's context window size, in tokens (0 until the first update).
    ctx_size: u64,
    /// The running model's *declared* window — from `ProgressEvent::ContextWindow`
    /// (parsed model metadata, e.g. cursor) or carried forward from a prior turn's
    /// `usage_update.size` (e.g. OpenCode, which only reports usage at end-of-turn).
    /// `ctx_declared > 0 && !ctx_seen` drives the honest "no live usage" message.
    ctx_declared: u64,
    /// Whether any usage update has arrived for the *current* phase/window — else
    /// the bar shows declared-window / turn-end copy rather than a misleading 0%.
    ctx_seen: bool,
    /// Displayed fill ratio — snapped to the live target (no ease).
    ctx_shown: f64,
    /// The model the gauge is tracking; a switch resets the bar.
    ctx_model: Option<String>,
    done: bool,
    /// Drive loop chrome — stop/resume availability is this, not `running`.
    drive: DriveUi,
    /// Partial agent-text line being streamed (flushed on newline / next event).
    cur: String,
    /// Partial reasoning line being streamed — a stream separate from `cur`.
    cur_thought: String,
    /// Work-item id tagging the next `push` during fan-out.
    stream_worker: Option<String>,
    /// Live fan-out roster; `None` outside worker turns (ADR-0046).
    swarm: Option<SwarmRoster>,
    // ── live attribution context (drives the pane title) ──
    cur_phase: Option<String>,
    cur_act: Option<Act>,
    cur_recovery: Option<RecoveryMode>,
    cur_iter: Option<(u32, Option<u32>)>,
    // ── splash-only effects (Kitsune intro) ──
    anims: Vec<Anim>,
    /// While `Some`, The Kitsune title card owns the frame until this deadline
    /// (or the first key/click). Armed by [`UiState::arm_intro`] from `run`, so the
    /// headless render paths and tests — which construct state directly — never see it.
    splash: Option<Instant>,
    /// `YOKAI_REDUCED_MOTION` at construction. Skips the splash hold and both coalesces.
    reduced_motion: bool,
    /// Top-line offset into the agent stream. When [`Self::stream_follow`] is set, the
    /// render path pins this to the bottom each frame; otherwise ↑/↓/PgUp/PgDn / wheel
    /// move it.
    stream_scroll: u16,
    /// Left-column offset into the agent stream (unwrap; ←/→ / Shift+wheel).
    stream_scroll_x: u16,
    /// Stick to the newest stream lines. Cleared when the user scrolls up; re-armed
    /// when they reach the bottom again. Vertical only — horizontal pan does not
    /// clear it.
    stream_follow: bool,
    /// Last drawn stream viewport height (inner rows) — page-scroll uses this.
    stream_viewport_h: u16,
    /// Last drawn stream viewport width (inner cols) — horizontal scroll uses this.
    stream_viewport_w: u16,
    /// Cached `build_stream` output; rebuilt when log/theme/width dirty.
    /// `Arc` so paints share the cache and only clone the visible window.
    stream_cache: Option<(usize, usize, Arc<Vec<Line<'static>>>)>,
    stream_dirty: bool,
    /// Quit confirmation popup is open — `y` quits, `n`/`Esc` cancels; other keys idle.
    quit_confirm: bool,
    preparation_queued: bool,
    /// Hit-test rects from the last draw — mouse reframes only.
    hits: HitAreas,
    last_draw: Instant,
    /// Set when state changed and the next loop iteration should paint (even if no
    /// animation is running). Cleared after a successful `terminal.draw`.
    dirty: bool,
    /// Last time agent/stream progress arrived — drives adaptive FPS (ADR-0034).
    last_progress: Instant,
    run_started: Instant,
    /// What the cockpit is waiting on while a phase runs (`agent` / `sensors` / none).
    wait_kind: WaitKind,
    /// Cached wordmark spans for the current theme gradient endpoints.
    wordmark: Option<WordmarkCache>,
    /// Deliverable view state (ADR-0019) — lazy git/highlight off the draw path.
    deliverable: DeliverableState,
    /// Cockpit phase rail marks (plan→…→gate); see ADR-0037 / ADR-0045.
    rail: Vec<PhaseRailMark>,
    /// Which station is current (`None` when muted / idle / skipped flash).
    rail_current: Option<PhaseRailStation>,
    /// When true, the rail paints fully dim (recovery / halt / between phases).
    rail_muted: bool,
    /// The **focused phase** when the operator moved off the streamed one; `None`
    /// follows the live phase. Never equal to `cur_phase`.
    focus_pin: Option<String>,
    /// Disk records for the pinned phase's detail pane; dropped when stale.
    phase_detail: Option<phase_detail::PhaseDetail>,
    /// Top wrapped row of the detail pane; reset when focus moves.
    detail_scroll: u16,
    /// Last drawn detail-pane limits — key scrolling clamps and pages with these.
    detail_max_scroll: u16,
    detail_viewport_h: u16,
}

/// What a quiet cockpit is waiting on (shown in the status line).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum WaitKind {
    #[default]
    None,
    Agent,
    Sensors,
}

/// Supervisor loop as the footer/header see it (ADR-0041).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum DriveUi {
    #[default]
    Live,
    Stopped,
    Halted,
    Complete,
}

/// Stations on the cockpit **phase rail** (ADR-0037 / ADR-0045) — flattened Plan /
/// Build-loop / Seal / gate path. Not domain "steps"; UI stations only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PhaseRailStation {
    Plan,
    Split,
    Workers,
    Merge,
    Coder,
    Sensors,
    JudgeSplit,
    JudgeWorkers,
    JudgeMerge,
    Judge,
    Seal,
    Gate,
}

const PHASE_RAIL_STATIONS: &[PhaseRailStation] = &[
    PhaseRailStation::Plan,
    PhaseRailStation::Coder,
    PhaseRailStation::Sensors,
    PhaseRailStation::Judge,
    PhaseRailStation::Seal,
    PhaseRailStation::Gate,
];

const SWARM_RAIL_STATIONS: &[PhaseRailStation] = &[
    PhaseRailStation::Plan,
    PhaseRailStation::Split,
    PhaseRailStation::Workers,
    PhaseRailStation::Merge,
    PhaseRailStation::Coder,
    PhaseRailStation::Sensors,
    PhaseRailStation::JudgeSplit,
    PhaseRailStation::JudgeWorkers,
    PhaseRailStation::JudgeMerge,
    PhaseRailStation::Judge,
    PhaseRailStation::Seal,
    PhaseRailStation::Gate,
];

impl PhaseRailStation {
    fn label(self) -> &'static str {
        match self {
            PhaseRailStation::Plan => "plan",
            PhaseRailStation::Split => "split",
            PhaseRailStation::Workers => "workers",
            PhaseRailStation::Merge => "merge",
            PhaseRailStation::Coder => "coder",
            PhaseRailStation::Sensors => "sensors",
            PhaseRailStation::JudgeSplit => "judge-split",
            PhaseRailStation::JudgeWorkers => "judge-workers",
            PhaseRailStation::JudgeMerge => "judge-merge",
            PhaseRailStation::Judge => "judge",
            PhaseRailStation::Seal => "seal",
            PhaseRailStation::Gate => "gate",
        }
    }
}

/// Per-station mark on the phase rail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum PhaseRailMark {
    #[default]
    Upcoming,
    Current,
    Done,
    Skipped,
}

/// Cached gradient wordmark: theme name + endpoints + prebuilt spans.
struct WordmarkCache {
    name: &'static str,
    grad_a: (u8, u8, u8),
    grad_b: (u8, u8, u8),
    spans: Vec<Span<'static>>,
}

impl UiState {
    fn new(cfg: RunConfig) -> Self {
        // Prefer an already-resolved hour (from `run`); default terminal in tests / headless.
        let theme_idx = theme_idx_for(cfg.theme.unwrap_or(ThemeHour::Terminal));
        let reduced_motion = reduced_motion_enabled();
        let mut s = Self {
            cfg,
            view: View::Cockpit,
            theme_idx,
            phases: Vec::new(),
            ledger: Vec::new(),
            sessions: Vec::new(),
            sessions_scroll: 0,
            sessions_selected: None,
            sessions_last_max: None,
            session_contexts: Default::default(),
            live_sessions: Default::default(),
            log: VecDeque::new(),
            log_bytes: 0,
            stream_budget_notified: false,
            status: "starting…".to_string(),
            running: None,
            model: None,
            active_agent: None,
            total_cost: 0.0,
            total_tokens: 0,
            ctx_used: 0,
            ctx_size: 0,
            ctx_declared: 0,
            ctx_seen: false,
            ctx_shown: 0.0,
            ctx_model: None,
            done: false,
            drive: DriveUi::Live,
            cur: String::new(),
            cur_thought: String::new(),
            stream_worker: None,
            swarm: None,
            cur_phase: None,
            cur_act: None,
            cur_recovery: None,
            cur_iter: None,
            // Intro coalesce, unless reduced motion asked for the cockpit immediately.
            anims: intro_coalesce(reduced_motion),
            splash: None,
            reduced_motion,
            stream_scroll: 0,
            stream_scroll_x: 0,
            stream_follow: true,
            stream_viewport_h: 20,
            stream_viewport_w: 40,
            stream_cache: None,
            stream_dirty: true,
            quit_confirm: false,
            preparation_queued: false,
            hits: HitAreas::default(),
            // Backdate so the first paint is not rate-limited.
            last_draw: Instant::now() - Duration::from_millis(FRAME_MS),
            dirty: true,
            last_progress: Instant::now(),
            run_started: Instant::now(),
            wait_kind: WaitKind::None,
            wordmark: None,
            deliverable: DeliverableState::default(),
            rail: vec![PhaseRailMark::Upcoming; PHASE_RAIL_STATIONS.len()],
            rail_current: None,
            rail_muted: true,
            focus_pin: None,
            phase_detail: None,
            detail_scroll: 0,
            detail_max_scroll: 0,
            detail_viewport_h: 20,
        };
        s.refresh_phases();
        s.refresh_ledger();
        s.refresh_sessions();
        s
    }

    /// Attach the deliverable load channel (live `run` path only).
    fn with_deliverable_tx(
        mut self,
        tx: tokio::sync::mpsc::UnboundedSender<DeliverableMsg>,
    ) -> Self {
        self.deliverable = DeliverableState::with_tx(tx);
        self
    }

    fn swarm_rail(&self) -> bool {
        if self.cfg.token_savings || !self.cfg.swarm.enabled {
            return false;
        }
        let Some(id) = self.cur_phase.as_deref() else {
            return false;
        };
        self.phases
            .iter()
            .find(|p| p.id == id)
            .is_some_and(|p| p.strategy == BuildStrategy::Swarm)
    }

    fn stations(&self) -> &'static [PhaseRailStation] {
        if self.swarm_rail() {
            SWARM_RAIL_STATIONS
        } else {
            PHASE_RAIL_STATIONS
        }
    }

    fn station_index(&self, station: PhaseRailStation) -> Option<usize> {
        self.stations().iter().position(|&s| s == station)
    }

    fn rail_get(&self, station: PhaseRailStation) -> PhaseRailMark {
        self.station_index(station)
            .and_then(|i| self.rail.get(i).copied())
            .unwrap_or(PhaseRailMark::Upcoming)
    }

    fn rail_set(&mut self, station: PhaseRailStation, mark: PhaseRailMark) {
        if let Some(i) = self.station_index(station) {
            if let Some(slot) = self.rail.get_mut(i) {
                *slot = mark;
            }
        }
    }

    /// Reset the phase rail for a new phase (all upcoming, unmuted, no current).
    fn rail_reset(&mut self) {
        self.rail = vec![PhaseRailMark::Upcoming; self.stations().len()];
        self.rail_current = None;
        self.rail_muted = false;
    }

    /// Dim the whole rail (recovery / halt / verified / complete).
    fn rail_mute(&mut self) {
        self.rail_muted = true;
        self.rail_current = None;
    }

    /// Mark `station` current; previous current becomes Done.
    fn rail_advance(&mut self, station: PhaseRailStation) {
        if self.station_index(station).is_none() {
            return;
        }
        self.rail_muted = false;
        if let Some(prev) = self.rail_current {
            if prev != station && self.rail_get(prev) == PhaseRailMark::Current {
                self.rail_set(prev, PhaseRailMark::Done);
            }
        }
        self.rail_set(station, PhaseRailMark::Current);
        self.rail_current = Some(station);
    }

    /// Replay the Build swarm segment: plan stays done; implement and judge
    /// fan-out stations reset to upcoming; wait for SplitStarted (ADR-0048).
    fn rail_replay_swarm_build(&mut self) {
        self.rail_muted = false;
        self.rail_set(PhaseRailStation::Plan, PhaseRailMark::Done);
        for st in [
            PhaseRailStation::Split,
            PhaseRailStation::Workers,
            PhaseRailStation::Merge,
            PhaseRailStation::Coder,
            PhaseRailStation::Sensors,
            PhaseRailStation::JudgeSplit,
            PhaseRailStation::JudgeWorkers,
            PhaseRailStation::JudgeMerge,
            PhaseRailStation::Judge,
        ] {
            self.rail_set(st, PhaseRailMark::Upcoming);
        }
        self.rail_current = None;
    }

    /// Replay the Build segment for a `[plain]` phase: plan stays done;
    /// coder/sensors/judge reset; coder current.
    fn rail_replay_build(&mut self) {
        self.rail_muted = false;
        self.rail_set(PhaseRailStation::Plan, PhaseRailMark::Done);
        self.rail_set(PhaseRailStation::Coder, PhaseRailMark::Current);
        self.rail_set(PhaseRailStation::Sensors, PhaseRailMark::Upcoming);
        self.rail_set(PhaseRailStation::Judge, PhaseRailMark::Upcoming);
        self.rail_current = Some(PhaseRailStation::Coder);
    }

    /// Authoritative sensors red (or judge off) — judge stations flash skipped.
    fn rail_skip_judge(&mut self) {
        self.rail_muted = false;
        if self.rail_current == Some(PhaseRailStation::Sensors) {
            self.rail_set(PhaseRailStation::Sensors, PhaseRailMark::Done);
        }
        for st in [
            PhaseRailStation::JudgeSplit,
            PhaseRailStation::JudgeWorkers,
            PhaseRailStation::JudgeMerge,
            PhaseRailStation::Judge,
        ] {
            if self.station_index(st).is_some() {
                self.rail_set(st, PhaseRailMark::Skipped);
            }
        }
        self.rail_current = None;
    }

    /// Scroll the agent stream by `delta` lines (negative = up). Leaving the bottom
    /// clears follow; landing on the bottom re-arms it. No-op outside the cockpit.
    fn scroll_stream(&mut self, delta: i32) {
        if self.view != View::Cockpit || self.quit_confirm {
            return;
        }
        let n_lines = stream_line_count(self);
        let max = n_lines.saturating_sub(self.stream_viewport_h as usize) as u16;
        let next = (i32::from(self.stream_scroll) + delta).clamp(0, i32::from(max)) as u16;
        if next != self.stream_scroll || self.stream_follow != (next >= max) {
            self.stream_scroll = next;
            self.stream_follow = next >= max;
            self.dirty = true;
        }
    }

    /// Scroll the agent stream horizontally by `delta` columns. Does not clear follow.
    fn scroll_stream_x(&mut self, delta: i32) {
        if self.view != View::Cockpit || self.quit_confirm {
            return;
        }
        let max = stream_max_scroll_x(self);
        let next = (i32::from(self.stream_scroll_x) + delta).clamp(0, i32::from(max)) as u16;
        if next != self.stream_scroll_x {
            self.stream_scroll_x = next;
            self.dirty = true;
        }
    }

    fn scroll_roster(&mut self, delta: i32) {
        if self.view != View::Cockpit || self.quit_confirm {
            return;
        }
        let Some(s) = self.swarm.as_mut() else {
            return;
        };
        let max = s.rows.len().saturating_sub(s.viewport_h.max(1) as usize) as i32;
        let next = (i32::from(s.scroll_y) + delta).clamp(0, max.max(0)) as u16;
        if next != s.scroll_y {
            s.scroll_y = next;
            self.dirty = true;
        }
    }

    fn scroll_roster_x(&mut self, delta: i32) {
        if self.view != View::Cockpit || self.quit_confirm {
            return;
        }
        let Some(s) = self.swarm.as_mut() else {
            return;
        };
        let max = (s.content_w as i32)
            .saturating_sub(i32::from(s.viewport_w.max(1)))
            .max(0);
        let next = (i32::from(s.scroll_x) + delta).clamp(0, max) as u16;
        if next != s.scroll_x {
            s.scroll_x = next;
            self.dirty = true;
        }
    }

    /// The **focused phase**: the operator's pin, else the streamed phase. `None`
    /// while following before any phase has started in this launch.
    fn focused_phase_id(&self) -> Option<&str> {
        self.focus_pin.as_deref().or(self.cur_phase.as_deref())
    }

    fn focused_phase(&self) -> Option<&Phase> {
        let id = self.focused_phase_id()?;
        self.phases.iter().find(|p| p.id == id)
    }

    /// The Cockpit body shows the detail pane, not the live act map / roster / stream.
    fn shows_phase_detail(&self) -> bool {
        self.focus_pin.is_some()
    }

    /// Move the focused phase by `delta` rows. From follow mode with no streamed
    /// phase, the first move lands on the first runnable phase.
    fn move_phase_focus(&mut self, delta: i32) {
        if self.view != View::Cockpit || self.quit_confirm || self.phases.is_empty() {
            return;
        }
        let last = self.phases.len() - 1;
        let current = self
            .focused_phase_id()
            .and_then(|id| self.phases.iter().position(|p| p.id == id));
        let next = match current {
            Some(i) => i.saturating_add_signed(delta as isize).min(last),
            None => backlog::first_runnable(&self.phases)
                .ok()
                .flatten()
                .and_then(|p| self.phases.iter().position(|q| q.id == p.id))
                .unwrap_or(0),
        };
        self.focus_phase_at(next);
    }

    /// Focus the phase at list `index`. Landing on the streamed phase follows it again.
    fn focus_phase_at(&mut self, index: usize) {
        let Some(id) = self.phases.get(index).map(|p| p.id.as_str()) else {
            return;
        };
        let pin = (self.cur_phase.as_deref() != Some(id)).then(|| id.to_string());
        if pin != self.focus_pin {
            self.focus_pin = pin;
            self.detail_scroll = 0;
            self.dirty = true;
        }
    }

    /// `Esc` / `End`: back to the live phase, following it and the stream's tail.
    fn focus_live_phase(&mut self) {
        if self.view != View::Cockpit || self.quit_confirm {
            return;
        }
        let refollow = !self.stream_follow;
        if self.focus_pin.take().is_some() || refollow {
            self.stream_follow = true;
            self.dirty = true;
        }
    }

    fn scroll_detail(&mut self, delta: i32) {
        if self.view != View::Cockpit || self.quit_confirm {
            return;
        }
        let next = (i32::from(self.detail_scroll) + delta)
            .clamp(0, i32::from(self.detail_max_scroll)) as u16;
        if next != self.detail_scroll {
            self.detail_scroll = next;
            self.dirty = true;
        }
    }

    /// Scroll whichever Cockpit body is showing: the detail pane or the agent stream.
    fn scroll_body(&mut self, delta: i32) {
        if self.shows_phase_detail() {
            self.scroll_detail(delta);
        } else {
            self.scroll_stream(delta);
        }
    }

    /// One page of the showing Cockpit body, in rows.
    fn body_page(&self) -> i32 {
        let h = if self.shows_phase_detail() {
            self.detail_viewport_h
        } else {
            self.stream_viewport_h
        };
        i32::from(h).max(1)
    }

    /// Raise The Kitsune title card for the intro. Called only from `run` (the
    /// live path), so the coalesce already queued in `new` plays *over the guardian*
    /// first; when the card lifts, a fresh coalesce brings the cockpit in.
    /// Reduced motion leaves the cockpit in place: no hold, no coalesce.
    fn arm_intro(&mut self) {
        if self.reduced_motion {
            return;
        }
        self.splash = Some(Instant::now() + Duration::from_millis(SPLASH_MS));
    }

    /// Retire the title card once its beat has passed, materializing the cockpit in.
    fn tick_splash(&mut self) {
        if self
            .splash
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.end_splash();
        }
    }

    /// Dismiss the title card now (deadline reached, or a key pressed) and hand off to
    /// the cockpit with its own coalesce — the guardian recedes as the instrument wakes.
    fn end_splash(&mut self) {
        if self.splash.take().is_none() {
            return;
        }
        self.dirty = true;
        if self.reduced_motion {
            return;
        }
        self.anims.push(Anim {
            target: FxTarget::Full,
            fx: fx::coalesce((280, Interpolation::QuadOut)),
        });
    }

    fn phase_tier(&self) -> crate::domain::ModelTier {
        self.cur_phase
            .as_ref()
            .and_then(|id| self.phases.iter().find(|p| p.id == *id).map(|p| p.tier))
            .unwrap_or_default()
    }

    fn role_agent(&self, kind: RoleKind) -> String {
        self.cfg.display_agent(kind, self.phase_tier()).to_string()
    }

    fn refresh_phases(&mut self) {
        if let Ok(mut phases) = backlog::parse(&self.cfg.backlog_path()) {
            for phase in &mut phases {
                self.cfg.apply_phase_override(phase);
            }
            self.phases = phases;
        }
        if let Some(pin) = self.focus_pin.as_deref() {
            if !self.phases.iter().any(|p| p.id == pin) {
                self.focus_pin = None;
            }
        }
        self.phase_detail = None;
    }

    fn refresh_ledger(&mut self) {
        self.ledger = ledger::read(&self.cfg.ledger_path());
        let proving = DeliverableState::proving_runs(&self.ledger);
        let repo = self.cfg.repo.clone();
        let pal = highlight_palette(&self.target_theme());
        self.deliverable.on_proving_changed(&proving, repo, pal);
        self.phase_detail = None;
    }

    /// Seed the sessions view from the durable log (prior runs). During this run,
    /// new sessions arrive as `SessionRecorded` events and are pushed on top — so we
    /// seed once at startup and never re-read, avoiding double-counting (ADR-0009).
    fn refresh_sessions(&mut self) {
        let mut all = sessions::read(&self.cfg.sessions_path());
        if all.len() > SESSION_CAP {
            all.drain(..all.len() - SESSION_CAP);
        }
        self.sessions = all;
    }

    fn push_session(&mut self, rec: SessionRecord) {
        if let Some(id) = &rec.session_id {
            self.cache_context(
                (rec.agent.clone(), id.clone()),
                rec.tokens,
                rec.context_size,
            );
        }
        self.sessions.push(rec);
        while self.sessions.len() > SESSION_CAP {
            self.sessions.remove(0);
            self.sessions_selected = self.sessions_selected.map(|index| index.saturating_sub(1));
        }
        self.session_contexts.retain(|key, _| {
            self.live_sessions.values().any(|live| live == key)
                || self
                    .sessions
                    .iter()
                    .any(|r| r.agent == key.0 && r.session_id.as_ref() == Some(&key.1))
        });
    }

    fn cache_context(&mut self, key: (String, String), used: Option<u64>, size: Option<u64>) {
        let previous = self.session_reading(&key.0, &key.1);
        let entry = self.session_contexts.entry(key).or_insert(previous);
        if used.is_some() {
            entry.0 = used;
        }
        if size.is_some() {
            entry.1 = size;
        }
    }

    fn session_reading(&self, agent: &str, id: &str) -> (Option<u64>, Option<u64>) {
        if let Some(reading) = self
            .session_contexts
            .get(&(agent.to_string(), id.to_string()))
        {
            return *reading;
        }
        let mut reading = (None, None);
        for rec in self
            .sessions
            .iter()
            .rev()
            .filter(|r| r.agent == agent && r.session_id.as_deref() == Some(id))
        {
            reading.0 = reading.0.or(rec.tokens);
            reading.1 = reading.1.or(rec.context_size);
            if reading.0.is_some() && reading.1.is_some() {
                break;
            }
        }
        reading
    }

    fn record_reading(&self, rec: &SessionRecord) -> (Option<u64>, Option<u64>) {
        rec.session_id
            .as_deref()
            .map(|id| self.session_reading(&rec.agent, id))
            .unwrap_or((rec.tokens, rec.context_size))
    }

    fn session_column(&self, agent: &str, id: Option<&str>, model: Option<&str>) -> String {
        let short = id
            .map(|id| {
                short_session_id(
                    id,
                    self.sessions
                        .iter()
                        .filter_map(|r| r.session_id.as_deref())
                        .chain(self.live_sessions.values().map(|(_, id)| id.as_str())),
                )
            })
            .unwrap_or_else(|| "—".into());
        format!("{short:<13} {}", agent_model_label(agent, model))
    }

    fn open_session(&mut self, worker: Option<String>, agent: String, id: String, resumed: bool) {
        let reading = if resumed {
            self.session_reading(&agent, &id)
        } else {
            (None, None)
        };
        self.session_contexts
            .insert((agent.clone(), id.clone()), reading);
        self.live_sessions
            .insert(worker.clone(), (agent.clone(), id));
        if let Some(worker) = worker {
            if let Some(row) = self
                .swarm
                .as_mut()
                .and_then(|r| r.rows.iter_mut().find(|r| r.id == worker))
            {
                row.ctx_seen = reading.0.is_some();
                row.ctx_used = reading.0.unwrap_or(0);
                row.ctx_size = reading.1.unwrap_or(0);
                row.ctx_declared = reading.1.unwrap_or(0);
            }
        } else {
            self.active_agent = Some(agent);
            self.ctx_used = reading.0.unwrap_or(0);
            self.ctx_size = reading.1.unwrap_or(0);
            self.ctx_declared = reading.1.unwrap_or(0);
            self.ctx_seen = reading.0.is_some();
            self.ctx_model = None;
            self.sync_ctx_shown();
        }
    }

    /// Wipe the live agent stream for a new phase — disk audit stays the archive (ADR-0025).
    fn clear_agent_stream(&mut self) {
        self.log.clear();
        self.log_bytes = 0;
        self.cur.clear();
        self.cur_thought.clear();
        self.stream_worker = None;
        self.stream_cache = None;
        self.stream_dirty = true;
        self.stream_budget_notified = false;
        self.stream_scroll = 0;
        self.stream_scroll_x = 0;
        self.stream_follow = true;
    }

    fn push(&mut self, e: Entry) {
        self.push_tagged(self.stream_worker.clone(), e);
    }

    fn push_tagged(&mut self, worker: Option<String>, e: Entry) {
        let item = LogItem { worker, entry: e };
        let bytes = item.retained_bytes();
        self.log.push_back(item);
        self.log_bytes += bytes;
        let mut evicted = false;
        while self.log.len() > LOG_LINE_CAP || self.log_bytes > LOG_BYTE_BUDGET {
            if !self.evict_oldest() {
                break;
            }
            evicted = true;
        }
        if evicted && !self.stream_budget_notified {
            self.stream_budget_notified = true;
            self.pin_budget_notice();
        }
        self.stream_dirty = true;
    }

    /// Drop the oldest stream entry, keeping a pinned budget-notice at the front
    /// when one is already showing so later eviction does not erase it.
    fn evict_oldest(&mut self) -> bool {
        if self.log.is_empty() {
            return false;
        }
        let notice_front = self.log.front().is_some_and(LogItem::is_budget_notice);
        if notice_front && self.log.len() >= 2 {
            let notice = self.log.pop_front().expect("notice");
            let old = self.log.pop_front().expect("second");
            self.log_bytes = self.log_bytes.saturating_sub(old.retained_bytes());
            self.log.push_front(notice);
            return true;
        }
        if let Some(old) = self.log.pop_front() {
            self.log_bytes = self.log_bytes.saturating_sub(old.retained_bytes());
            true
        } else {
            false
        }
    }

    fn pin_budget_notice(&mut self) {
        if self.log.front().is_some_and(LogItem::is_budget_notice) {
            return;
        }
        let notice = LogItem {
            worker: None,
            entry: Entry::Driver("… earlier stream dropped (memory budget)".into()),
        };
        let nb = notice.retained_bytes();
        while !self.log.is_empty()
            && (self.log.len() >= LOG_LINE_CAP || self.log_bytes + nb > LOG_BYTE_BUDGET)
        {
            // Evict under the notice we are about to pin (no notice yet).
            if let Some(old) = self.log.pop_front() {
                self.log_bytes = self.log_bytes.saturating_sub(old.retained_bytes());
            }
        }
        self.log.push_front(notice);
        self.log_bytes += nb;
    }

    /// Append streamed agent text, flushing complete lines into the stream.
    fn accumulate(&mut self, t: &str) {
        append_capped(&mut self.cur, t, CUR_BYTE_CAP);
        while let Some(i) = self.cur.find('\n') {
            let line = self.cur[..i].trim_end().to_string();
            self.cur.replace_range(..=i, "");
            self.push(Entry::Agent(line));
        }
    }

    /// Flush any partial agent-text line into the stream.
    fn flush_cur(&mut self) {
        if !self.cur.is_empty() {
            let line = std::mem::take(&mut self.cur);
            self.push(Entry::Agent(line.trim_end().to_string()));
        }
    }

    /// Append streamed reasoning, flushing complete lines as thoughts. Blank lines
    /// are dropped so a thought block reads as quiet prose, not lone glyphs.
    fn accumulate_thought(&mut self, t: &str) {
        append_capped(&mut self.cur_thought, t, CUR_BYTE_CAP);
        while let Some(i) = self.cur_thought.find('\n') {
            let line = self.cur_thought[..i].trim_end().to_string();
            self.cur_thought.replace_range(..=i, "");
            if !line.is_empty() {
                self.push(Entry::Thought(line));
            }
        }
    }

    /// Flush any partial thought line into the stream.
    fn flush_thought(&mut self) {
        if !self.cur_thought.is_empty() {
            let line = std::mem::take(&mut self.cur_thought).trim_end().to_string();
            if !line.is_empty() {
                self.push(Entry::Thought(line));
            }
        }
    }

    fn roster_row_mut(&mut self, id: &str) -> Option<&mut RosterRow> {
        self.swarm
            .as_mut()
            .and_then(|s| s.rows.iter_mut().find(|r| r.id == id))
    }

    fn focused_id(&self) -> Option<&str> {
        let s = self.swarm.as_ref()?;
        if s.rows.iter().any(|r| r.id == s.focused) {
            Some(s.focused.as_str())
        } else {
            s.rows.first().map(|r| r.id.as_str())
        }
    }

    fn focused_row(&self) -> Option<&RosterRow> {
        let id = self.focused_id()?;
        self.swarm.as_ref()?.rows.iter().find(|r| r.id == id)
    }

    fn swarm_running_total(&self) -> Option<(usize, usize, SwarmKind)> {
        let s = self.swarm.as_ref()?;
        let running = s
            .rows
            .iter()
            .filter(|r| r.status == RosterStatus::Running)
            .count();
        Some((running, s.rows.len(), s.kind))
    }

    fn open_roster(&mut self, kind: SwarmKind, items: Vec<WorkItem>) {
        let rows: Vec<RosterRow> = items
            .into_iter()
            .map(|item| RosterRow {
                id: item.id,
                title: item.title,
                status: RosterStatus::Running,
                last_line: String::new(),
                last_emit: Instant::now(),
                cur: String::new(),
                cur_thought: String::new(),
                ctx_used: 0,
                ctx_size: 0,
                ctx_declared: 0,
                ctx_seen: false,
                ctx_shown: 0.0,
                ctx_model: None,
            })
            .collect();
        let focused = rows.first().map(|r| r.id.clone()).unwrap_or_default();
        self.swarm = Some(SwarmRoster {
            kind,
            rows,
            focused,
            scroll_y: 0,
            scroll_x: 0,
            viewport_h: 8,
            viewport_w: 20,
            content_w: 0,
        });
        self.stream_scroll_x = 0;
        self.stream_follow = true;
        self.stream_dirty = true;
        self.apply_focused_gauge();
    }

    fn lift_roster(&mut self) {
        if let Some(s) = self.swarm.as_mut() {
            for row in &mut s.rows {
                if row.status == RosterStatus::Running {
                    row.status = RosterStatus::Aborted;
                    if row.last_line.is_empty() {
                        row.last_line = "aborted".into();
                    }
                }
            }
        }
        self.flush_all_roster_partials();
        self.swarm = None;
        self.stream_worker = None;
        self.pinned_gauge_from_global();
        self.stream_follow = true;
        self.stream_dirty = true;
    }

    fn flush_all_roster_partials(&mut self) {
        let ids: Vec<String> = self
            .swarm
            .as_ref()
            .map(|s| s.rows.iter().map(|r| r.id.clone()).collect())
            .unwrap_or_default();
        for id in ids {
            self.flush_worker_cur(&id);
            self.flush_worker_thought(&id);
        }
    }

    fn flush_worker_cur(&mut self, id: &str) {
        let line = self.roster_row_mut(id).and_then(|row| {
            if row.cur.is_empty() {
                None
            } else {
                Some(std::mem::take(&mut row.cur))
            }
        });
        if let Some(line) = line {
            self.push_tagged(
                Some(id.to_string()),
                Entry::Agent(line.trim_end().to_string()),
            );
        }
    }

    fn flush_worker_thought(&mut self, id: &str) {
        let line = self.roster_row_mut(id).and_then(|row| {
            if row.cur_thought.is_empty() {
                None
            } else {
                Some(std::mem::take(&mut row.cur_thought))
            }
        });
        if let Some(line) = line {
            let line = line.trim_end().to_string();
            if !line.is_empty() {
                self.push_tagged(Some(id.to_string()), Entry::Thought(line));
            }
        }
    }

    fn focus_worker(&mut self, id: &str) {
        let exists = self
            .swarm
            .as_ref()
            .is_some_and(|s| s.rows.iter().any(|r| r.id == id));
        if !exists {
            return;
        }
        if self.focused_id() == Some(id) {
            return;
        }
        if let Some(s) = self.swarm.as_mut() {
            s.focused = id.to_string();
        }
        self.stream_scroll_x = 0;
        self.stream_follow = true;
        self.stream_dirty = true;
        self.apply_focused_gauge();
        self.dirty = true;
    }

    fn mark_worker_done(&mut self, id: &str, fail: bool) {
        let status = if fail {
            RosterStatus::Fail
        } else {
            RosterStatus::Done
        };
        if let Some(row) = self.roster_row_mut(id) {
            row.status = status;
            if fail && row.last_line.is_empty() {
                row.last_line = "failed".into();
            }
        }
        self.flush_worker_cur(id);
        self.flush_worker_thought(id);
        self.apply_focused_gauge();
        self.stream_dirty = true;
    }

    fn apply_focused_gauge(&mut self) {
        let snap = {
            let Some(row) = self.focused_row() else {
                return;
            };
            (
                row.ctx_used,
                row.ctx_size,
                row.ctx_declared,
                row.ctx_seen,
                row.ctx_shown,
                row.ctx_model.clone(),
            )
        };
        self.ctx_used = snap.0;
        self.ctx_size = snap.1;
        self.ctx_declared = snap.2;
        self.ctx_seen = snap.3;
        self.ctx_shown = snap.4;
        self.ctx_model = snap.5.clone();
        if let Some(m) = snap.5 {
            self.model = Some(m);
        }
    }

    fn pinned_gauge_from_global(&mut self) {
        // After lift, gauge follows the next sequential turn's untagged usage.
        self.ctx_used = 0;
        self.ctx_size = 0;
        self.ctx_seen = false;
        self.ctx_shown = 0.0;
        // Keep ctx_declared / ctx_model so OpenCode still has a window size.
    }

    fn set_row_last_line(&mut self, id: &str, line: &str) {
        if let Some(row) = self.roster_row_mut(id) {
            row.last_line = truncate_last_line(line);
        }
    }

    fn touch_row_emit(&mut self, id: &str) {
        if let Some(row) = self.roster_row_mut(id) {
            row.last_emit = Instant::now();
        }
    }

    fn store_row_usage(&mut self, id: &str, used: u64, size: u64) {
        let focused = self.focused_id() == Some(id);
        if let Some(row) = self.roster_row_mut(id) {
            row.ctx_used = used;
            row.ctx_size = size;
            row.ctx_seen = true;
            row.ctx_shown = ctx_ratio(used, size);
        }
        if focused {
            self.ctx_used = used;
            self.ctx_size = size;
            self.ctx_seen = true;
            self.sync_ctx_shown();
        }
    }

    fn store_row_window(&mut self, id: &str, size: u64) {
        let focused = self.focused_id() == Some(id);
        if let Some(row) = self.roster_row_mut(id) {
            row.ctx_declared = size;
        }
        if focused {
            self.ctx_declared = size;
        }
    }

    fn store_row_model(&mut self, id: &str, m: &str) {
        let focused = self.focused_id() == Some(id);
        if let Some(row) = self.roster_row_mut(id) {
            if row.ctx_model.as_deref() != Some(m) {
                row.ctx_used = 0;
                row.ctx_size = 0;
                row.ctx_declared = 0;
                row.ctx_seen = false;
                row.ctx_shown = 0.0;
                row.ctx_model = Some(m.to_string());
            }
        }
        if focused {
            if self.ctx_model.as_deref() != Some(m) {
                self.ctx_used = 0;
                self.ctx_size = 0;
                self.ctx_declared = 0;
                self.ctx_seen = false;
                self.ctx_shown = 0.0;
                self.ctx_model = Some(m.to_string());
            }
            self.model = Some(m.to_string());
        }
    }

    fn accumulate_worker(&mut self, id: &str, t: &str) {
        let lines = if let Some(row) = self.roster_row_mut(id) {
            append_capped(&mut row.cur, t, CUR_BYTE_CAP);
            let mut flushed = Vec::new();
            while let Some(i) = row.cur.find('\n') {
                let line = row.cur[..i].trim_end().to_string();
                row.cur.replace_range(..=i, "");
                flushed.push(line);
            }
            if let Some(last) = flushed.last() {
                row.last_line = truncate_last_line(last);
            } else if !row.cur.is_empty() {
                row.last_line = truncate_last_line(&row.cur);
            }
            flushed
        } else {
            Vec::new()
        };
        for line in lines {
            self.push_tagged(Some(id.to_string()), Entry::Agent(line));
        }
    }

    fn accumulate_worker_thought(&mut self, id: &str, t: &str) {
        let lines = if let Some(row) = self.roster_row_mut(id) {
            append_capped(&mut row.cur_thought, t, CUR_BYTE_CAP);
            let mut flushed = Vec::new();
            while let Some(i) = row.cur_thought.find('\n') {
                let line = row.cur_thought[..i].trim_end().to_string();
                row.cur_thought.replace_range(..=i, "");
                if !line.is_empty() {
                    flushed.push(line);
                }
            }
            flushed
        } else {
            Vec::new()
        };
        for line in lines {
            self.push_tagged(Some(id.to_string()), Entry::Thought(line));
        }
    }

    /// The gauge denominator: the live window size once usage has streamed, else the
    /// model's declared window (so cursor's window still reads as a real size).
    fn effective_size(&self) -> u64 {
        if self.ctx_seen {
            self.ctx_size
        } else {
            self.ctx_declared
        }
    }

    /// Snap the displayed context ratio to the live target.
    fn sync_ctx_shown(&mut self) {
        self.ctx_shown = ctx_ratio(self.ctx_used, self.effective_size());
    }

    /// True while the Kitsune splash (or its coalesce handoff) still needs frames.
    fn needs_anim(&self) -> bool {
        self.splash.is_some() || !self.anims.is_empty()
    }

    /// Frame budget: full rate while streaming, quiet rate when waiting silently.
    fn frame_ms(&self) -> u64 {
        if self.wait_kind != WaitKind::None && self.last_progress.elapsed() >= QUIET_AFTER {
            FRAME_MS_QUIET
        } else {
            FRAME_MS
        }
    }

    /// Quiet wait on agent/sensors — refresh status at quiet FPS without motion.
    fn quiet_waiting(&self) -> bool {
        self.running.is_some()
            && self.wait_kind != WaitKind::None
            && self.last_progress.elapsed() >= QUIET_AFTER
    }

    fn note_progress(&mut self) {
        self.last_progress = Instant::now();
    }

    fn set_wait(&mut self, kind: WaitKind) {
        self.wait_kind = kind;
        if kind != WaitKind::None {
            if let Some(id) = &self.running {
                self.status = match kind {
                    WaitKind::Agent => format!("waiting on agent… ({id})"),
                    WaitKind::Sensors => format!("waiting on sensors… ({id})"),
                    WaitKind::None => self.status.clone(),
                };
            }
        }
    }

    /// Wordmark spans for `th`, rebuilt only when the gradient endpoints change.
    fn wordmark_spans_cached(&mut self, th: &Theme) -> &[Span<'static>] {
        let stale = self
            .wordmark
            .as_ref()
            .is_none_or(|w| w.name != th.name || w.grad_a != th.grad_a || w.grad_b != th.grad_b);
        if stale {
            self.wordmark = Some(WordmarkCache {
                name: th.name,
                grad_a: th.grad_a,
                grad_b: th.grad_b,
                spans: wordmark_spans(th, " yokai"),
            });
        }
        &self.wordmark.as_ref().unwrap().spans
    }

    /// Active palette — snaps on `[t]` (no cross-fade).
    fn theme(&self) -> Theme {
        THEMES[self.theme_idx]
    }

    /// Alias used by older call sites / highlight paths.
    fn target_theme(&self) -> Theme {
        self.theme()
    }

    /// Snap `[t]` to the next theme immediately.
    fn switch_theme(&mut self) {
        self.theme_idx = (self.theme_idx + 1) % THEMES.len();
        self.stream_dirty = true;
        self.dirty = true;
        if self.view == View::Deliverable {
            self.deliverable
                .restyle_patch(highlight_palette(&self.target_theme()));
        }
    }

    /// Cycle the body view — shared by `[w]` and footer click (no dissolve).
    fn cycle_view(&mut self) {
        self.view = self.view.next();
        if self.view == View::Deliverable {
            self.ensure_deliverable_loaded();
        }
        self.dirty = true;
    }

    /// Kick a commit load for the expanded proving run when entering the view.
    fn ensure_deliverable_loaded(&mut self) {
        let proving = DeliverableState::proving_runs(&self.ledger);
        if proving.is_empty() {
            return;
        }
        // Default to the latest proving run when idle.
        if matches!(
            self.deliverable.commits,
            LoadState::Idle | LoadState::Err(_)
        ) {
            let repo = self.cfg.repo.clone();
            let pal = highlight_palette(&self.target_theme());
            let idx = proving.len() - 1;
            self.deliverable.select_run(idx, &proving, repo, pal);
            // Cursor on that run row.
            self.deliverable.cursor = idx;
        }
    }

    fn apply_deliverable_msg(&mut self, msg: DeliverableMsg) {
        let proving = DeliverableState::proving_runs(&self.ledger);
        let repo = self.cfg.repo.clone();
        let pal = highlight_palette(&self.target_theme());
        if self.deliverable.apply_msg(msg, &proving, repo, pal) {
            self.deliverable.clamp_cursor(proving.len());
            self.dirty = true;
        }
    }

    /// Navigate the deliverable tree; activates selection loads as the cursor moves.
    fn deliverable_move(&mut self, delta: i32) {
        let proving = DeliverableState::proving_runs(&self.ledger);
        let n = proving.len();
        self.deliverable.move_cursor(delta, n);
        self.sync_deliverable_selection();
        self.dirty = true;
    }

    /// Jump the tree cursor to an absolute row (mouse click) and load selection.
    fn deliverable_click_row(&mut self, row: usize) {
        let proving = DeliverableState::proving_runs(&self.ledger);
        let n = self.deliverable.rows(proving.len()).len();
        if n == 0 || row >= n {
            return;
        }
        self.deliverable.cursor = row;
        self.deliverable.focus = DeliverableFocus::Tree;
        self.sync_deliverable_selection();
        // Opening a file via click also focuses the patch pane for reading.
        if matches!(
            self.deliverable.current_row(proving.len()),
            Some(TreeRow::File(_))
        ) {
            self.deliverable.focus = DeliverableFocus::Patch;
        }
        self.dirty = true;
    }

    fn deliverable_scroll_patch(&mut self, delta: i32) {
        // Hit area is the full bordered pane; content viewport is inner (minus borders).
        let vh = self
            .hits
            .deliverable_patch
            .map(|r| r.height.saturating_sub(2))
            .unwrap_or(20)
            .max(1);
        self.deliverable.scroll_patch(delta, vh);
        self.deliverable.focus = DeliverableFocus::Patch;
        self.dirty = true;
    }

    fn deliverable_scroll_patch_x(&mut self, delta: i32) {
        let vw = self
            .hits
            .deliverable_patch
            .map(|r| r.width.saturating_sub(2))
            .unwrap_or(40)
            .max(1);
        self.deliverable.scroll_patch_x(delta, vw);
        self.deliverable.focus = DeliverableFocus::Patch;
        self.dirty = true;
    }

    fn sync_deliverable_selection(&mut self) {
        let proving = DeliverableState::proving_runs(&self.ledger);
        let n = proving.len();
        let Some(row) = self.deliverable.current_row(n) else {
            return;
        };
        let repo = self.cfg.repo.clone();
        let pal = highlight_palette(&self.target_theme());
        match row {
            TreeRow::Run(i) => {
                if self.deliverable.expand_run != i
                    || matches!(
                        self.deliverable.commits,
                        LoadState::Idle | LoadState::Err(_)
                    )
                {
                    self.deliverable.select_run(i, &proving, repo, pal);
                }
            }
            TreeRow::Commit(i) => {
                if self.deliverable.selected_commit != Some(i)
                    || matches!(self.deliverable.files, LoadState::Idle | LoadState::Err(_))
                {
                    self.deliverable.select_commit(i, &proving, repo, pal);
                }
            }
            TreeRow::File(i) => {
                if self.deliverable.selected_file != Some(i)
                    || matches!(self.deliverable.patch, LoadState::Idle | LoadState::Err(_))
                {
                    self.deliverable.select_file(i, repo, pal);
                }
            }
        }
    }

    /// Handle a mouse reframe. Escape-hatch chips (stop/resume/quit) are not pacing.
    fn handle_mouse(&mut self, mouse: MouseEvent) -> MouseOutcome {
        let col = mouse.column;
        let row = mouse.row;
        let contains = |r: Rect| {
            col >= r.x
                && col < r.x.saturating_add(r.width)
                && row >= r.y
                && row < r.y.saturating_add(r.height)
        };

        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if self.splash.is_some() {
                    self.end_splash();
                    return MouseOutcome::Consumed;
                }
                if self.quit_confirm {
                    if let Some(q) = self.hits.quit {
                        if contains(q) {
                            let mid = q.x.saturating_add(q.width / 2);
                            if col < mid {
                                return MouseOutcome::Quit;
                            }
                            self.quit_confirm = false;
                            self.dirty = true;
                            return MouseOutcome::Consumed;
                        }
                    }
                    return MouseOutcome::Consumed;
                }
                if contains(self.hits.header) {
                    self.switch_theme();
                    return MouseOutcome::Consumed;
                }
                if contains(self.hits.footer_w) {
                    self.cycle_view();
                    return MouseOutcome::Consumed;
                }
                if contains(self.hits.footer_t) {
                    self.switch_theme();
                    return MouseOutcome::Consumed;
                }
                if contains(self.hits.footer_prepare) {
                    return MouseOutcome::Prepare;
                }
                if contains(self.hits.footer_quit) {
                    self.quit_confirm = true;
                    self.dirty = true;
                    return MouseOutcome::Consumed;
                }
                if let Some(a) = self.hits.footer_action {
                    if contains(a) {
                        return match self.drive {
                            DriveUi::Live => MouseOutcome::Abort,
                            DriveUi::Stopped => MouseOutcome::Resume,
                            DriveUi::Halted | DriveUi::Complete => MouseOutcome::Consumed,
                        };
                    }
                }
                if let Some(roster) = self.hits.swarm_roster {
                    if contains(roster) {
                        let inner_y = row.saturating_sub(roster.y).saturating_sub(1);
                        let inner_h = roster.height.saturating_sub(2);
                        if inner_y < inner_h {
                            let idx =
                                usize::from(inner_y.saturating_add(self.hits.swarm_roster_scroll));
                            let id = self
                                .swarm
                                .as_ref()
                                .and_then(|s| s.rows.get(idx))
                                .map(|r| r.id.clone());
                            if let Some(id) = id {
                                self.focus_worker(&id);
                            }
                        }
                        return MouseOutcome::Consumed;
                    }
                }
                if let Some(list) = self.hits.phases {
                    if contains(list) {
                        let idx = usize::from(row - list.y) + self.hits.phases_offset;
                        self.focus_phase_at(idx);
                        return MouseOutcome::Consumed;
                    }
                }
                if let Some(tree) = self.hits.deliverable_tree {
                    if contains(tree) {
                        let local_y = row.saturating_sub(tree.y);
                        let idx =
                            usize::from(local_y.saturating_add(self.hits.deliverable_tree_scroll));
                        if idx < usize::from(self.hits.deliverable_tree_rows) {
                            self.deliverable_click_row(idx);
                        } else {
                            self.deliverable.focus = DeliverableFocus::Tree;
                            self.dirty = true;
                        }
                        return MouseOutcome::Consumed;
                    }
                }
                if self.hits.deliverable_patch.is_some_and(contains) {
                    self.deliverable.focus = DeliverableFocus::Patch;
                    self.dirty = true;
                    return MouseOutcome::Consumed;
                }
                MouseOutcome::Consumed
            }
            MouseEventKind::ScrollUp => {
                if self.hits.swarm_roster.is_some_and(contains) {
                    if mouse.modifiers.contains(KeyModifiers::SHIFT) {
                        self.scroll_roster_x(-4);
                    } else {
                        self.scroll_roster(-3);
                    }
                } else if self.hits.stream.is_some_and(contains) {
                    if mouse.modifiers.contains(KeyModifiers::SHIFT) {
                        self.scroll_stream_x(-4);
                    } else {
                        self.scroll_stream(-3);
                    }
                } else if self.hits.detail.is_some_and(contains) {
                    self.scroll_detail(-3);
                } else if self.hits.deliverable_patch.is_some_and(contains)
                    || (self.view == View::Deliverable
                        && self.deliverable.focus == DeliverableFocus::Patch
                        && !self.hits.deliverable_tree.is_some_and(contains))
                {
                    if mouse.modifiers.contains(KeyModifiers::SHIFT) {
                        self.deliverable_scroll_patch_x(-4);
                    } else {
                        self.deliverable_scroll_patch(-3);
                    }
                } else if self.hits.deliverable_tree.is_some_and(contains)
                    || (self.view == View::Deliverable
                        && self.deliverable.focus == DeliverableFocus::Tree)
                {
                    self.deliverable_move(-1);
                }
                MouseOutcome::Consumed
            }
            MouseEventKind::ScrollDown => {
                if self.hits.swarm_roster.is_some_and(contains) {
                    if mouse.modifiers.contains(KeyModifiers::SHIFT) {
                        self.scroll_roster_x(4);
                    } else {
                        self.scroll_roster(3);
                    }
                } else if self.hits.stream.is_some_and(contains) {
                    if mouse.modifiers.contains(KeyModifiers::SHIFT) {
                        self.scroll_stream_x(4);
                    } else {
                        self.scroll_stream(3);
                    }
                } else if self.hits.detail.is_some_and(contains) {
                    self.scroll_detail(3);
                } else if self.hits.deliverable_patch.is_some_and(contains)
                    || (self.view == View::Deliverable
                        && self.deliverable.focus == DeliverableFocus::Patch
                        && !self.hits.deliverable_tree.is_some_and(contains))
                {
                    if mouse.modifiers.contains(KeyModifiers::SHIFT) {
                        self.deliverable_scroll_patch_x(4);
                    } else {
                        self.deliverable_scroll_patch(3);
                    }
                } else if self.hits.deliverable_tree.is_some_and(contains)
                    || (self.view == View::Deliverable
                        && self.deliverable.focus == DeliverableFocus::Tree)
                {
                    self.deliverable_move(1);
                }
                MouseOutcome::Consumed
            }
            MouseEventKind::ScrollLeft => {
                if self.hits.swarm_roster.is_some_and(contains) {
                    self.scroll_roster_x(-4);
                } else if self.hits.stream.is_some_and(contains) {
                    self.scroll_stream_x(-4);
                } else if self.view == View::Deliverable
                    && (self.hits.deliverable_patch.is_some_and(contains)
                        || self.deliverable.focus == DeliverableFocus::Patch)
                {
                    self.deliverable_scroll_patch_x(-4);
                }
                MouseOutcome::Consumed
            }
            MouseEventKind::ScrollRight => {
                if self.hits.swarm_roster.is_some_and(contains) {
                    self.scroll_roster_x(4);
                } else if self.hits.stream.is_some_and(contains) {
                    self.scroll_stream_x(4);
                } else if self.view == View::Deliverable
                    && (self.hits.deliverable_patch.is_some_and(contains)
                        || self.deliverable.focus == DeliverableFocus::Patch)
                {
                    self.deliverable_scroll_patch_x(4);
                }
                MouseOutcome::Consumed
            }
            _ => MouseOutcome::None,
        }
    }

    fn apply_event(&mut self, ev: SupervisorEvent) {
        // Coalesce streamed text and reasoning into flowing lines. Agent text and
        // thoughts are separate streams: starting one flushes the other, and any
        // non-streaming event flushes both, so arrival order is preserved.
        match &ev {
            SupervisorEvent::Progress {
                worker,
                event: ProgressEvent::AgentText(_),
            } => {
                if let Some(id) = worker {
                    self.flush_worker_thought(id);
                } else {
                    self.flush_thought();
                }
            }
            SupervisorEvent::Progress {
                worker,
                event: ProgressEvent::Thought(_),
            } => {
                if let Some(id) = worker {
                    self.flush_worker_cur(id);
                } else {
                    self.flush_cur();
                }
            }
            // Usage and the declared context window are side-band telemetry — they
            // drive the gauge and must neither flush nor appear in the streams.
            SupervisorEvent::Progress {
                event: ProgressEvent::Usage { .. } | ProgressEvent::ContextWindow { .. },
                ..
            } => {}
            SupervisorEvent::Progress {
                worker: Some(id), ..
            } => {
                self.flush_worker_cur(id);
                self.flush_worker_thought(id);
            }
            _ => {
                self.flush_cur();
                self.flush_thought();
                self.flush_all_roster_partials();
            }
        }
        match ev {
            SupervisorEvent::Log(m) => {
                if m.contains("gate: running sensors") || m.contains("waiting on sensors") {
                    self.set_wait(WaitKind::Sensors);
                }
                self.push(Entry::Driver(m));
            }
            SupervisorEvent::PhaseStarted { id, title } => {
                self.live_sessions.clear();
                self.running = Some(id.clone());
                self.drive = DriveUi::Live;
                self.status = format!("running {id}");
                self.set_wait(WaitKind::Agent);
                self.note_progress();
                if self.focus_pin.as_deref() == Some(id.as_str()) {
                    self.focus_pin = None;
                }
                self.cur_phase = Some(id.clone());
                self.cur_act = None;
                self.cur_iter = None;
                self.refresh_phases();
                self.rail_reset();
                // Fresh ACP session per phase: clear live occupancy so P0's fill
                // does not masquerade as P1. Keep a known window size as declared
                // so agents that only emit usage_update at end-of-turn (OpenCode)
                // can show "no live usage · — / N" instead of "awaiting usage".
                let known = if self.ctx_size > 0 {
                    self.ctx_size
                } else {
                    self.ctx_declared
                };
                self.ctx_used = 0;
                self.ctx_size = 0;
                self.ctx_seen = false;
                self.ctx_shown = 0.0;
                self.ctx_declared = known;
                // Phase-scoped agent stream — prior phase chatter leaves RAM (ADR-0025).
                self.swarm = None;
                self.stream_worker = None;
                self.clear_agent_stream();
                self.push(Entry::Phase { id, title });
            }
            SupervisorEvent::ActStarted { act } => {
                self.cur_recovery = None;
                self.live_sessions.clear();
                self.refresh_phases();
                self.cur_act = Some(act);
                self.cur_iter = None;
                self.set_wait(WaitKind::Agent);
                self.note_progress();
                match act {
                    Act::Plan => {
                        self.active_agent = Some(self.role_agent(RoleKind::Plan));
                        self.rail_advance(PhaseRailStation::Plan);
                    }
                    Act::Build => {
                        self.active_agent = Some(self.role_agent(RoleKind::Coder));
                        // Plan is done; IterationStarted lights coder, or waits
                        // for SplitStarted when this phase fans out.
                        if self.rail_current == Some(PhaseRailStation::Plan) {
                            self.rail_set(PhaseRailStation::Plan, PhaseRailMark::Done);
                            self.rail_current = None;
                        } else {
                            self.rail_set(PhaseRailStation::Plan, PhaseRailMark::Done);
                        }
                    }
                    Act::Seal => {
                        self.active_agent = Some(self.role_agent(RoleKind::Seal));
                        self.rail_advance(PhaseRailStation::Seal);
                    }
                }
                self.push(Entry::Act(act));
            }
            SupervisorEvent::IterationStarted { n, max } => {
                self.cur_iter = Some((n, max));
                self.active_agent = Some(self.role_agent(RoleKind::Coder));
                // After the implement turn, sensors run next — mark wait before results arrive.
                self.set_wait(WaitKind::Sensors);
                self.note_progress();
                if self.swarm_rail() {
                    self.rail_replay_swarm_build();
                } else {
                    self.rail_replay_build();
                }
                self.push(Entry::Iter { n, max });
            }
            SupervisorEvent::SplitStarted { kind } => {
                self.set_wait(WaitKind::Agent);
                self.note_progress();
                self.active_agent = Some(self.role_agent(RoleKind::Plan));
                match kind {
                    SwarmKind::Implement => self.rail_advance(PhaseRailStation::Split),
                    SwarmKind::Judge => self.rail_advance(PhaseRailStation::JudgeSplit),
                }
            }
            SupervisorEvent::WorkersStarted { kind, items } => {
                self.set_wait(WaitKind::Agent);
                self.note_progress();
                match kind {
                    SwarmKind::Implement => {
                        self.active_agent = Some(self.role_agent(RoleKind::Coder));
                        self.rail_advance(PhaseRailStation::Workers);
                    }
                    SwarmKind::Judge => {
                        self.active_agent = Some(self.role_agent(RoleKind::Judge));
                        self.rail_advance(PhaseRailStation::JudgeWorkers);
                    }
                }
                self.open_roster(kind, items);
            }
            SupervisorEvent::WorkersEnded { kind: _ } => {
                self.lift_roster();
            }
            SupervisorEvent::MergeStarted { kind } => {
                self.set_wait(WaitKind::Agent);
                self.note_progress();
                match kind {
                    SwarmKind::Implement => {
                        self.active_agent = Some(self.role_agent(RoleKind::Coder));
                        self.rail_advance(PhaseRailStation::Merge);
                    }
                    SwarmKind::Judge => {
                        self.active_agent = Some(self.role_agent(RoleKind::Judge));
                        self.rail_advance(PhaseRailStation::JudgeMerge);
                    }
                }
            }
            SupervisorEvent::CoderStarted => {
                self.live_sessions.clear();
                self.set_wait(WaitKind::Agent);
                self.note_progress();
                self.active_agent = Some(self.role_agent(RoleKind::Coder));
                self.rail_advance(PhaseRailStation::Coder);
            }
            SupervisorEvent::SensorResult { name, passed } => {
                self.set_wait(WaitKind::Sensors);
                self.note_progress();
                // Advance implement→sensors if SessionRecorded hasn't yet (race with sensor loop).
                let sensors_idle = self.rail_get(PhaseRailStation::Sensors) != PhaseRailMark::Done
                    && self.rail_get(PhaseRailStation::Sensors) != PhaseRailMark::Current;
                let implement_ready = matches!(
                    self.rail_get(PhaseRailStation::Coder),
                    PhaseRailMark::Current | PhaseRailMark::Done
                ) || matches!(
                    self.rail_get(PhaseRailStation::Merge),
                    PhaseRailMark::Current | PhaseRailMark::Done
                );
                if self.cur_act == Some(Act::Build) && sensors_idle && implement_ready {
                    self.rail_advance(PhaseRailStation::Sensors);
                }
                self.push(Entry::Sensor { name, passed })
            }
            SupervisorEvent::JudgeStarted => {
                self.live_sessions.clear();
                self.set_wait(WaitKind::Agent);
                self.note_progress();
                self.active_agent = Some(self.role_agent(RoleKind::Judge));
                if self.swarm_rail()
                    && self.rail_get(PhaseRailStation::JudgeSplit) != PhaseRailMark::Upcoming
                {
                    self.rail_set(PhaseRailStation::JudgeSplit, PhaseRailMark::Done);
                    self.rail_set(PhaseRailStation::JudgeWorkers, PhaseRailMark::Skipped);
                    self.rail_set(PhaseRailStation::JudgeMerge, PhaseRailMark::Skipped);
                }
                self.rail_advance(PhaseRailStation::Judge);
            }
            SupervisorEvent::JudgeSkipped => {
                self.set_wait(WaitKind::Agent);
                self.note_progress();
                self.rail_skip_judge();
            }
            SupervisorEvent::JudgeReviewed { blocking, nits } => {
                self.set_wait(WaitKind::Agent);
                self.note_progress();
                if self.rail_current == Some(PhaseRailStation::JudgeMerge)
                    || self.rail_get(PhaseRailStation::JudgeMerge) == PhaseRailMark::Current
                {
                    self.rail_set(PhaseRailStation::JudgeMerge, PhaseRailMark::Done);
                    self.rail_set(PhaseRailStation::Judge, PhaseRailMark::Done);
                    self.rail_current = None;
                } else if self.rail_current == Some(PhaseRailStation::Judge) {
                    self.rail_set(PhaseRailStation::Judge, PhaseRailMark::Done);
                    self.rail_current = None;
                } else {
                    self.rail_set(PhaseRailStation::Judge, PhaseRailMark::Done);
                }
                self.push(Entry::Judge { blocking, nits })
            }
            SupervisorEvent::GateStarted => {
                self.refresh_phases();
                self.set_wait(WaitKind::Sensors);
                self.note_progress();
                self.rail_advance(PhaseRailStation::Gate);
            }
            // A turn finished and was recorded — append it so the sessions view shows
            // it live, grouped under its phase. Already persisted by the emitter.
            SupervisorEvent::SessionRecorded(rec) => {
                if rec.act == Some(Act::Build)
                    && matches!(rec.role.as_deref(), Some("coder") | Some("merge"))
                {
                    self.rail_advance(PhaseRailStation::Sensors);
                }
                if let Some(id) = rec.work_item.clone() {
                    self.mark_worker_done(&id, rec.is_error);
                }
                self.active_agent = Some(rec.agent.clone());
                self.push_session(rec);
            }
            SupervisorEvent::Progress { worker, event: p } => {
                // Usage / ContextWindow are side-band gauge telemetry — they must not
                // reset the quiet-FPS timer, or periodic usage_update heartbeats keep
                // the cockpit at full streaming FPS forever (ADR-0034).
                let side_band = matches!(
                    &p,
                    ProgressEvent::Usage { .. } | ProgressEvent::ContextWindow { .. }
                );
                if !side_band {
                    self.set_wait(WaitKind::Agent);
                    self.note_progress();
                    match &p {
                        ProgressEvent::SessionOpened { .. } => {
                            self.status = "session connected · awaiting response".into()
                        }
                        ProgressEvent::AgentText(_) => {
                            self.status = "receiving agent output".into()
                        }
                        ProgressEvent::Thought(_) => self.status = "receiving reasoning".into(),
                        ProgressEvent::ToolCall { name, .. } => {
                            self.status = format!("latest tool · {name}")
                        }
                        ProgressEvent::FileEdit { path } => {
                            self.status = format!("file updated · {path}")
                        }
                        _ => {}
                    }
                    if let Some(id) = worker.as_deref() {
                        self.touch_row_emit(id);
                    }
                }
                self.stream_worker = worker.clone();
                match p {
                    ProgressEvent::SessionOpened {
                        agent,
                        session_id,
                        resumed,
                    } => {
                        self.open_session(worker.clone(), agent, session_id, resumed);
                    }
                    ProgressEvent::AgentText(t) => {
                        if let Some(id) = worker.as_deref() {
                            self.accumulate_worker(id, &t);
                        } else {
                            self.accumulate(&t);
                        }
                    }
                    ProgressEvent::Thought(t) => {
                        if let Some(id) = worker.as_deref() {
                            self.accumulate_worker_thought(id, &t);
                        } else {
                            self.accumulate_thought(&t);
                        }
                    }
                    ProgressEvent::ToolCall { name, detail } => {
                        let text = if detail.is_empty() {
                            name
                        } else {
                            format!("{name} · {detail}")
                        };
                        if let Some(id) = worker.as_deref() {
                            self.set_row_last_line(id, &text);
                        }
                        self.push(Entry::Tool(text));
                    }
                    ProgressEvent::FileEdit { path } => {
                        if let Some(id) = worker.as_deref() {
                            self.set_row_last_line(id, &path);
                        }
                        self.push(Entry::File(path));
                    }
                    ProgressEvent::Model(m) => {
                        if let Some(id) = worker.as_deref() {
                            self.store_row_model(id, &m);
                        } else if !self.live_sessions.contains_key(&None)
                            && self.ctx_model.as_deref() != Some(m.as_str())
                        {
                            // A model switch (e.g. opus coder → sonnet judge) starts a
                            // fresh context window: reset the gauge so the change reads.
                            self.ctx_used = 0;
                            self.ctx_size = 0;
                            self.ctx_declared = 0;
                            self.ctx_seen = false;
                            self.ctx_shown = 0.0;
                            self.ctx_model = Some(m.clone());
                        }
                        if worker.is_none() {
                            self.ctx_model = Some(m.clone());
                            self.model = Some(m.clone());
                        }
                        self.push(Entry::Model(m));
                    }
                    ProgressEvent::Usage { used, size } => {
                        if let Some(key) = self.live_sessions.get(&worker).cloned() {
                            self.cache_context(key, Some(used), Some(size));
                        }
                        if let Some(id) = worker.as_deref() {
                            self.store_row_usage(id, used, size);
                        } else {
                            self.ctx_used = used;
                            self.ctx_size = size;
                            self.ctx_seen = true;
                            self.sync_ctx_shown();
                        }
                    }
                    ProgressEvent::ContextWindow { size } => {
                        if let Some(key) = self.live_sessions.get(&worker).cloned() {
                            self.cache_context(key, None, Some(size));
                        }
                        if let Some(id) = worker.as_deref() {
                            self.store_row_window(id, size);
                        } else {
                            self.ctx_declared = size;
                        }
                    }
                    ProgressEvent::Notice(n) => {
                        if let Some(id) = worker.as_deref() {
                            self.set_row_last_line(id, &n);
                        }
                        self.push(Entry::Notice(n));
                    }
                    ProgressEvent::TurnRestarted => {
                        self.live_sessions.remove(&worker);
                        self.ctx_used = 0;
                        self.ctx_seen = false;
                        self.push(Entry::Notice(
                            "replacing session; discarding partial output".into(),
                        ));
                    }
                    ProgressEvent::Raw(r) => {
                        let r: String = r.chars().take(200).collect();
                        if let Some(id) = worker.as_deref() {
                            self.set_row_last_line(id, &r);
                        }
                        self.push(Entry::Raw(r));
                    }
                }
                self.stream_worker = None;
            }
            SupervisorEvent::PhaseVerified {
                id,
                gate_passed,
                advanced,
                commit_made,
                cost_usd,
                tokens,
            } => {
                self.running = None;
                self.cur_act = None;
                self.cur_iter = None;
                self.rail_mute();
                self.total_cost += cost_usd.unwrap_or(0.0);
                self.total_tokens += tokens.unwrap_or(0);
                self.refresh_phases();
                self.refresh_ledger();
                self.push(Entry::Verified {
                    id,
                    gate: gate_passed,
                    advanced,
                    commit: commit_made,
                });
            }
            SupervisorEvent::Recovering { phase, mode } => {
                self.cur_recovery = Some(mode);
                self.live_sessions.clear();
                // Defined in P2, emitted in P3/P5. Minimal render for now — a driver
                // line; the attributed last-look rendering is P3's "surface it" work.
                self.refresh_phases();
                self.rail_mute();
                self.active_agent = Some(match mode {
                    RecoveryMode::Repair => self.role_agent(RoleKind::Repair),
                    RecoveryMode::Fix => self.role_agent(RoleKind::Fix),
                    RecoveryMode::Diagnose | RecoveryMode::Triage => {
                        self.role_agent(RoleKind::Triage)
                    }
                });
                self.push(Entry::Driver(format!(
                    "↻ recovering {phase} — {} mode",
                    mode.as_str()
                )));
            }
            SupervisorEvent::Stopped(r) => {
                self.refresh_phases();
                self.running = None;
                self.wait_kind = WaitKind::None;
                self.rail_mute();
                self.drive = DriveUi::Stopped;
                self.status = format!("STOPPED — {r}");
                self.push(Entry::Halt(r));
            }
            SupervisorEvent::Halted(r) => {
                self.refresh_phases();
                self.running = None;
                self.wait_kind = WaitKind::None;
                self.rail_mute();
                self.drive = DriveUi::Halted;
                // Prefer the start of the reason (phase + sensor id) — the header is
                // narrow; the full string stays in the stream Halt entry.
                self.status = format!("HALT — {r}");
                self.push(Entry::Halt(r));
            }
            SupervisorEvent::Completed => {
                self.refresh_phases();
                self.running = None;
                self.wait_kind = WaitKind::None;
                self.rail_mute();
                self.done = true;
                self.drive = DriveUi::Complete;
                self.status = "complete — no runnable phases".into();
                self.push(Entry::System("complete — all phases [done]".to_string()));
            }
        }
        self.dirty = true;
    }
}

/// The rail colour for a line, by the act it belongs to.
fn act_color(th: &Theme, a: Option<Act>) -> Color {
    match a {
        None => th.turn,
        Some(Act::Plan) => th.plan,
        Some(Act::Build) => th.build,
        Some(Act::Seal) => th.seal,
    }
}

/// Per-character RGB-interpolated spans — the "degrade" used for the wordmark.
/// Prefer [`wordmark_spans`] for the fixed " yokai" / splash strings so we don't
/// reallocate per frame.
fn gradient_spans(
    text: &str,
    a: (u8, u8, u8),
    b: (u8, u8, u8),
    modifier: Modifier,
) -> Vec<Span<'static>> {
    let count = text.chars().count();
    let last = count.saturating_sub(1).max(1) as f32;
    text.chars()
        .enumerate()
        .map(|(i, ch)| {
            let t = i as f32 / last;
            let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
            let c = Color::Rgb(lerp(a.0, b.0), lerp(a.1, b.1), lerp(a.2, b.2));
            Span::styled(
                ch.to_string(),
                Style::default().fg(c).add_modifier(modifier),
            )
        })
        .collect()
}

/// Wordmark spans for the active theme gradient — rebuilt only when grad endpoints change.
fn wordmark_spans(th: &Theme, text: &str) -> Vec<Span<'static>> {
    if th.is_terminal() {
        return vec![Span::styled(text.to_string(), bold(th.turn))];
    }
    gradient_spans(text, th.grad_a, th.grad_b, Modifier::BOLD)
}

fn fg(c: Color) -> Style {
    Style::default().fg(c)
}
fn bold(c: Color) -> Style {
    Style::default().fg(c).add_modifier(Modifier::BOLD)
}

/// Full-row selection chrome: heat-tinted background + bold foreground.
/// `terminal` uses reverse video so we don't invent a gray wash.
pub fn selected_row_style(th: &Theme, fg_color: Color) -> Style {
    if th.is_terminal() {
        Style::default()
            .fg(fg_color)
            .add_modifier(Modifier::BOLD | Modifier::REVERSED)
    } else {
        Style::default()
            .fg(fg_color)
            .bg(th.select)
            .add_modifier(Modifier::BOLD)
    }
}

/// Footer / action chip: branded wash on hours, reverse video on `terminal`.
pub fn chip_style(th: &Theme, fg: Color) -> Style {
    if th.is_terminal() {
        bold(fg).add_modifier(Modifier::REVERSED)
    } else {
        bold(fg).bg(th.select)
    }
}

/// Header chip for where the supervisor is running (host vs sandbox instance).
fn execution_locus_label(inner: bool, backend: SandboxBackend, sandbox_name: &str) -> String {
    if !inner {
        return "host".into();
    }
    let tag = match backend {
        SandboxBackend::Docker => "sbx",
        SandboxBackend::Apple => "apple",
    };
    format!("▣ {tag} {sandbox_name}")
}

/// Soft add/del washes for quiet pretty diffs (hour-tinted charcoal / stone).
fn highlight_add_del_bg(th: &Theme) -> (Color, Color) {
    match th.name {
        "terminal" => (Color::Reset, Color::Reset),
        "hiru" => (Color::Rgb(220, 236, 228), Color::Rgb(240, 220, 220)),
        _ => (Color::Rgb(30, 48, 40), Color::Rgb(52, 32, 40)), // yoru
    }
}

fn truncate_last_line(s: &str) -> String {
    const CAP: usize = 48;
    let one = s.lines().next().unwrap_or(s).trim();
    let chars: Vec<char> = one.chars().collect();
    if chars.len() <= CAP {
        one.to_string()
    } else {
        let mut out: String = chars[..CAP.saturating_sub(1)].iter().collect();
        out.push('…');
        out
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

/// Context fill ratios where the gauge turns watchful (amber) and urgent (red).
const CTX_WARN: f64 = 0.70;
const CTX_ALERT: f64 = 0.85;

/// Context fill ratio, clamped to `0..=1` (LineGauge panics outside it). `0` when no
/// window size is known yet.
fn ctx_ratio(used: u64, size: u64) -> f64 {
    if size == 0 {
        0.0
    } else {
        (used as f64 / size as f64).clamp(0.0, 1.0)
    }
}

/// The "fuller is hotter" degrade: green → amber → red across the fill ratio (using
/// the active theme's gauge stops), so the bar's colour alone reads how close the
/// window is to full.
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

/// Pad a label out to `width` with a box-drawing rule, returned as a styled span.
fn rule_to(width: usize, used: usize, color: Color) -> Span<'static> {
    let n = width.saturating_sub(used);
    Span::styled("─".repeat(n), fg(color))
}

/// Render one entry to a styled line, given the theme and the act context for its rail.
fn entry_line(th: &Theme, e: &Entry, act: Option<Act>) -> Line<'static> {
    let rail = act_color(th, act);
    // The rail: a thin coloured bar + space, tying the line to its act column.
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
            Span::styled("⚙ ", bold(th.tool)),
            Span::styled(t.clone(), fg(th.tool)),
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
        Entry::Raw(r) => bar(vec![Span::styled(format!("? {r}"), fg(th.driver))]),
        Entry::Driver(m) => bar(vec![
            Span::styled("· ", fg(th.driver)),
            Span::styled(m.clone(), fg(th.driver)),
        ]),
        Entry::Sensor { name, passed } => {
            let c = if *passed { th.pass } else { th.fail };
            bar(vec![
                Span::styled(if *passed { "✓ " } else { "✗ " }, bold(c)),
                Span::styled(format!("sensor {name}"), fg(c)),
                Span::styled(
                    if *passed { "  green" } else { "  red" },
                    fg(c).add_modifier(Modifier::BOLD),
                ),
            ])
        }
        Entry::Judge { blocking, nits } => {
            let c = if *blocking > 0 { th.fail } else { th.judge };
            bar(vec![
                Span::styled("⚖ ", bold(th.judge)),
                Span::styled(
                    format!("judge — {blocking} blocking · {nits} nit(s)"),
                    fg(c),
                ),
            ])
        }
        Entry::Verified {
            id,
            gate,
            advanced,
            commit,
        } => {
            let ok = *gate && *advanced && *commit;
            let c = if ok { th.done } else { th.halt };
            Line::from(vec![
                Span::styled(if ok { "✔ " } else { "✗ " }, bold(c)),
                Span::styled(format!("{id} verified"), bold(c)),
                Span::styled(
                    format!(
                        "  ·  gate {}  ·  advanced {}  ·  commit {}",
                        if *gate { "green" } else { "red" },
                        if *advanced { "yes" } else { "no" },
                        if *commit { "yes" } else { "no" },
                    ),
                    fg(th.mute),
                ),
            ])
        }
        Entry::Halt(r) => Line::from(vec![
            Span::styled("⚠ ", bold(th.halt)),
            Span::styled(r.clone(), fg(th.halt)),
        ]),
        Entry::System(m) => Line::from(vec![
            Span::styled("✓ ", bold(th.done)),
            Span::styled(m.clone(), bold(th.done)),
        ]),
        // Banners are handled in `build_stream` (they need blank-line spacing and
        // reset the rail context); never reached here.
        Entry::Phase { .. } | Entry::Act(_) | Entry::Iter { .. } => Line::from(""),
    }
}

/// A phase banner: a heavy left mark, the id + title, then a rule to the edge.
fn phase_banner(th: &Theme, id: &str, title: &str, width: usize) -> Line<'static> {
    let used = 2 + id.len() + 3 + title.len() + 1;
    Line::from(vec![
        Span::styled("▌ ", bold(th.turn)),
        Span::styled(id.to_string(), bold(th.turn)),
        Span::styled(" · ", fg(th.rule)),
        Span::styled(title.to_string(), bold(th.agent)),
        Span::raw(" "),
        rule_to(width, used, th.rule),
    ])
}

/// An act banner: a reversed-video pill in the act colour (with legible ink chosen for
/// the pill's luminance), then a tinted rule.
fn act_banner(th: &Theme, act: Act, width: usize) -> Line<'static> {
    let c = act_color(th, Some(act));
    let label = format!(" {} ", act.label());
    let used = 2 + label.len() + 1;
    let pill = if th.is_terminal() {
        Style::default()
            .fg(c)
            .add_modifier(Modifier::BOLD | Modifier::REVERSED)
    } else {
        Style::default()
            .fg(readable_ink(c))
            .bg(c)
            .add_modifier(Modifier::BOLD)
    };
    Line::from(vec![
        Span::raw("  "),
        Span::styled(label, pill),
        Span::raw(" "),
        rule_to(width, used, c),
    ])
}

/// Format the Build iteration cap for banners (`3` or `∞`).
fn fmt_iter_max(max: Option<u32>) -> String {
    max.map(|m| m.to_string()).unwrap_or_else(|| "∞".into())
}

/// An iteration sub-banner inside the Build act.
fn iter_banner(
    th: &Theme,
    n: u32,
    max: Option<u32>,
    act: Option<Act>,
    width: usize,
) -> Line<'static> {
    let c = act_color(th, act);
    let cap = fmt_iter_max(max);
    let label = format!("◦ iteration {n}/{cap} ");
    let used = 4 + label.len();
    Line::from(vec![
        Span::raw("    "),
        Span::styled(label, fg(c).add_modifier(Modifier::ITALIC)),
        rule_to(width, used, th.rule),
    ])
}

/// Line count for scroll-key handling — uses the cached stream when available.
fn stream_line_count(s: &UiState) -> usize {
    if let Some((_, _, ref lines)) = s.stream_cache {
        return lines.len();
    }
    // Before the first draw: one logical line per entry (banners don't wrap).
    s.log.len()
}

fn stream_content_width(s: &UiState) -> usize {
    s.stream_cache
        .as_ref()
        .map(|(_, _, lines)| crate::highlight::max_line_width(lines))
        .unwrap_or(0)
}

fn stream_max_scroll_x(s: &UiState) -> u16 {
    stream_content_width(s).saturating_sub(s.stream_viewport_w.max(1) as usize) as u16
}

/// Clone only the rows that can appear in the viewport (+1 pad).
fn visible_window(lines: &[Line<'static>], scroll: u16, viewport_h: u16) -> Vec<Line<'static>> {
    if lines.is_empty() {
        return Vec::new();
    }
    let start = (scroll as usize).min(lines.len().saturating_sub(1));
    let end = (start + viewport_h as usize + 1).min(lines.len());
    lines[start..end].to_vec()
}

/// Ensure the stream cache matches `theme` + `width`, rebuilding when dirty.
fn ensure_stream_cache(th: &Theme, s: &mut UiState, width: usize) {
    let theme_key = s.theme_idx;
    let rebuild = s.stream_dirty
        || s.stream_cache
            .as_ref()
            .is_none_or(|(t, w, _)| *t != theme_key || *w != width);
    if rebuild {
        let lines = Arc::new(build_stream(th, s, width));
        s.stream_cache = Some((theme_key, width, lines));
        s.stream_dirty = false;
    }
}

/// Build the full set of stream lines, folding the rail/act context as we go and
/// expanding banners with a blank line of separation above them.
fn build_stream(th: &Theme, s: &UiState, width: usize) -> Vec<Line<'static>> {
    let mut out: Vec<Line> = Vec::new();
    let mut act: Option<Act> = None;
    let focus = s.focused_id().map(str::to_string);
    for item in &s.log {
        if let Some(focus) = focus.as_deref() {
            match item.worker.as_deref() {
                Some(w) if w == focus => {}
                _ => continue,
            }
        } else if item.worker.is_some() {
            continue;
        }
        match &item.entry {
            Entry::Phase { id, title } => {
                if !out.is_empty() {
                    out.push(Line::from(""));
                }
                act = None;
                out.push(phase_banner(th, id, title, width));
            }
            Entry::Act(a) => {
                if !out.is_empty() {
                    out.push(Line::from(""));
                }
                act = Some(*a);
                out.push(act_banner(th, *a, width));
            }
            Entry::Iter { n, max } => out.push(iter_banner(th, *n, *max, act, width)),
            other => out.push(entry_line(th, other, act)),
        }
    }
    out
}

/// The agent pane's border title — the live attribution context.
fn stream_title(th: &Theme, s: &UiState) -> Line<'static> {
    let mut spans = vec![Span::styled(" agent ", bold(th.agent))];
    if let Some(p) = &s.cur_phase {
        spans.push(Span::styled(format!("· {p} "), fg(th.turn)));
    }
    if let Some(a) = s.cur_act {
        let c = act_color(th, Some(a));
        spans.push(Span::styled(format!("· {} ", a.label()), bold(c)));
        if a == Act::Build {
            if let Some((n, m)) = s.cur_iter {
                spans.push(Span::styled(
                    format!("· iter {n}/{} ", fmt_iter_max(m)),
                    fg(c),
                ));
            }
        }
    }
    if let Some(id) = s.focused_id() {
        spans.push(Span::styled(format!("· {id} "), fg(th.tool)));
    }
    Line::from(spans)
}

/// Worklog status tags for the phases list (not rail stations).
fn status_label(p: &Phase) -> String {
    let mut s = String::new();
    if p.gated {
        s.push_str("[gated] ");
    }
    s.push_str(p.strategy.tag());
    s.push(' ');
    s.push_str(p.tier.tag());
    s.push(' ');
    s.push_str(p.status.tag());
    s
}

/// One ledger row as styled spans: outcome mark · phase · model · cost · tokens.
fn ledger_line(th: &Theme, r: &RunRecord) -> Line<'static> {
    let ok = r.advanced && r.commit_made && r.gate_passed;
    let (mark, mc) = if ok {
        ("✔", th.done)
    } else {
        ("✗", th.fail)
    };
    let cost = r
        .cost_usd
        .map(|c| format!("${c:.4}"))
        .unwrap_or_else(|| "—".into());
    let toks = r.tokens.map(fmt_tokens).unwrap_or_else(|| "—".into());
    let model = r.model.as_deref().unwrap_or("—").to_string();
    Line::from(vec![
        Span::styled(format!("{mark} "), bold(mc)),
        Span::styled(format!("{} ", r.phase), fg(th.agent)),
        Span::styled(format!("{model} "), fg(th.mute)),
        Span::styled(format!("{cost} "), fg(th.seal)),
        Span::styled(toks, fg(th.tool)),
    ])
}

/// A compact, display-only model label for the gauge title. Opaque ids can be long
/// (`claude-sonnet-4-6[thinking=true,context=200k,…]`); show the bare name before any
/// `[config]` suffix, then hard-cap with an ellipsis. Cosmetic only — the full id
/// stays opaque everywhere it matters (header, ledger, config, the stream).
fn short_model(m: &str) -> String {
    const CAP: usize = 28;
    let base = m.split('[').next().unwrap_or(m).trim();
    let chars: Vec<char> = base.chars().collect();
    if chars.len() <= CAP {
        base.to_string()
    } else {
        let mut s: String = chars[..CAP.saturating_sub(1)].iter().collect();
        s.push('…');
        s
    }
}

/// Render the live context-window gauge into `area` (the padded interior of the
/// context panel): the eased colour-graded bar, then a right-hand readout. States:
/// - **live** (the agent streams `usage_update`, e.g. claude) — a coloured bar and
///   `pct  used / size` (red past the alert line);
/// - **declared, but no live usage** (`ctx_declared > 0 && !ctx_seen`, e.g. cursor, or
///   OpenCode between end-of-turn reports) — a dim bar and an honest, agent-named note
///   plus the window size, rather than a blank or a fake 0 %;
/// - **phase running, window unknown** — "usage at turn end" (OpenCode before the first
///   `usage_update` of the run);
/// - **idle / nothing yet** — "awaiting usage".
fn render_context(f: &mut Frame, area: Rect, s: &UiState, th: &Theme, label: &str) {
    let shown = s.ctx_shown.clamp(0.0, 1.0);
    let size = s.effective_size();
    let live = ctx_ratio(s.ctx_used, size);

    let (right, rstyle, filled) = if s.ctx_seen && s.ctx_size > 0 {
        let style = if live >= CTX_ALERT {
            bold(th.fail)
        } else {
            fg(th.mute)
        };
        (
            format!(
                " {:>3.0}%   {} / {} ",
                live * 100.0,
                fmt_tokens(s.ctx_used),
                fmt_tokens(s.ctx_size)
            ),
            style,
            fg(ctx_color(th, shown)).add_modifier(Modifier::BOLD),
        )
    } else if s.ctx_declared > 0 {
        // The window size is known but live occupancy has not arrived for this phase:
        // show the window and say so, naming the agent. The fill is unknown, so the
        // bar stays dim.
        (
            format!(
                " {} sends no live usage   — / {} ",
                s.cfg.agent,
                fmt_tokens(s.ctx_declared)
            ),
            fg(th.mute),
            fg(th.rule),
        )
    } else if s.running.is_some() {
        // A phase is in flight but no window size is known yet (typical for OpenCode
        // before the first end-of-turn usage_update). Do not invent a fill %.
        (" usage at turn end ".to_string(), fg(th.mute), fg(th.rule))
    } else {
        (" awaiting usage ".to_string(), fg(th.driver), fg(th.rule))
    };

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Min(10),
            Constraint::Length(right.chars().count() as u16),
        ])
        .split(area);

    f.render_widget(
        LineGauge::default()
            // Compact strips have no border title, so the gauge names itself.
            // A bordered strip already titles the block; an empty label keeps
            // the meter from repeating that word (and from falling back to %).
            .label(label)
            .ratio(shown)
            .filled_style(filled)
            .unfilled_style(fg(th.rule))
            .filled_symbol("━")
            .unfilled_symbol("─"),
        cols[0],
    );
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(right, rstyle))),
        cols[1],
    );
}

/// Paint the cockpit phase rail: `plan → coder → … → gate` (ADR-0037), plus
/// split / workers / merge when the live phase fans out (ADR-0045, ADR-0047).
fn render_phase_rail(f: &mut Frame, area: Rect, s: &UiState, th: &Theme) {
    let muted = s.rail_muted;
    let mut spans: Vec<Span<'static>> = Vec::with_capacity(32);
    for (i, station) in s.stations().iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" → ", fg(th.rule)));
        }
        let mark = s.rail_get(*station);
        let label = {
            let base = if mark == PhaseRailMark::Skipped {
                format!("—{}", station.label())
            } else {
                station.label().to_string()
            };
            if mark == PhaseRailMark::Current {
                if let Some((running, total, kind)) = s.swarm_running_total() {
                    match (station, kind) {
                        (PhaseRailStation::Workers, SwarmKind::Implement)
                        | (PhaseRailStation::JudgeWorkers, SwarmKind::Judge) => {
                            format!("{} {running}/{total}", station.label())
                        }
                        _ => base,
                    }
                } else {
                    base
                }
            } else {
                base
            }
        };
        let style = if muted {
            fg(th.mute)
        } else {
            match mark {
                PhaseRailMark::Current => bold(rail_station_color(th, *station)),
                PhaseRailMark::Done => fg(rail_station_color(th, *station)),
                PhaseRailMark::Skipped => fg(th.mute),
                PhaseRailMark::Upcoming => fg(th.rule),
            }
        };
        spans.push(Span::styled(label, style));
    }
    if !muted {
        if let Some((n, max)) = s.cur_iter {
            if s.cur_act == Some(Act::Build) {
                spans.push(Span::styled("  ", fg(th.mute)));
                spans.push(Span::styled(
                    format!("iter {n}/{}", fmt_iter_max(max)),
                    fg(th.build),
                ));
            }
        }
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

/// How many rows each cockpit strip takes. Short terminals stay flat so the
/// agent stream keeps the space; tall ones add a border around the same strips.
struct Chrome {
    header: u16,
    context: u16,
    rail: u16,
    footer: u16,
    boxed: bool,
}

fn chrome(area: Rect, cockpit: bool) -> Chrome {
    let boxed = area.height >= 36 && area.width >= 72;
    if boxed {
        Chrome {
            header: 3,
            context: 3,
            rail: if cockpit { 3 } else { 0 },
            footer: 3,
            boxed: true,
        }
    } else {
        Chrome {
            header: 1,
            context: 1,
            rail: if cockpit { 1 } else { 0 },
            footer: 1,
            boxed: false,
        }
    }
}

/// Header line: yokai drives, junji owns the method. Borrows the live strings.
/// Phase, status, and agent stay. Host, then model, then cost and tokens drop,
/// then the role words, before those three are clipped.
/// Cost spans are built only once the higher-ranked drops leave room for them.
fn fitted_header<'a>(
    s: &'a UiState,
    th: &Theme,
    wordmark: &[Span<'static>],
    width: u16,
    status_color: Color,
) -> Vec<Span<'a>> {
    let agent = s.active_agent.as_deref().unwrap_or(s.cfg.agent.as_str());
    let model = s.model.as_deref().unwrap_or("—");
    let phase = s.cur_phase.as_deref().unwrap_or("backlog");
    let sep = Span::styled(" · ", fg(th.rule));
    let locus = if crate::sandbox::is_inner() {
        Span::styled(
            execution_locus_label(
                true,
                s.cfg.sandbox.backend,
                &crate::sandbox::resolved_sandbox_name(&s.cfg),
            ),
            bold(th.turn),
        )
    } else {
        Span::styled("host", fg(th.mute))
    };
    // Drop rank: a higher value is omitted first. Zero stays (junji, phase, status, agent).
    const DROP_HOST: u8 = 6;
    const DROP_MODEL: u8 = 5;
    const DROP_COST: u8 = 4;
    const DROP_ROLE: u8 = 3;
    const DROP_WORDMARK: u8 = 1;
    let mut pieces: Vec<(u8, Vec<Span<'a>>)> = vec![
        (DROP_WORDMARK, wordmark.to_vec()),
        (DROP_ROLE, vec![Span::styled(" driver", fg(th.mute))]),
        (0, vec![sep.clone(), Span::styled("junji", bold(th.agent))]),
        (DROP_ROLE, vec![Span::styled(" method", fg(th.mute))]),
        (0, vec![sep.clone(), Span::styled(phase, fg(th.turn))]),
        (DROP_HOST, vec![sep.clone(), locus]),
        (0, vec![sep.clone(), Span::styled(agent, fg(th.turn))]),
        (
            DROP_MODEL,
            vec![sep.clone(), Span::styled(model, fg(th.turn))],
        ),
        (
            0,
            vec![
                sep.clone(),
                Span::styled(s.status.as_str(), chip_style(th, status_color)),
            ],
        ),
    ];
    let budget = width as usize;
    let cost_text =
        if s.total_cost > 0.0 || s.sessions.iter().any(|record| record.cost_usd.is_some()) {
            format!("${:.4}", s.total_cost)
        } else {
            "cost —".into()
        };
    let tok_text = if s.total_tokens > 0 || s.sessions.iter().any(|record| record.tokens.is_some())
    {
        format!("Σ {} tok", fmt_tokens(s.total_tokens))
    } else {
        "tokens —".into()
    };
    let cost_cols =
        Span::raw(" · ").width() * 2 + Span::raw(&cost_text).width() + Span::raw(&tok_text).width();
    // Host and model yield before cost. Build the cost spans only if they survive that.
    while span_cols_pieces(&pieces) + cost_cols > budget {
        if !drop_one_above(&mut pieces, DROP_COST) {
            break;
        }
    }
    if span_cols_pieces(&pieces) + cost_cols <= budget {
        pieces.push((
            DROP_COST,
            vec![
                sep.clone(),
                Span::styled(cost_text, fg(th.seal)),
                sep,
                Span::styled(tok_text, fg(th.tool)),
            ],
        ));
    }
    while span_cols_pieces(&pieces) > budget && drop_one_above(&mut pieces, 0) {}
    let mut spans: Vec<Span<'a>> = pieces.into_iter().flat_map(|(_, spans)| spans).collect();
    if spans.first().is_some_and(|span| span.content == " · ") {
        spans.remove(0);
    }
    while span_cols(&spans) > budget && tighten_one_separator(&mut spans) {}
    while span_cols(&spans) > budget && trim_one_leading_space(&mut spans) {}
    spans
}

fn drop_one_above(pieces: &mut Vec<(u8, Vec<Span>)>, floor: u8) -> bool {
    let Some(index) = pieces
        .iter()
        .enumerate()
        .filter(|(_, (rank, _))| *rank > floor)
        .max_by_key(|(_, (rank, _))| *rank)
        .map(|(index, _)| index)
    else {
        return false;
    };
    pieces.remove(index);
    true
}

fn tighten_one_separator(spans: &mut [Span<'_>]) -> bool {
    for span in spans {
        if span.content == " · " {
            let style = span.style;
            *span = Span::styled(" ", style);
            return true;
        }
    }
    false
}

fn trim_one_leading_space(spans: &mut Vec<Span<'_>>) -> bool {
    let Some(first) = spans.first() else {
        return false;
    };
    let Some(rest) = first.content.strip_prefix(' ') else {
        return false;
    };
    if rest.is_empty() {
        spans.remove(0);
        return true;
    }
    let style = first.style;
    spans[0] = Span::styled(rest.to_string(), style);
    true
}

fn span_cols(spans: &[Span]) -> usize {
    spans.iter().map(Span::width).sum()
}

fn span_cols_pieces(pieces: &[(u8, Vec<Span>)]) -> usize {
    pieces
        .iter()
        .flat_map(|(_, spans)| spans)
        .map(Span::width)
        .sum()
}

fn rail_station_color(th: &Theme, station: PhaseRailStation) -> Color {
    match station {
        PhaseRailStation::Plan => th.plan,
        PhaseRailStation::Split
        | PhaseRailStation::Workers
        | PhaseRailStation::Merge
        | PhaseRailStation::Coder
        | PhaseRailStation::Sensors
        | PhaseRailStation::JudgeSplit
        | PhaseRailStation::JudgeWorkers
        | PhaseRailStation::JudgeMerge
        | PhaseRailStation::Judge => th.build,
        PhaseRailStation::Seal => th.seal,
        PhaseRailStation::Gate => th.pass,
    }
}

fn ui(f: &mut Frame, s: &mut UiState, dt: FxDuration) {
    let th = s.theme();

    // The Kitsune title card owns the frame during the intro; once it lifts, the
    // cockpit takes over. Only ever armed on the live path (`run`), so headless renders
    // and tests fall straight through to the cockpit.
    s.tick_splash();
    if s.splash.is_some() {
        render_kitsune_splash(f, s, dt);
        return;
    }

    // Paint the theme's background across the whole frame first; every panel draws over
    // it with transparent (fg-only) styling, so the cockpit is self-contained and stays
    // legible on any terminal — light or dark — instead of inheriting the terminal's bg.
    f.render_widget(Block::default().style(Style::default().bg(th.bg)), f.area());

    // Cockpit keeps a phase rail under the gauge (ADR-0037). Other views omit it.
    // Short terminals use one row per strip; tall ones box the same strips.
    let cockpit = s.view == View::Cockpit;
    let chrome = chrome(f.area(), cockpit);
    let mut constraints = vec![
        Constraint::Length(chrome.header),
        Constraint::Length(chrome.context),
    ];
    if chrome.rail > 0 {
        constraints.push(Constraint::Length(chrome.rail));
    }
    constraints.push(Constraint::Min(0));
    constraints.push(Constraint::Length(chrome.footer));
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(f.area());
    let (header_a, ctx_a, body_a, footer_a, rail_a) = if cockpit {
        (outer[0], outer[1], outer[3], outer[4], Some(outer[2]))
    } else {
        (outer[0], outer[1], outer[2], outer[3], None)
    };

    let status_color = if s.done || s.drive == DriveUi::Complete {
        th.done
    } else if s.drive == DriveUi::Stopped
        || s.drive == DriveUi::Halted
        || s.status.starts_with("HALT")
        || s.status.starts_with("STOPPED")
    {
        th.halt
    } else if s.running.is_some() {
        th.run
    } else {
        th.mute
    };

    let header_inner = if chrome.boxed {
        let header_block = Block::bordered().border_style(fg(th.border));
        let inner = header_block.inner(header_a);
        f.render_widget(header_block, header_a);
        inner
    } else {
        header_a
    };
    s.hits.header = header_a;
    let wordmark = s.wordmark_spans_cached(&th).to_vec();
    let mark_w = KitsuneMark::WIDTH + 1;
    let beside = header_inner.width.saturating_sub(mark_w);
    // Fit once for the columns beside the mark. Reuse that line when it fits;
    // refit at the full width only when the mark has to yield.
    let beside_line = (header_inner.height > 0 && header_inner.width > mark_w)
        .then(|| fitted_header(s, &th, &wordmark, beside, status_color));
    let (text_area, line) =
        if let Some(line) = beside_line.filter(|spans| span_cols(spans) <= usize::from(beside)) {
            let cols = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([
                    Constraint::Length(KitsuneMark::WIDTH + 1),
                    Constraint::Min(0),
                ])
                .split(header_inner);
            if s.running.is_some() && s.drive == DriveUi::Live && !s.reduced_motion {
                f.render_widget(
                    crate::kitsune::KitsuneLoader {
                        frame: Some(s.run_started.elapsed().as_millis() / 250),
                    },
                    cols[0],
                );
            } else {
                f.render_widget(KitsuneMark::new(), cols[0]);
            }
            (cols[1], line)
        } else {
            (
                header_inner,
                fitted_header(s, &th, &wordmark, header_inner.width, status_color),
            )
        };
    f.render_widget(Paragraph::new(Line::from(line)), text_area);

    let ctx_inner = if chrome.boxed {
        let ctx_model = short_model(s.ctx_model.as_deref().or(s.model.as_deref()).unwrap_or("—"));
        let ctx_block = Block::bordered()
            .title(Line::from(vec![
                Span::styled(" context ", bold(th.agent)),
                Span::styled(format!("· {ctx_model} "), fg(th.mute)),
            ]))
            .border_style(fg(th.border));
        let inner = ctx_block.inner(ctx_a).inner(Margin::new(1, 0));
        f.render_widget(ctx_block, ctx_a);
        inner
    } else {
        ctx_a
    };
    render_context(
        f,
        ctx_inner,
        s,
        &th,
        if chrome.boxed { "" } else { "context " },
    );

    if let Some(rail_a) = rail_a {
        let rail_inner = if chrome.boxed {
            let rail_block = Block::bordered()
                .title(Line::from(Span::styled(" rail ", bold(th.agent))))
                .border_style(fg(th.border));
            let inner = rail_block.inner(rail_a).inner(Margin::new(1, 0));
            f.render_widget(rail_block, rail_a);
            inner
        } else {
            rail_a
        };
        render_phase_rail(f, rail_inner, s, &th);
    }

    // ── Body: the active view; [w] cycles cockpit → sessions → deliverable. ──
    let stream_area = match s.view {
        View::Cockpit => render_cockpit_body(f, s, body_a, &th),
        View::Sessions => {
            render_sessions(f, s, body_a, &th);
            None
        }
        View::Deliverable => {
            render_deliverable(f, s, body_a, &th);
            None
        }
    };
    if s.view != View::Deliverable {
        s.hits.deliverable_tree = None;
        s.hits.deliverable_patch = None;
        s.hits.deliverable_tree_rows = 0;
        s.hits.deliverable_tree_scroll = 0;
    }
    if s.view != View::Cockpit {
        s.hits.swarm_roster = None;
        s.hits.swarm_roster_scroll = 0;
        s.hits.phases = None;
        s.hits.detail = None;
    }

    // Setup is available only after execution stops.
    let other_view = match s.view {
        View::Cockpit => "sessions",
        View::Sessions => "deliverable",
        View::Deliverable => "cockpit",
    };
    let prefix = if s.drive == DriveUi::Complete || s.done {
        " done "
    } else if s.drive == DriveUi::Stopped {
        " stopped "
    } else if s.drive == DriveUi::Halted {
        " halted "
    } else {
        " live "
    };
    let footer_inner = if chrome.boxed {
        let block = Block::bordered()
            .border_style(fg(th.border))
            .padding(ratatui::widgets::Padding::horizontal(1));
        let inner = block.inner(footer_a);
        f.render_widget(block, footer_a);
        inner
    } else {
        footer_a
    };
    let mut x = footer_inner.x;
    let mut paint = |text: &str, style: Style| {
        let width = Span::raw(text).width().min(u16::MAX as usize) as u16;
        let area = Rect::new(x, footer_inner.y, width, 1).intersection(footer_inner);
        f.render_widget(Paragraph::new(text).style(style), area);
        x = x.saturating_add(width + 1);
        area
    };
    s.hits.footer_prepare = if s.drive == DriveUi::Stopped {
        paint(" p Setup ", chip_style(&th, th.turn))
    } else {
        Rect::default()
    };
    s.hits.footer_action = match s.drive {
        DriveUi::Live => Some(paint(" x stop ", chip_style(&th, th.halt))),
        DriveUi::Stopped => Some(paint(" r resume ", chip_style(&th, th.done))),
        DriveUi::Halted | DriveUi::Complete => None,
    };
    let view_label = if footer_inner.width >= 100 {
        format!(" w View {other_view} ")
    } else {
        " w View ".into()
    };
    s.hits.footer_w = paint(&view_label, chip_style(&th, th.turn));
    s.hits.footer_t = paint(&format!(" t {} ", th.name), chip_style(&th, th.turn));
    s.hits.footer_quit = paint(" q Quit ", chip_style(&th, th.turn));
    paint(prefix, fg(th.mute));
    if footer_inner.width >= 120 {
        paint(
            if s.view == View::Deliverable {
                "click tree · wheel patch · Tab pane"
            } else if s.view == View::Sessions {
                "↑↓ history · ←→ turn · End live"
            } else {
                "↑↓ phase · PgUp/PgDn scroll · Esc live"
            },
            fg(th.mute),
        );
    }
    s.hits.stream = stream_area;

    // ── Splash effects only (full-frame coalesce). ──
    let full = f.area();
    for anim in &mut s.anims {
        if matches!(anim.target, FxTarget::Full) {
            anim.fx.process(dt, f.buffer_mut(), full);
        }
    }
    s.anims.retain(|a| !a.fx.done());

    // Quit confirmation sits above everything else (Clear + bordered prompt).
    if s.preparation_queued {
        let area = Rect::new(0, f.area().height.saturating_sub(1), f.area().width, 1);
        f.render_widget(
            Paragraph::new(" Setup queued · waiting for the current phase to finish ")
                .style(bold(th.turn).bg(th.bg)),
            area,
        );
    }
    if s.quit_confirm {
        s.hits.quit = Some(render_quit_popup(f, &th));
    } else {
        s.hits.quit = None;
    }
}

/// Centered quit-confirm dialog — Clear the region, then a bordered prompt.
/// Returns the popup rect for mouse hit-testing (left half = yes, right = cancel).
fn render_quit_popup(f: &mut Frame, th: &Theme) -> Rect {
    let area = f
        .area()
        .centered(Constraint::Length(42), Constraint::Length(5));
    f.render_widget(Clear, area);
    let body = Line::from(vec![
        Span::styled(" leave the run?  ", fg(th.agent)),
        Span::styled("[y]", bold(th.halt)),
        Span::styled(" yes  ", fg(th.mute)),
        Span::styled("[n]", bold(th.turn)),
        Span::styled(" cancel ", fg(th.mute)),
    ]);
    f.render_widget(
        Paragraph::new(body).alignment(Alignment::Center).block(
            Block::bordered()
                .title(Span::styled(" quit ", bold(th.halt)))
                .border_style(fg(th.halt))
                .style(Style::default().bg(th.bg)),
        ),
        area,
    );
    area
}

/// Draw the intro title card and play the splash coalesce over it. The void ground
/// follows the active hour; `terminal` uses `Reset` so the mask sits on the emulator.
fn render_kitsune_splash(f: &mut Frame, s: &mut UiState, dt: FxDuration) {
    let full = f.area();
    let hour = hour_for_idx(s.theme_idx);
    f.render_widget(
        Block::default().style(Style::default().bg(mascot::void_for(hour))),
        full,
    );
    render_kitsune_card(f, full, hour);
    for anim in &mut s.anims {
        if matches!(anim.target, FxTarget::Full) {
            anim.fx.process(dt, f.buffer_mut(), full);
        }
    }
    s.anims.retain(|a| !a.fx.done());
}

/// The Kitsune centered on the hour's void, with the yokai wordmark beneath.
/// Clips gracefully in a cramped terminal — the figure draws from the top-left
/// of its slot and shows only what fits, and the wordmark skips when there's no room.
fn render_kitsune_card(f: &mut Frame, area: Rect, hour: ThemeHour) {
    let (mw, mh) = (KitsuneMascot::WIDTH, KitsuneMascot::HEIGHT);
    // Center the figure + wordmark stack in the frame.
    let stack_h = mh + 1;
    let top = area.y + area.height.saturating_sub(stack_h) / 2;
    let mx = area.x + area.width.saturating_sub(mw) / 2;
    f.render_widget(
        KitsuneMascot::new(hour),
        Rect {
            x: mx,
            y: top,
            width: mw.min(area.width),
            height: mh.min(area.height),
        },
    );

    let caption = |line: Line<'static>| Paragraph::new(line).alignment(Alignment::Center);
    let row = |y: u16| Rect {
        x: area.x,
        y,
        width: area.width,
        height: 1,
    };
    let wm_y = top + mh + 1;
    if wm_y < area.bottom() {
        let wm = if hour.is_terminal() {
            Line::from(Span::styled("y o k a i", bold(Color::Magenta)))
        } else {
            let (ga, gb) = mascot::accent_gradient(hour);
            Line::from(gradient_spans("y o k a i", ga, gb, Modifier::BOLD))
        };
        f.render_widget(caption(wm), row(wm_y));
    }
}

/// Render the cockpit body — phases + recent runs (left) | the attributed agent stream
/// (right) — into `area`. Returns the stream rect for mouse hit-testing.
/// Paint the Cockpit body; returns the agent stream's rect when it is showing.
fn render_cockpit_body(f: &mut Frame, s: &mut UiState, area: Rect, th: &Theme) -> Option<Rect> {
    let body = Layout::default()
        .direction(if area.width >= 100 {
            Direction::Horizontal
        } else {
            Direction::Vertical
        })
        .constraints(if area.width >= 100 {
            [Constraint::Length(42), Constraint::Min(1)]
        } else {
            [Constraint::Length(8), Constraint::Min(1)]
        })
        .split(area);

    let left = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
        .split(body[0]);

    // Phases — the focused row gets full-row selection chrome; ▶ marks the running one.
    let focused = s.focused_phase_id();
    let items: Vec<ListItem> = s
        .phases
        .iter()
        .map(|p| {
            let running = s.running.as_deref() == Some(p.id.as_str());
            let color = if running {
                th.run
            } else if p.status == PhaseStatus::Done {
                th.done
            } else {
                th.mute
            };
            let style = if focused == Some(p.id.as_str()) {
                selected_row_style(th, color)
            } else {
                fg(color)
            };
            let marker = if running { "▶ " } else { "  " };
            ListItem::new(Line::from(vec![Span::styled(
                format!("{}{} {} - {}", marker, status_label(p), p.id, p.title),
                style,
            )]))
        })
        .collect();
    let mut phase_state = ratatui::widgets::ListState::default()
        .with_selected(focused.and_then(|id| s.phases.iter().position(|p| p.id == id)));
    let phases_block = Block::bordered()
        .title(Span::styled(" phases ", bold(th.agent)))
        .border_style(fg(th.border));
    s.hits.phases = Some(phases_block.inner(left[0]));
    f.render_stateful_widget(
        List::new(items).block(phases_block),
        left[0],
        &mut phase_state,
    );
    s.hits.phases_offset = phase_state.offset();

    // Recent runs (ledger), newest last, scrolled to the bottom.
    let runs: Vec<Line> = s
        .ledger
        .iter()
        .filter(|r| r.kind.is_phase())
        .map(|r| ledger_line(th, r))
        .collect();
    let runs_h = left[1].height.saturating_sub(2);
    let runs_scroll = (runs.len() as u16).saturating_sub(runs_h);
    f.render_widget(
        Paragraph::new(runs)
            .block(
                Block::bordered()
                    .title(Span::styled(" runs · ledger ", bold(th.agent)))
                    .border_style(fg(th.border)),
            )
            .scroll((runs_scroll, 0)),
        left[1],
    );

    // Agent stream — attributed lines, with a vertical scrollbar. Follow pins to the
    // bottom; otherwise the user's scroll offset is clamped to the content.
    s.hits.swarm_roster = None;
    s.hits.swarm_roster_scroll = 0;
    if s.shows_phase_detail() {
        s.hits.detail = Some(body[1]);
        phase_detail::render(f, s, body[1], th);
        return None;
    }
    s.hits.detail = None;
    let activity = if body[1].width >= 72 && body[1].height >= 22 {
        let [map, activity] =
            Layout::vertical([Constraint::Length(6), Constraint::Min(1)]).areas(body[1]);
        process::render(f, s, map, th);
        activity
    } else {
        body[1]
    };
    let stream_rect = if s.swarm.is_some() {
        let split = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(38), Constraint::Percentage(62)])
            .split(activity);
        render_swarm_roster(f, s, split[0], th);
        split[1]
    } else {
        activity
    };
    let stream_w = stream_rect.width.saturating_sub(2) as usize;
    ensure_stream_cache(th, s, stream_w);
    let cache = Arc::clone(
        &s.stream_cache
            .as_ref()
            .expect("stream cache after ensure")
            .2,
    );
    let n_lines = cache.len();
    let inner_h = stream_rect.height.saturating_sub(2);
    let inner_w = stream_rect.width.saturating_sub(2);
    s.stream_viewport_h = inner_h;
    s.stream_viewport_w = inner_w;
    let max_scroll = (n_lines as u16).saturating_sub(inner_h);
    if s.stream_follow {
        s.stream_scroll = max_scroll;
    } else {
        s.stream_scroll = s.stream_scroll.min(max_scroll);
    }
    let content_w = crate::highlight::max_line_width(&cache);
    let max_x = content_w.saturating_sub(inner_w as usize) as u16;
    s.stream_scroll_x = s.stream_scroll_x.min(max_x);
    let scroll = s.stream_scroll;
    let scroll_x = s.stream_scroll_x;
    // Paint only the visible window — avoid cloning the full attributed log each frame.
    let visible = visible_window(&cache, scroll, inner_h);
    let block = Block::bordered()
        .title(stream_title(th, s))
        .border_style(fg(th.border));
    let inner = block.inner(stream_rect);
    f.render_widget(
        Paragraph::new(visible).block(block).scroll((0, scroll_x)),
        stream_rect,
    );
    paint_overflow_scrollbars(
        f,
        inner,
        th,
        OverflowScroll {
            n_lines,
            viewport_h: inner_h,
            scroll_y: scroll,
            content_w,
            viewport_w: inner_w,
            scroll_x,
        },
    );

    Some(stream_rect)
}

fn swarm_roster_lines(
    th: &Theme,
    roster: &SwarmRoster,
    focused: Option<&str>,
    now: Instant,
) -> Vec<Line<'static>> {
    let mut lines: Vec<Line> = Vec::new();
    for row in &roster.rows {
        let (mark, mc) = match row.status {
            RosterStatus::Running => ("●", th.run),
            RosterStatus::Done => ("✔", th.done),
            RosterStatus::Fail => ("✗", th.fail),
            RosterStatus::Aborted => ("—", th.mute),
        };
        let selected = focused == Some(row.id.as_str());
        let id_style = if selected {
            selected_row_style(th, th.agent)
        } else {
            fg(th.agent)
        };
        let mut label = row.id.clone();
        if !row.title.is_empty() {
            label.push_str(" · ");
            label.push_str(&row.title);
        }
        if !row.last_line.is_empty() {
            label.push_str(" · ");
            label.push_str(&row.last_line);
        }
        if row.status == RosterStatus::Running {
            let secs = now
                .checked_duration_since(row.last_emit)
                .unwrap_or_default()
                .as_secs();
            if let Some(quiet) = fmt_quiet_age(secs) {
                label.push_str(" · ");
                label.push_str(&quiet);
            }
        }
        lines.push(Line::from(vec![
            Span::styled(format!("{mark} "), fg(mc)),
            Span::styled(label, id_style),
        ]));
    }
    lines
}

fn render_swarm_roster(f: &mut Frame, s: &mut UiState, area: Rect, th: &Theme) {
    let Some(roster) = s.swarm.as_ref() else {
        return;
    };
    let focused = s.focused_id().map(str::to_string);
    let lines = swarm_roster_lines(th, roster, focused.as_deref(), Instant::now());
    let kind = match roster.kind {
        SwarmKind::Implement => "workers",
        SwarmKind::Judge => "judge-workers",
    };
    let running = roster
        .rows
        .iter()
        .filter(|r| r.status == RosterStatus::Running)
        .count();
    let n = roster.rows.len();
    let content_w = crate::highlight::max_line_width(&lines);
    let block = Block::bordered()
        .title(Line::from(vec![
            Span::styled(format!(" {kind} "), bold(th.agent)),
            Span::styled(format!("· {running}/{} ", roster.rows.len()), fg(th.mute)),
        ]))
        .border_style(fg(th.border));
    let inner = block.inner(area);
    let max_y = n.saturating_sub(inner.height as usize) as u16;
    let max_x = content_w.saturating_sub(inner.width as usize) as u16;
    let (scroll_y, scroll_x) = if let Some(r) = s.swarm.as_mut() {
        r.viewport_h = inner.height;
        r.viewport_w = inner.width;
        r.content_w = content_w as u16;
        r.scroll_y = r.scroll_y.min(max_y);
        r.scroll_x = r.scroll_x.min(max_x);
        (r.scroll_y, r.scroll_x)
    } else {
        return;
    };
    s.hits.swarm_roster = Some(area);
    s.hits.swarm_roster_scroll = scroll_y;
    f.render_widget(
        Paragraph::new(lines)
            .block(block)
            .scroll((scroll_y, scroll_x)),
        area,
    );
    paint_overflow_scrollbars(
        f,
        inner,
        th,
        OverflowScroll {
            n_lines: n,
            viewport_h: inner.height,
            scroll_y,
            content_w,
            viewport_w: inner.width,
            scroll_x,
        },
    );
}

struct OverflowScroll {
    n_lines: usize,
    viewport_h: u16,
    scroll_y: u16,
    content_w: usize,
    viewport_w: u16,
    scroll_x: u16,
}

fn paint_overflow_scrollbars(f: &mut Frame, inner: Rect, th: &Theme, o: OverflowScroll) {
    let max_v = o.n_lines.saturating_sub(o.viewport_h as usize);
    if max_v > 0 {
        let mut sb_state = ScrollbarState::new(o.n_lines)
            .position(o.scroll_y as usize)
            .viewport_content_length(o.viewport_h as usize);
        f.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(Some("↑"))
                .end_symbol(Some("↓"))
                .style(fg(th.mute))
                .thumb_style(fg(th.turn)),
            inner,
            &mut sb_state,
        );
    }
    let max_h = o.content_w.saturating_sub(o.viewport_w as usize);
    if max_h > 0 {
        let mut sb_state = ScrollbarState::new(o.content_w)
            .position(o.scroll_x as usize)
            .viewport_content_length(o.viewport_w as usize);
        f.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::HorizontalBottom)
                .begin_symbol(None)
                .end_symbol(None)
                .track_symbol(Some("─"))
                .thumb_symbol("━")
                .style(fg(th.mute))
                .thumb_style(fg(th.turn)),
            inner,
            &mut sb_state,
        );
    }
}

/// A human age for a past timestamp: "just now", "45s ago", "12m ago", "3h ago", "2d ago".
fn fmt_age(secs_ago: u64) -> String {
    match secs_ago {
        0..=4 => "just now".to_string(),
        5..=59 => format!("{secs_ago}s ago"),
        60..=3599 => format!("{}m ago", secs_ago / 60),
        3600..=86_399 => format!("{}h ago", secs_ago / 3600),
        _ => format!("{}d ago", secs_ago / 86_400),
    }
}

/// Roster quiet age: `quiet 2m`. Hidden while the worker is still talking.
fn fmt_quiet_age(secs_ago: u64) -> Option<String> {
    if secs_ago < 5 {
        return None;
    }
    let age = fmt_age(secs_ago);
    let trimmed = age.strip_suffix(" ago").unwrap_or(&age);
    Some(format!("quiet {trimmed}"))
}

/// A fixed-width inline context bar as styled spans — `width` cells, the filled portion
/// coloured by fill (green→amber→red), the remainder dim. `ratio` is clamped to `0..=1`.
fn inline_bar(th: &Theme, ratio: f64, width: usize) -> Vec<Span<'static>> {
    let ratio = ratio.clamp(0.0, 1.0);
    let filled = ((ratio * width as f64).round() as usize).min(width);
    vec![
        Span::styled(
            "━".repeat(filled),
            fg(ctx_color(th, ratio)).add_modifier(Modifier::BOLD),
        ),
        Span::styled("─".repeat(width - filled), fg(th.rule)),
    ]
}

/// The context-fill portion of a session row: a bar + occupancy stat. `used`/`size`
/// pair *coherently* here because they're one session's own window (a fresh ACP
/// session = a fresh window, ADR-0009). When `size` is known but `used` isn't — an
/// agent that streams no live usage (cursor) — the bar stays dim and the stat shows
/// the window only, never a fake 0 %.
fn ctx_bar_spans(
    th: &Theme,
    used: Option<u64>,
    size: Option<u64>,
    bar_w: usize,
) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    match (used, size) {
        (Some(u), Some(sz)) if sz > 0 => {
            let ratio = ctx_ratio(u, sz);
            spans.extend(inline_bar(th, ratio, bar_w));
            let stat = if ratio >= CTX_ALERT { th.fail } else { th.mute };
            spans.push(Span::styled(
                format!(
                    "  {:>3.0}% {} / {}",
                    ratio * 100.0,
                    fmt_tokens(u),
                    fmt_tokens(sz)
                ),
                fg(stat),
            ));
        }
        (_, Some(sz)) if sz > 0 => {
            spans.extend(inline_bar(th, 0.0, bar_w));
            spans.push(Span::styled(
                format!("  — / {}", fmt_tokens(sz)),
                fg(th.driver),
            ));
        }
        _ => {
            spans.extend(inline_bar(th, 0.0, bar_w));
            spans.push(Span::styled("  —".to_string(), fg(th.driver)));
        }
    }
    spans
}

/// A collapsed sessions-view row — one line for a phase that spawned a single turn:
/// outcome · age · phase — title · model · context bar.
#[allow(clippy::too_many_arguments)]
fn session_line(
    th: &Theme,
    mark: &str,
    mark_color: Color,
    when: &str,
    label: &str,
    used: Option<u64>,
    size: Option<u64>,
    bar_w: usize,
    selected: bool,
) -> Line<'static> {
    let label_style = if selected {
        selected_row_style(th, th.agent)
    } else {
        fg(th.agent)
    };
    let mut spans = vec![
        Span::styled(format!("{mark} "), bold(mark_color)),
        Span::styled(format!("{when:>9}  "), fg(th.driver)),
        Span::styled(format!("{label}  "), label_style),
    ];
    spans.extend(ctx_bar_spans(th, used, size, bar_w));
    Line::from(spans)
}

/// A phase header in the grouped sessions view: outcome · age · "P1 — Title" ·
/// session count · rolled-up cost. It carries no bar — per-session occupancy lives
/// on the rows nested beneath it, the only place `used`/`size` pair coherently.
#[allow(clippy::too_many_arguments)]
fn phase_header_line(
    th: &Theme,
    mark: &str,
    mark_color: Color,
    when: &str,
    label: &str,
    n: usize,
    cost: f64,
    selected: bool,
) -> Line<'static> {
    let sess = if n == 1 {
        "1 session".to_string()
    } else {
        format!("{n} sessions")
    };
    let label_style = if selected {
        selected_row_style(th, th.agent)
    } else {
        bold(th.agent)
    };
    Line::from(vec![
        Span::styled(format!("{mark} "), bold(mark_color)),
        Span::styled(format!("{when:>9}  "), fg(th.driver)),
        Span::styled(format!("{label}  "), label_style),
        Span::styled(format!("· {sess}"), fg(th.mute)),
        Span::styled(format!(" · ${cost:.4}"), fg(th.driver)),
    ])
}

/// One nested session (turn) row under a phase header: indent · mark · turn label
/// (Plan / Build · iter 2 · judge / Seal) · agent · model · its own context bar.
#[allow(clippy::too_many_arguments)]
fn turn_line(
    th: &Theme,
    mark: &str,
    mark_color: Color,
    label: &str,
    agent_model: &str,
    used: Option<u64>,
    size: Option<u64>,
    bar_w: usize,
    selected: bool,
) -> Line<'static> {
    let label_style = if selected {
        selected_row_style(th, th.agent)
    } else {
        fg(th.agent)
    };
    let mut spans = vec![
        Span::styled(format!("    {mark} "), fg(mark_color)),
        // Trailing space in the field guarantees a gap even when a label fills it.
        Span::styled(format!("{label:<30} "), label_style),
        Span::styled(format!("{agent_model:<22} "), fg(th.mute)),
    ];
    spans.extend(ctx_bar_spans(th, used, size, bar_w));
    Line::from(spans)
}

/// Format `agent · model` for session rows (ADR-0038).
fn agent_model_label(agent: &str, model: Option<&str>) -> String {
    match model.map(short_model).filter(|m| !m.is_empty()) {
        Some(m) => format!("{agent} · {m}"),
        None => agent.to_string(),
    }
}

/// Keep the provider ID's distinctive suffix, extending it when suffixes collide.
fn short_session_id<'a>(id: &str, known: impl Iterator<Item = &'a str>) -> String {
    let others: Vec<_> = known.filter(|other| *other != id).collect();
    let chars: Vec<_> = id.chars().collect();
    for n in 8..chars.len() {
        let suffix: String = chars[chars.len() - n..].iter().collect();
        if others.iter().all(|other| !other.ends_with(&suffix)) {
            return format!("…{suffix}");
        }
    }
    id.to_string()
}

/// Label for the live in-flight turn, from the current act/iteration. The coder vs
/// judge split within a Build iteration only resolves when each turn completes (a
/// recorded row), so the running row reads at iteration granularity.
fn live_turn_label(s: &UiState) -> String {
    if let Some(mode) = s.cur_recovery {
        let label = match mode {
            RecoveryMode::Repair => "Repair",
            RecoveryMode::Fix => "Fix",
            RecoveryMode::Diagnose | RecoveryMode::Triage => "Diagnose",
        };
        return format!("{label} (running)");
    }
    match s.cur_act {
        Some(Act::Plan) => "Plan (running)".to_string(),
        Some(Act::Seal) => "Seal (running)".to_string(),
        Some(Act::Build) => match s.cur_iter {
            Some((n, _)) => format!("Build · iter {n} (running)"),
            None => "Build (running)".to_string(),
        },
        None => "(running)".to_string(),
    }
}

/// The sessions view: **every session (turn) spawned**, grouped under the phase that
/// spawned it (ADR-0009 / ADR-0045). A phase header rolls up outcome/age/count/cost; nested rows
/// show each turn — Plan, every Build coder / worker / merge / judge iteration, Seal — with its own
/// model and a coherent context bar. The running phase's rows fill in live as each
/// turn completes, capped by the in-flight `● … (running)` row. A phase that spawned
/// a single turn collapses to one row. `[w]` toggles it with the cockpit.
pub fn highlight_palette(th: &Theme) -> HighlightPalette {
    let (add_bg, del_bg) = highlight_add_del_bg(th);
    HighlightPalette {
        text: th.agent,
        mute: th.mute,
        add: th.pass,
        del: th.fail,
        hunk: th.build,
        keyword: th.turn,
        string: th.seal,
        comment: th.think,
        number: th.tool,
        function: th.file,
        typ: th.judge,
        add_bg,
        del_bg,
    }
}

fn render_deliverable(f: &mut Frame, s: &mut UiState, area: Rect, th: &Theme) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .split(area);

    let proving = DeliverableState::proving_runs(&s.ledger);
    let rows = s.deliverable.rows(proving.len());
    let selectable_rows = rows.len() as u16;
    let mut tree_lines: Vec<Line<'static>> = Vec::new();

    if proving.is_empty() {
        for text in [
            "",
            "  No committed deliverables yet.",
            "",
            "  Follow the current work in the cockpit.",
            "  Phase commits appear here when recorded.",
        ] {
            tree_lines.push(Line::styled(text, fg(th.mute)));
        }
    } else {
        for (i, row) in rows.iter().enumerate() {
            let selected =
                i == s.deliverable.cursor && s.deliverable.focus == DeliverableFocus::Tree;
            let marker = if selected { "▶ " } else { "  " };
            let line = match row {
                TreeRow::Run(ri) => {
                    let r = &proving[*ri];
                    let title = s
                        .phases
                        .iter()
                        .find(|p| p.id == r.phase)
                        .map(|p| p.title.as_str())
                        .unwrap_or("");
                    let mark = if r.gate_passed && r.advanced {
                        "✔"
                    } else {
                        "·"
                    };
                    let verification = if r.gate_passed {
                        "verified"
                    } else {
                        "gate not passed"
                    };
                    let text = format!("{marker}{mark} {} · {title} · {verification}", r.phase);
                    let style = if selected {
                        selected_row_style(th, th.agent)
                    } else {
                        fg(th.agent)
                    };
                    Line::from(Span::styled(text, style))
                }
                TreeRow::Commit(ci) => {
                    let LoadState::Ready(commits) = &s.deliverable.commits else {
                        continue;
                    };
                    let c = &commits[*ci];
                    let text = format!("{marker}  {} {}", short_sha(&c.sha), c.subject);
                    let style = if selected {
                        selected_row_style(th, th.build)
                    } else {
                        fg(th.mute)
                    };
                    Line::from(Span::styled(text, style))
                }
                TreeRow::File(fi) => {
                    let LoadState::Ready(files) = &s.deliverable.files else {
                        continue;
                    };
                    let file = &files[*fi];
                    let stats = match (file.additions, file.deletions) {
                        (Some(a), Some(d)) => format!(" +{a}/−{d}"),
                        _ => String::new(),
                    };
                    let text = format!("{marker}    {} {}{stats}", file.status, file.path);
                    let style = if selected {
                        selected_row_style(th, th.file)
                    } else {
                        fg(th.file)
                    };
                    Line::from(Span::styled(text, style))
                }
            };
            tree_lines.push(line);
        }
        match &s.deliverable.commits {
            LoadState::Loading => tree_lines.push(Line::from(Span::styled(
                "  loading commits…".to_string(),
                fg(th.mute),
            ))),
            LoadState::Err(e) => {
                tree_lines.push(Line::from(Span::styled(format!("  {e}"), fg(th.fail))))
            }
            _ => {}
        }
        match &s.deliverable.files {
            LoadState::Loading => tree_lines.push(Line::from(Span::styled(
                "  loading files…".to_string(),
                fg(th.mute),
            ))),
            LoadState::Err(e) => {
                tree_lines.push(Line::from(Span::styled(format!("  {e}"), fg(th.fail))))
            }
            LoadState::Ready(_) if s.deliverable.files_truncated => {
                tree_lines.push(Line::from(Span::styled(
                    "  … (file list truncated)".to_string(),
                    fg(th.mute),
                )));
            }
            _ => {}
        }
    }

    let tree_border = if s.deliverable.focus == DeliverableFocus::Tree {
        th.turn
    } else {
        th.border
    };
    let tree_block = Block::bordered()
        .title(Line::from(vec![
            Span::styled(" deliverable ", bold(th.agent)),
            Span::styled("· proving runs ", fg(th.mute)),
        ]))
        .border_style(fg(tree_border));
    let tree_inner = tree_block.inner(cols[0]);
    let tree_inner_h = tree_inner.height as usize;
    let tree_scroll = s
        .deliverable
        .cursor
        .saturating_sub(tree_inner_h.saturating_sub(1) / 2)
        .min(tree_lines.len().saturating_sub(tree_inner_h)) as u16;
    f.render_widget(
        Paragraph::new(tree_lines)
            .block(tree_block)
            .scroll((tree_scroll, 0)),
        cols[0],
    );
    s.hits.deliverable_tree = Some(tree_inner);
    s.hits.deliverable_tree_scroll = tree_scroll;
    s.hits.deliverable_tree_rows = selectable_rows;

    let patch_border = if s.deliverable.focus == DeliverableFocus::Patch {
        th.turn
    } else {
        th.border
    };
    let patch_title = s
        .deliverable
        .patch_raw
        .as_ref()
        .map(|(p, _)| format!(" {p} "))
        .unwrap_or_else(|| " patch ".into());
    let patch_block = Block::bordered()
        .title(Line::from(vec![Span::styled(patch_title, bold(th.agent))]))
        .border_style(fg(patch_border));
    let patch_inner = patch_block.inner(cols[1]);
    // Clamp scroll to the live viewport so wheel/keys never overshoot.
    s.deliverable.scroll_patch(0, patch_inner.height.max(1));
    s.deliverable.scroll_patch_x(0, patch_inner.width.max(1));
    let scroll_y = s.deliverable.patch_scroll;
    let scroll_x = s.deliverable.patch_scroll_x;
    let (n_patch, max_w, patch_visible) = match &s.deliverable.patch {
        LoadState::Idle => {
            let text = if s.ledger.iter().any(|record| record.commit_made) {
                "Select a committed file\nto inspect its patch."
            } else {
                "Waiting for the first commit.\n\nUse w for live activity.\nVerification is recorded\nwith each phase."
            };
            let lines: Vec<_> = text
                .lines()
                .map(|line| Line::styled(line.to_owned(), fg(th.mute)))
                .collect();
            (lines.len(), 0, lines)
        }
        LoadState::Loading => (
            1usize,
            0usize,
            vec![Line::from(Span::styled(
                "  highlighting…".to_string(),
                fg(th.mute),
            ))],
        ),
        LoadState::Err(e) => (
            1usize,
            0usize,
            vec![Line::from(Span::styled(e.clone(), fg(th.fail)))],
        ),
        LoadState::Ready(lines) => {
            let n = lines.len();
            let max_w = crate::highlight::max_line_width(lines);
            let visible = visible_window(lines, scroll_y, patch_inner.height);
            (n, max_w, visible)
        }
    };
    f.render_widget(
        // Vertical window already sliced; keep horizontal scroll on Paragraph.
        Paragraph::new(patch_visible)
            .block(patch_block)
            .scroll((0, scroll_x)),
        cols[1],
    );
    // Vertical scrollbar (right edge).
    let max_v = n_patch.saturating_sub(patch_inner.height as usize);
    if max_v > 0 {
        let mut sb_state = ScrollbarState::new(n_patch)
            .position(scroll_y as usize)
            .viewport_content_length(patch_inner.height as usize);
        f.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(Some("↑"))
                .end_symbol(Some("↓"))
                .style(fg(th.mute))
                .thumb_style(fg(th.turn)),
            patch_inner,
            &mut sb_state,
        );
    }
    // Horizontal scrollbar (bottom edge) — thin single-line track, not DOUBLE blocks.
    let max_h = max_w.saturating_sub(patch_inner.width as usize);
    if max_h > 0 {
        let mut sb_state = ScrollbarState::new(max_w)
            .position(scroll_x as usize)
            .viewport_content_length(patch_inner.width as usize);
        f.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::HorizontalBottom)
                .begin_symbol(None)
                .end_symbol(None)
                .track_symbol(Some("─"))
                .thumb_symbol("━")
                .style(fg(th.mute))
                .thumb_style(fg(th.turn)),
            patch_inner,
            &mut sb_state,
        );
    }
    // Full pane (incl. border) so wheel/click match what the user sees.
    s.hits.deliverable_patch = Some(cols[1]);
}

fn render_sessions(f: &mut Frame, s: &mut UiState, area: Rect, th: &Theme) {
    use std::collections::HashSet;

    let area = if area.height >= 18 && !s.sessions.is_empty() {
        let [history, inspector] =
            Layout::vertical([Constraint::Min(8), Constraint::Length(8)]).areas(area);
        let index = s
            .sessions_selected
            .unwrap_or(s.sessions.len() - 1)
            .min(s.sessions.len() - 1);
        let record = &s.sessions[index];
        let details = format!("{}  ·  {}  ·  {}\nAgent  {}     Model  {}\nSession  {}\nOutcome  {}     Cost  {}\n← → select recorded turn     ↑ ↓ scroll history     End follow live",
            record.phase, record.turn_label(), record.work_title.as_deref().unwrap_or("main session"),
            record.agent, record.model.as_deref().unwrap_or("not reported"),
            record.session_id.as_deref().unwrap_or("not reported"),
            if record.is_error { "error" } else { "turn completed" },
            record.cost_usd.map(|cost| format!("${cost:.4}")).unwrap_or_else(|| "not reported".into()));
        f.render_widget(
            Paragraph::new(details).wrap(Wrap { trim: false }).block(
                Block::bordered()
                    .title(format!(" Turn {} / {} ", index + 1, s.sessions.len()))
                    .border_style(fg(th.turn)),
            ),
            inspector,
        );
        history
    } else {
        area
    };

    const BAR_W: usize = 14;
    let now = ledger::now_unix();
    let phase_label = |id: &str| -> String {
        let t = s
            .phases
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.title.as_str())
            .unwrap_or("");
        if t.is_empty() {
            id.to_string()
        } else {
            format!("{id} — {t}")
        }
    };

    // Phase order = first appearance in the session log (chronological).
    let mut seen = HashSet::new();
    let mut order: Vec<&str> = Vec::new();
    for r in &s.sessions {
        if seen.insert(r.phase.as_str()) {
            order.push(r.phase.as_str());
        }
    }
    if let Some(id) = &s.running {
        if seen.insert(id.as_str()) {
            order.push(id.as_str());
        }
    }

    let mut lines: Vec<Line> = Vec::new();
    for id in &order {
        let recs: Vec<&SessionRecord> = s.sessions.iter().filter(|r| r.phase == *id).collect();
        let is_running = s.running.as_deref() == Some(*id);
        let ledger_rec = s.ledger.iter().find(|r| r.phase == *id);

        let (mark, mc) = if is_running {
            ("●", th.run)
        } else if let Some(lr) = ledger_rec {
            if lr.advanced && lr.commit_made && lr.gate_passed {
                ("✔", th.done)
            } else {
                ("✗", th.fail)
            }
        } else {
            ("·", th.mute)
        };
        let when = if is_running {
            "live".to_string()
        } else {
            let ended = ledger_rec
                .map(|r| r.ended_at_unix)
                .or_else(|| recs.last().map(|r| r.ended_at_unix))
                .unwrap_or(now);
            fmt_age(now.saturating_sub(ended))
        };
        let (recorded_sessions, cost) = crate::sessions::unique_totals(recs.iter().copied());

        // A single recorded turn and not running ⇒ collapse to one row so it
        // doesn't render a redundant header + lone child.
        if recs.len() == 1 && !is_running {
            let r = recs[0];
            let am = s.session_column(&r.agent, r.session_id.as_deref(), r.model.as_deref());
            let (used, size) = s.record_reading(r);
            let tl = r.turn_label();
            let label = if tl.is_empty() {
                format!("{} · {am}", phase_label(id))
            } else {
                format!("{} · {am} · {tl}", phase_label(id))
            };
            lines.push(session_line(
                th, mark, mc, &when, &label, used, size, BAR_W, is_running,
            ));
            continue;
        }

        let live_workers = s.swarm.as_ref().map(|roster| {
            roster
                .rows
                .iter()
                .filter(|row| {
                    !recs
                        .iter()
                        .any(|rec| rec.work_item.as_deref() == Some(row.id.as_str()))
                })
                .count()
        });
        // A running turn may be a continuation of a recorded session; count only
        // known identities, plus distinct swarm workers not yet recorded.
        let live_new: HashSet<_> = if is_running {
            s.live_sessions
                .values()
                .filter(|(agent, sid)| {
                    !recs
                        .iter()
                        .any(|r| &r.agent == agent && r.session_id.as_ref() == Some(sid))
                })
                .collect()
        } else {
            HashSet::new()
        };
        let pending = if is_running && s.live_sessions.is_empty() {
            live_workers.unwrap_or_else(|| usize::from(!s.cfg.token_savings))
        } else {
            0
        };
        let n_sessions = recorded_sessions + live_new.len() + pending;
        lines.push(phase_header_line(
            th,
            mark,
            mc,
            &when,
            &phase_label(id),
            n_sessions,
            cost,
            is_running,
        ));
        for r in &recs {
            let am = s.session_column(&r.agent, r.session_id.as_deref(), r.model.as_deref());
            let (used, size) = s.record_reading(r);
            let tl = r.turn_label();
            let label = if tl.is_empty() {
                "turn".to_string()
            } else {
                tl
            };
            let (tmark, tmc) = if r.is_error {
                ("✗", th.fail)
            } else {
                ("·", th.done)
            };
            lines.push(turn_line(
                th, tmark, tmc, &label, &am, used, size, BAR_W, false,
            ));
        }
        if let Some(roster) = &s.swarm {
            let role = match roster.kind {
                SwarmKind::Implement => "worker",
                SwarmKind::Judge => "judge-worker",
            };
            let agent = s.active_agent.as_deref().unwrap_or(s.cfg.agent.as_str());
            for row in &roster.rows {
                if recs
                    .iter()
                    .any(|rec| rec.work_item.as_deref() == Some(row.id.as_str()))
                {
                    continue;
                }
                let (tmark, tmc) = match row.status {
                    RosterStatus::Running => ("●", th.run),
                    RosterStatus::Fail => ("✗", th.fail),
                    RosterStatus::Aborted => ("—", th.mute),
                    RosterStatus::Done => ("·", th.done),
                };
                let identity = s.live_sessions.get(&Some(row.id.clone()));
                let am = s.session_column(
                    identity.map(|k| k.0.as_str()).unwrap_or(agent),
                    identity.map(|k| k.1.as_str()),
                    row.ctx_model.as_deref().or(s.model.as_deref()),
                );
                let used = row.ctx_seen.then_some(row.ctx_used);
                let size = if row.ctx_size > 0 {
                    Some(row.ctx_size)
                } else if row.ctx_declared > 0 {
                    Some(row.ctx_declared)
                } else {
                    None
                };
                let label = match row.status {
                    RosterStatus::Running => format!("{role} · {} (running)", row.id),
                    RosterStatus::Fail => format!("{role} · {} (failed)", row.id),
                    RosterStatus::Aborted => format!("{role} · {} (aborted)", row.id),
                    RosterStatus::Done => format!("{role} · {}", row.id),
                };
                lines.push(turn_line(
                    th,
                    tmark,
                    tmc,
                    &label,
                    &am,
                    used,
                    size,
                    BAR_W,
                    row.status == RosterStatus::Running,
                ));
            }
        } else if is_running {
            let agent = s.active_agent.as_deref().unwrap_or(s.cfg.agent.as_str());
            let identity = s.live_sessions.get(&None);
            let am = s.session_column(
                agent,
                identity.map(|k| k.1.as_str()),
                s.ctx_model.as_deref().or(s.model.as_deref()),
            );
            let used = s.ctx_seen.then_some(s.ctx_used);
            let size = (s.effective_size() > 0).then(|| s.effective_size());
            lines.push(turn_line(
                th,
                "●",
                th.run,
                &live_turn_label(s),
                &am,
                used,
                size,
                BAR_W,
                true,
            ));
        }
    }

    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            "  no sessions yet — they appear here as phases run",
            fg(th.driver),
        )));
    }

    let inner_h = area.height.saturating_sub(2);
    let maximum = (lines.len() as u16).saturating_sub(inner_h);
    if s.sessions_scroll > 0 {
        if let Some(previous) = s.sessions_last_max {
            s.sessions_scroll = (i32::from(s.sessions_scroll) + i32::from(maximum)
                - i32::from(previous))
            .clamp(0, i32::from(maximum)) as u16;
        }
    }
    s.sessions_last_max = Some(maximum);
    s.sessions_scroll = s.sessions_scroll.min(maximum);
    let scroll = maximum.saturating_sub(s.sessions_scroll);
    let content_len = lines.len();
    f.render_widget(
        Paragraph::new(lines)
            .block(
                Block::bordered()
                    .title(Line::from(vec![
                        Span::styled(" sessions ", bold(th.agent)),
                        Span::styled("· every turn, grouped by phase ", fg(th.mute)),
                    ]))
                    .border_style(fg(th.border)),
            )
            .scroll((scroll, 0)),
        area,
    );
    let mut scrollbar = ratatui::widgets::ScrollbarState::new(content_len)
        .position(scroll as usize)
        .viewport_content_length(inner_h as usize);
    if maximum > 0 {
        f.render_stateful_widget(ratatui::widgets::Scrollbar::default(), area, &mut scrollbar);
    }
}

/// Spawn a blocking thread that forwards terminal events (keys, mouse, resize) to the async loop.
fn spawn_input(tx: UnboundedSender<Event>, quit: Arc<AtomicBool>) -> std::thread::JoinHandle<()> {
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
    })
}

/// Apply one supervisor event, then drain any further events already queued so a
/// burst of streamed text becomes a single dirty flag (redraw paced by FRAME_MS).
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

/// Outcome of a key, mouse, or resize event.
enum InputOutcome {
    Quit,
    Continue,
}

/// Mouse click that maps to a control (or was consumed as a reframe).
enum MouseOutcome {
    Prepare,
    None,
    Consumed,
    Quit,
    Abort,
    Resume,
}

/// Handle one terminal input event. Sets `dirty` when the view changes (including resize).
fn handle_input(
    state: &mut UiState,
    ctrl_tx: &UnboundedSender<Control>,
    ev: Event,
) -> InputOutcome {
    if state.view == View::Sessions && !state.quit_confirm && state.splash.is_none() {
        let delta = match &ev {
            Event::Key(k) if k.kind == KeyEventKind::Press => match k.code {
                KeyCode::Left | KeyCode::Right if !state.sessions.is_empty() => {
                    let index = state.sessions_selected.unwrap_or(state.sessions.len() - 1);
                    state.sessions_selected = Some(if k.code == KeyCode::Left {
                        index.saturating_sub(1)
                    } else {
                        (index + 1).min(state.sessions.len() - 1)
                    });
                    Some(0)
                }
                KeyCode::Up => Some(1),
                KeyCode::Down => Some(-1),
                KeyCode::PageUp => Some(10),
                KeyCode::PageDown => Some(-10),
                KeyCode::End => {
                    state.sessions_scroll = 0;
                    Some(0)
                }
                _ => None,
            },
            Event::Mouse(m) => match m.kind {
                MouseEventKind::ScrollUp => Some(3),
                MouseEventKind::ScrollDown => Some(-3),
                _ => None,
            },
            _ => None,
        };
        if let Some(delta) = delta {
            state.sessions_scroll = state.sessions_scroll.saturating_add_signed(delta);
            state.dirty = true;
            return InputOutcome::Continue;
        }
    }
    match ev {
        Event::Key(k) if k.kind == KeyEventKind::Press => {
            // During the intro, any key but quit skips the kitsune to the cockpit.
            if state.splash.is_some() && k.code != KeyCode::Char('q') {
                state.end_splash();
                return InputOutcome::Continue;
            }
            // Quit popup owns the keyboard while open.
            if state.quit_confirm {
                match k.code {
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
            match k.code {
                KeyCode::Char('q') => {
                    state.quit_confirm = true;
                    state.dirty = true;
                }
                KeyCode::Esc => {
                    if state.view == View::Deliverable
                        && state.deliverable.focus == DeliverableFocus::Patch
                    {
                        state.deliverable.focus = DeliverableFocus::Tree;
                        state.dirty = true;
                    } else {
                        state.focus_live_phase();
                    }
                }
                KeyCode::End => state.focus_live_phase(),
                KeyCode::Char('j') => state.move_phase_focus(1),
                KeyCode::Char('k') => state.move_phase_focus(-1),
                KeyCode::Char('d') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                    if state.view == View::Cockpit {
                        state.scroll_body(state.body_page() / 2);
                    }
                }
                KeyCode::Char('u') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                    if state.view == View::Cockpit {
                        state.scroll_body(-(state.body_page() / 2));
                    }
                }
                KeyCode::Char('p') if state.drive == DriveUi::Stopped => {
                    state.preparation_queued = true;
                    state.dirty = true;
                    let _ = ctrl_tx.send(Control::Prepare);
                }
                KeyCode::Char('x') => {
                    if state.drive == DriveUi::Live {
                        let _ = ctrl_tx.send(Control::Abort);
                    }
                }
                KeyCode::Char('r') => {
                    if state.drive == DriveUi::Stopped {
                        let _ = ctrl_tx.send(Control::Resume);
                    }
                }
                KeyCode::Char('w') => {
                    state.cycle_view();
                }
                KeyCode::Char('t') => {
                    if state.splash.is_some() {
                        state.end_splash();
                    }
                    state.switch_theme();
                }
                KeyCode::Tab if state.view == View::Deliverable => {
                    state.deliverable.toggle_focus();
                    state.dirty = true;
                }
                KeyCode::Up => {
                    if state.view == View::Deliverable {
                        match state.deliverable.focus {
                            DeliverableFocus::Tree => state.deliverable_move(-1),
                            DeliverableFocus::Patch => state.deliverable_scroll_patch(-1),
                        }
                    } else {
                        state.move_phase_focus(-1);
                    }
                }
                KeyCode::Down => {
                    if state.view == View::Deliverable {
                        match state.deliverable.focus {
                            DeliverableFocus::Tree => state.deliverable_move(1),
                            DeliverableFocus::Patch => state.deliverable_scroll_patch(1),
                        }
                    } else {
                        state.move_phase_focus(1);
                    }
                }
                KeyCode::Left => {
                    if state.view == View::Deliverable
                        && state.deliverable.focus == DeliverableFocus::Patch
                    {
                        state.deliverable_scroll_patch_x(-4);
                    } else {
                        state.scroll_stream_x(-4);
                    }
                }
                KeyCode::Right => {
                    if state.view == View::Deliverable
                        && state.deliverable.focus == DeliverableFocus::Patch
                    {
                        state.deliverable_scroll_patch_x(4);
                    } else {
                        state.scroll_stream_x(4);
                    }
                }
                KeyCode::PageUp => {
                    if state.view == View::Deliverable {
                        match state.deliverable.focus {
                            DeliverableFocus::Tree => state.deliverable_move(-10),
                            DeliverableFocus::Patch => state.deliverable_scroll_patch(-20),
                        }
                    } else {
                        state.scroll_body(-state.body_page());
                    }
                }
                KeyCode::PageDown => {
                    if state.view == View::Deliverable {
                        match state.deliverable.focus {
                            DeliverableFocus::Tree => state.deliverable_move(10),
                            DeliverableFocus::Patch => state.deliverable_scroll_patch(20),
                        }
                    } else {
                        state.scroll_body(state.body_page());
                    }
                }
                KeyCode::Enter if state.view == View::Deliverable => {
                    state.sync_deliverable_selection();
                    if matches!(
                        state
                            .deliverable
                            .current_row(DeliverableState::proving_runs(&state.ledger).len()),
                        Some(TreeRow::File(_))
                    ) {
                        state.deliverable.focus = DeliverableFocus::Patch;
                        state.dirty = true;
                    }
                }
                _ => {}
            }
        }
        Event::Mouse(m) => match state.handle_mouse(m) {
            MouseOutcome::Prepare => {
                state.preparation_queued = true;
                state.dirty = true;
                let _ = ctrl_tx.send(Control::Prepare);
            }
            MouseOutcome::Quit => {
                let _ = ctrl_tx.send(Control::Quit);
                return InputOutcome::Quit;
            }
            MouseOutcome::Abort => {
                let _ = ctrl_tx.send(Control::Abort);
            }
            MouseOutcome::Resume => {
                let _ = ctrl_tx.send(Control::Resume);
            }
            MouseOutcome::Consumed | MouseOutcome::None => {}
        },
        Event::Resize(_, _) => {
            state.dirty = true;
        }
        _ => {}
    }
    InputOutcome::Continue
}

/// Why the cockpit closed. Preparation is requested only at a phase boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Quit,
    Prepare,
}

pub async fn run(cfg: RunConfig, connector: Box<dyn AgentConnector>) -> Result<Exit> {
    let hour = resolve_theme_hour(cfg.theme);
    let mut cfg = cfg;
    cfg.theme = Some(hour);

    let sup = Supervisor::new(cfg.clone(), connector);

    let (ev_tx, mut ev_rx) = tokio::sync::mpsc::channel(PROGRESS_CHANNEL_CAP);
    let (ctrl_tx, ctrl_rx) = unbounded_channel::<Control>();
    let drive = tokio::spawn(sup.drive(ctrl_rx, ev_tx));

    let (input_tx, mut input_rx) = unbounded_channel::<Event>();
    let (deliv_tx, mut deliv_rx) = unbounded_channel::<DeliverableMsg>();
    let quit = Arc::new(AtomicBool::new(false));
    let input_thread = spawn_input(input_tx, quit.clone());

    let mut terminal = ratatui::init();
    // Always-on mouse capture for the TUI session (reframe-only clicks; ADR-0008).
    execute!(std::io::stdout(), EnableMouseCapture)?;
    let mut state = UiState::new(cfg).with_deliverable_tx(deliv_tx);
    // Raise The Kitsune intro (live path only — never in headless/tests).
    state.arm_intro();
    // Adaptive FPS: ~15 while streaming, ~5 while quietly waiting (ADR-0034).
    let mut tick = tokio::time::interval(Duration::from_millis(FRAME_MS));
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);

    let mut outcome = Exit::Quit;
    let res: Result<()> = 'main: loop {
        if state.preparation_queued && drive.is_finished() {
            outcome = Exit::Prepare;
            break Ok(());
        }
        let frame_ms = state.frame_ms();
        // Recreate the interval when the budget changes so quiet waits don't
        // keep waking at 30 Hz.
        if tick.period() != Duration::from_millis(frame_ms) {
            tick = tokio::time::interval(Duration::from_millis(frame_ms));
            tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
        }

        // Soften CPU while quietly waiting: refresh wait status at quiet FPS only.
        let animating = state.needs_anim();

        // ── Draw when dirty or animating; rate-cap while coalescing ──
        if state.dirty || animating {
            let since = state.last_draw.elapsed();
            if since < Duration::from_millis(frame_ms) {
                // Too soon for another paint: wait out the remainder while draining
                // streamed progress (and still accepting input for snappy keys).
                let wait = Duration::from_millis(frame_ms) - since;
                tokio::select! {
                    _ = tokio::time::sleep(wait) => {}
                    Some(ev) = ev_rx.recv() => {
                        drain_supervisor(&mut state, &mut ev_rx, ev);
                    }
                    Some(ev) = input_rx.recv() => {
                        if matches!(handle_input(&mut state, &ctrl_tx, ev), InputOutcome::Quit) {
                            break 'main Ok(());
                        }
                    }
                    Some(msg) = deliv_rx.recv() => {
                        state.apply_deliverable_msg(msg);
                    }
                }
                while let Ok(ev) = ev_rx.try_recv() {
                    state.apply_event(ev);
                }
                while let Ok(msg) = deliv_rx.try_recv() {
                    state.apply_deliverable_msg(msg);
                }
            }

            let now = Instant::now();
            let dt: FxDuration = now.duration_since(state.last_draw).into();
            state.last_draw = now;
            state.dirty = false;
            if let Err(e) = terminal.draw(|f| ui(f, &mut state, dt)) {
                break 'main Err(e.into());
            }
        }

        // ── Wait for the next wake reason ─────────────────────────────────────
        if animating || state.quiet_waiting() || state.preparation_queued {
            tokio::select! {
                _ = tick.tick() => {
                    if state.quiet_waiting() {
                        state.dirty = true; // refresh wait status at quiet FPS
                    }
                }
                Some(ev) = ev_rx.recv() => {
                    drain_supervisor(&mut state, &mut ev_rx, ev);
                }
                Some(ev) = input_rx.recv() => {
                    if matches!(handle_input(&mut state, &ctrl_tx, ev), InputOutcome::Quit) {
                        break 'main Ok(());
                    }
                }
                Some(msg) = deliv_rx.recv() => {
                    state.apply_deliverable_msg(msg);
                }
            }
        } else {
            // Settled idle — no tick; park until supervisor, input, or deliverable load.
            tokio::select! {
                Some(ev) = ev_rx.recv() => {
                    drain_supervisor(&mut state, &mut ev_rx, ev);
                }
                Some(ev) = input_rx.recv() => {
                    if matches!(handle_input(&mut state, &ctrl_tx, ev), InputOutcome::Quit) {
                        break 'main Ok(());
                    }
                }
                Some(msg) = deliv_rx.recv() => {
                    state.apply_deliverable_msg(msg);
                }
            }
        }
    };

    quit.store(true, Ordering::Relaxed);
    let _ = input_thread.join();
    ratatui::restore();
    let _ = execute!(std::io::stdout(), DisableMouseCapture);
    drive.abort();
    res.map(|()| outcome)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyEvent;

    fn test_cfg() -> RunConfig {
        cfg_for("claude")
    }

    fn cfg_in(dir: &std::path::Path) -> RunConfig {
        let mut cfg = test_cfg();
        cfg.working_folder = dir.to_path_buf();
        cfg.repo = dir.to_path_buf();
        cfg
    }

    fn write_backlog(dir: &std::path::Path, heading: &str) {
        std::fs::write(dir.join("BACKLOG.md"), format!("{heading}\n")).unwrap();
    }

    fn cfg_for(agent: &str) -> RunConfig {
        RunConfig::for_tests(agent)
    }

    fn cfg_swarm() -> RunConfig {
        let mut cfg = test_cfg();
        cfg.swarm.enabled = true;
        cfg
    }

    fn arm_live_swarm(s: &mut UiState, id: &str) {
        s.cur_phase = Some(id.into());
        s.phases = vec![Phase {
            id: id.into(),
            title: "swarm".into(),
            status: PhaseStatus::Building,
            gated: false,
            strategy: BuildStrategy::Swarm,
            ..Default::default()
        }];
        s.rail_reset();
    }

    fn progress(event: ProgressEvent) -> SupervisorEvent {
        SupervisorEvent::Progress {
            worker: None,
            event,
        }
    }

    fn worker_progress(id: &str, event: ProgressEvent) -> SupervisorEvent {
        SupervisorEvent::Progress {
            worker: Some(id.into()),
            event,
        }
    }

    fn work_items(ids: &[&str]) -> Vec<WorkItem> {
        ids.iter()
            .map(|id| WorkItem {
                id: (*id).into(),
                title: format!("{id} slice"),
            })
            .collect()
    }

    #[test]
    fn tokens_format_compactly() {
        assert_eq!(fmt_tokens(0), "0");
        assert_eq!(fmt_tokens(950), "950");
        assert_eq!(fmt_tokens(18_000), "18.0k");
        assert_eq!(fmt_tokens(1_200_000), "1.2M");
    }

    #[test]
    fn iter_max_renders_infinity_when_unbounded() {
        assert_eq!(fmt_iter_max(None), "∞");
        assert_eq!(fmt_iter_max(Some(3)), "3");
    }

    #[test]
    fn context_ratio_clamps_to_unit() {
        assert_eq!(ctx_ratio(0, 0), 0.0); // no window known yet
        assert_eq!(ctx_ratio(100, 200), 0.5);
        assert_eq!(ctx_ratio(300, 200), 1.0); // never exceeds full — LineGauge would panic
    }

    #[test]
    fn context_colour_degrades_green_to_red() {
        assert_eq!(
            ctx_color(&YORU, 0.0),
            Color::Rgb(YORU.gauge_lo.0, YORU.gauge_lo.1, YORU.gauge_lo.2)
        );
        assert_eq!(
            ctx_color(&YORU, CTX_WARN),
            Color::Rgb(YORU.gauge_mid.0, YORU.gauge_mid.1, YORU.gauge_mid.2)
        );
        assert_eq!(
            ctx_color(&YORU, 1.0),
            Color::Rgb(YORU.gauge_hi.0, YORU.gauge_hi.1, YORU.gauge_hi.2)
        );
    }

    #[test]
    fn short_model_strips_config_and_caps() {
        // cursor packs config into the id — the gauge title shows just the bare name.
        assert_eq!(
            short_model("claude-sonnet-4-6[thinking=true,context=200k,effort=medium]"),
            "claude-sonnet-4-6"
        );
        // a short id passes through untouched.
        assert_eq!(short_model("opus"), "opus");
        // a pathologically long bare id is capped with an ellipsis.
        let out = short_model(&"a".repeat(40));
        assert!(out.chars().count() <= 28);
        assert!(out.ends_with('…'));
    }

    #[test]
    fn usage_drives_the_gauge_off_stream() {
        let mut s = UiState::new(test_cfg());
        s.log.clear();
        s.apply_event(progress(ProgressEvent::Model("opus".into())));
        s.apply_event(progress(ProgressEvent::Usage {
            used: 120_000,
            size: 200_000,
        }));
        // The gauge tracks the live window…
        assert_eq!(s.ctx_used, 120_000);
        assert_eq!(s.ctx_size, 200_000);
        assert!(s.ctx_seen);
        assert_eq!(s.ctx_model.as_deref(), Some("opus"));
        // …and usage never becomes a stream line (only the model entry was pushed).
        assert_eq!(s.log.len(), 1);
    }

    #[test]
    fn model_switch_resets_the_gauge() {
        let mut s = UiState::new(test_cfg());
        s.apply_event(progress(ProgressEvent::Model("opus".into())));
        s.apply_event(progress(ProgressEvent::ContextWindow { size: 200_000 }));
        s.apply_event(progress(ProgressEvent::Usage {
            used: 180_000,
            size: 200_000,
        }));
        s.apply_event(progress(ProgressEvent::Model("sonnet".into())));
        // A new model means a fresh window: the bar starts over.
        assert_eq!(s.ctx_model.as_deref(), Some("sonnet"));
        assert_eq!(s.ctx_used, 0);
        assert_eq!(s.ctx_size, 0);
        assert_eq!(s.ctx_declared, 0);
        assert!(!s.ctx_seen);
        assert_eq!(s.ctx_shown, 0.0);
    }

    #[test]
    fn declared_window_without_live_usage() {
        // cursor declares its window (parsed from the model id) but streams no usage.
        let mut s = UiState::new(cfg_for("cursor"));
        s.apply_event(progress(ProgressEvent::Model(
            "claude-sonnet-4-6[context=200k]".into(),
        )));
        s.apply_event(progress(ProgressEvent::ContextWindow { size: 200_000 }));
        // The window is known (the denominator), but no live occupancy arrived…
        assert_eq!(s.ctx_declared, 200_000);
        assert!(!s.ctx_seen);
        // …so the gauge falls back to the declared window for its denominator.
        assert_eq!(s.effective_size(), 200_000);
    }

    #[test]
    fn gauge_names_the_agent_when_it_streams_no_usage() {
        // A cursor frame: declared window, no usage_update — the gauge says so by name.
        let frame = render_with(cfg_for("cursor"), 90, 12, |s| {
            s.apply_event(SupervisorEvent::PhaseStarted {
                id: "P1".into(),
                title: "do it".into(),
            });
            s.apply_event(progress(ProgressEvent::Model(
                "claude-sonnet-4-6[context=200k]".into(),
            )));
            s.apply_event(progress(ProgressEvent::ContextWindow { size: 200_000 }));
        });
        eprintln!("\n{frame}");
        assert!(
            frame.contains("cursor sends no live usage"),
            "expected the agent-named no-live-usage note\n{frame}"
        );
        assert!(
            frame.contains("200.0k"),
            "expected the declared window\n{frame}"
        );
    }

    #[test]
    fn phase_start_clears_occupancy_but_keeps_known_window() {
        // OpenCode-style: usage arrives only at end-of-turn. After P0's usage_update,
        // P1 must not keep P0's fill, but should retain the window size as declared.
        let mut s = UiState::new(cfg_for("opencode"));
        s.apply_event(SupervisorEvent::PhaseStarted {
            id: "P0".into(),
            title: "scaffold".into(),
        });
        s.apply_event(progress(ProgressEvent::Model(
            "opencode/deepseek-v4-flash-free".into(),
        )));
        s.apply_event(progress(ProgressEvent::Usage {
            used: 35_709,
            size: 200_000,
        }));
        assert!(s.ctx_seen);
        assert_eq!(s.ctx_used, 35_709);

        s.apply_event(SupervisorEvent::PhaseStarted {
            id: "P1".into(),
            title: "build".into(),
        });
        assert!(!s.ctx_seen);
        assert_eq!(s.ctx_used, 0);
        assert_eq!(s.ctx_size, 0);
        assert_eq!(s.ctx_declared, 200_000);
        assert_eq!(s.effective_size(), 200_000);
        assert_eq!(s.ctx_shown, 0.0);
    }

    #[test]
    fn gauge_shows_no_live_usage_after_phase_reset_with_known_window() {
        let frame = render_with(cfg_for("opencode"), 100, 12, |s| {
            s.apply_event(SupervisorEvent::PhaseStarted {
                id: "P0".into(),
                title: "scaffold".into(),
            });
            s.apply_event(progress(ProgressEvent::Usage {
                used: 35_709,
                size: 200_000,
            }));
            s.apply_event(SupervisorEvent::PhaseStarted {
                id: "P1".into(),
                title: "build".into(),
            });
        });
        eprintln!("\n{frame}");
        assert!(
            frame.contains("opencode sends no live usage"),
            "expected declared-window fallback after phase reset\n{frame}"
        );
        assert!(
            frame.contains("200.0k"),
            "expected carried-forward window size\n{frame}"
        );
        assert!(
            !frame.contains("awaiting usage"),
            "must not fall back to awaiting usage once the window is known\n{frame}"
        );
    }

    #[test]
    fn gauge_says_usage_at_turn_end_while_phase_runs_without_window() {
        // First OpenCode phase: no ContextWindow, no usage_update yet.
        let frame = render_with(cfg_for("opencode"), 90, 12, |s| {
            s.apply_event(SupervisorEvent::PhaseStarted {
                id: "P0".into(),
                title: "scaffold".into(),
            });
            s.apply_event(progress(ProgressEvent::Model(
                "opencode/deepseek-v4-flash-free".into(),
            )));
        });
        eprintln!("\n{frame}");
        assert!(
            frame.contains("usage at turn end"),
            "expected turn-end copy while a phase runs with no window yet\n{frame}"
        );
        assert!(
            !frame.contains("awaiting usage"),
            "awaiting usage is for idle, not an in-flight phase\n{frame}"
        );
    }

    #[test]
    fn view_cycles_with_w() {
        assert_eq!(View::Cockpit.next(), View::Sessions);
        assert_eq!(View::Sessions.next(), View::Deliverable);
        assert_eq!(View::Deliverable.next(), View::Cockpit);
    }

    #[test]
    fn proving_runs_filter_commit_made_only() {
        let rows = vec![
            RunRecord {
                phase: "P1".into(),
                agent: "a".into(),
                model: None,
                session_id: None,
                tokens: None,
                context_size: None,
                cost_usd: None,
                gate_passed: true,
                advanced: true,
                commit_made: false,
                head_before: None,
                head_after: None,
                recovery: None,
                ended_at_unix: 0,
                ..Default::default()
            },
            RunRecord {
                phase: "P2".into(),
                agent: "a".into(),
                model: None,
                session_id: None,
                tokens: None,
                context_size: None,
                cost_usd: None,
                gate_passed: false,
                advanced: false,
                commit_made: true,
                head_before: Some("aaa".into()),
                head_after: Some("bbb".into()),
                recovery: None,
                ended_at_unix: 1,
                ..Default::default()
            },
        ];
        let proving = DeliverableState::proving_runs(&rows);
        assert_eq!(proving.len(), 1);
        assert_eq!(proving[0].phase, "P2");
    }

    #[test]
    fn deliverable_view_renders_empty_without_panic() {
        let frame = render(80, 24, |s| {
            s.view = View::Deliverable;
        });
        assert!(
            frame.contains("deliverable") || frame.contains("proving"),
            "deliverable chrome missing\n{frame}"
        );
    }

    #[test]
    fn execution_locus_label_host_vs_sandbox() {
        assert_eq!(
            execution_locus_label(false, SandboxBackend::Docker, "yokai-koi"),
            "host"
        );
        assert_eq!(
            execution_locus_label(true, SandboxBackend::Docker, "yokai-koi"),
            "▣ sbx yokai-koi"
        );
        assert_eq!(
            execution_locus_label(true, SandboxBackend::Apple, "yokai-project"),
            "▣ apple yokai-project"
        );
    }

    #[test]
    fn header_shows_host_locus_by_default() {
        let frame = render(100, 24, |_| {});
        assert!(
            frame.contains("host"),
            "header should show host when not inner\n{frame}"
        );
    }

    #[test]
    fn age_formats_human() {
        assert_eq!(fmt_age(2), "just now");
        assert_eq!(fmt_age(45), "45s ago");
        assert_eq!(fmt_age(125), "2m ago");
        assert_eq!(fmt_age(7200), "2h ago");
        assert_eq!(fmt_age(172_800), "2d ago");
    }

    #[test]
    fn inline_bar_fills_proportionally() {
        // 0.5 of a 10-wide bar = 5 filled + 5 unfilled cells.
        let spans = inline_bar(&YORU, 0.5, 10);
        assert_eq!(spans[0].content.chars().count(), 5);
        assert_eq!(spans[1].content.chars().count(), 5);
        // clamped at the ends.
        assert_eq!(inline_bar(&YORU, 0.0, 8)[0].content.chars().count(), 0);
        assert_eq!(inline_bar(&YORU, 2.0, 8)[1].content.chars().count(), 0);
    }

    fn ledger_record(
        phase: &str,
        advanced: bool,
        tokens: Option<u64>,
        context_size: Option<u64>,
        ended_at_unix: u64,
    ) -> RunRecord {
        RunRecord {
            phase: phase.to_string(),
            agent: "claude".to_string(),
            model: Some("opus".to_string()),
            session_id: Some("s1".to_string()),
            tokens,
            context_size,
            cost_usd: Some(0.05),
            gate_passed: advanced,
            advanced,
            commit_made: advanced,
            head_before: None,
            head_after: None,
            recovery: None,
            ended_at_unix,
            ..Default::default()
        }
    }

    fn sess(
        phase: &str,
        act: Option<Act>,
        iter: Option<u32>,
        role: Option<&str>,
        tokens: Option<u64>,
        context_size: Option<u64>,
    ) -> SessionRecord {
        sess_model(phase, act, iter, role, "opus", tokens, context_size)
    }

    fn sess_model(
        phase: &str,
        act: Option<Act>,
        iter: Option<u32>,
        role: Option<&str>,
        model: &str,
        tokens: Option<u64>,
        context_size: Option<u64>,
    ) -> SessionRecord {
        SessionRecord {
            phase: phase.to_string(),
            act,
            iter,
            role: role.map(str::to_string),
            agent: "claude".to_string(),
            model: Some(model.to_string()),
            session_id: Some(format!("{phase}-{act:?}-{iter:?}-{role:?}-{model}")),
            tokens,
            context_size,
            cost_usd: Some(0.01),
            is_error: false,
            work_item: None,
            work_title: None,
            ended_at_unix: 1,
        }
    }

    #[test]
    fn reused_session_projects_latest_occupancy_without_rewriting_history() {
        let mut s = UiState::new(test_cfg());
        let mut plan = sess("P0", Some(Act::Plan), None, None, Some(100), Some(1000));
        plan.session_id = Some("ses_coder_12345678".into());
        s.push_session(plan.clone());
        s.open_session(None, "claude".into(), "ses_coder_12345678".into(), true);
        assert_eq!(s.ctx_used, 100);
        s.apply_event(SupervisorEvent::Progress {
            worker: None,
            event: ProgressEvent::Usage {
                used: 600,
                size: 1000,
            },
        });
        assert_eq!(s.record_reading(&plan), (Some(600), Some(1000)));
        assert_eq!(s.sessions[0].tokens, Some(100));
        s.open_session(None, "claude".into(), "ses_judge_abcdefgh".into(), false);
        assert!(!s.ctx_seen);
        s.open_session(None, "claude".into(), "ses_coder_12345678".into(), true);
        assert_eq!(s.ctx_used, 600);
        s.apply_event(SupervisorEvent::Progress {
            worker: None,
            event: ProgressEvent::Usage {
                used: 200,
                size: 1000,
            },
        });
        assert_eq!(s.record_reading(&plan), (Some(200), Some(1000)));
        assert!(s
            .session_column("claude", plan.session_id.as_deref(), None)
            .contains("…12345678"));
    }

    #[test]
    fn session_id_suffixes_expand_on_collision_and_recovery_labels_are_explicit() {
        let a = "ses_a12345678";
        let b = "ses_b12345678";
        assert_ne!(
            short_session_id(a, [a, b].into_iter()),
            short_session_id(b, [a, b].into_iter())
        );
        for (role, label) in [
            ("repair", "Repair"),
            ("diagnose", "Diagnose"),
            ("fix", "Fix"),
        ] {
            assert_eq!(
                sess("P0", None, None, Some(role), None, None).turn_label(),
                label
            );
        }
    }

    #[test]
    fn sessions_view_groups_every_turn_under_its_phase() {
        let now = ledger::now_unix();
        let frame = render(110, 18, |s| {
            s.view = View::Sessions;
            s.phases = vec![Phase {
                id: "P0".into(),
                title: "scaffold".into(),
                status: PhaseStatus::Done,
                gated: false,
                strategy: BuildStrategy::Plain,
                ..Default::default()
            }];
            // The phase's rollup outcome/age come from the ledger row.
            s.ledger = vec![ledger_record(
                "P0",
                true,
                Some(120_000),
                Some(200_000),
                now.saturating_sub(125),
            )];
            // Every turn the phase spawned — Plan, Build (coder + judge), Seal —
            // each its own session, not collapsed into one phase row.
            s.sessions = vec![
                sess(
                    "P0",
                    Some(Act::Plan),
                    None,
                    None,
                    Some(40_000),
                    Some(200_000),
                ),
                // coder: used + window ⇒ a real 60% bar.
                sess(
                    "P0",
                    Some(Act::Build),
                    Some(1),
                    Some("coder"),
                    Some(120_000),
                    Some(200_000),
                ),
                // judge: its own session, no live usage ⇒ "— / 200.0k", no fake 0 %.
                sess(
                    "P0",
                    Some(Act::Build),
                    Some(1),
                    Some("judge"),
                    None,
                    Some(200_000),
                ),
                sess(
                    "P0",
                    Some(Act::Seal),
                    None,
                    None,
                    Some(30_000),
                    Some(200_000),
                ),
            ];
        });
        eprintln!("\n{frame}");
        // A phase header that rolls the turns up…
        for needle in ["sessions", "P0", "scaffold", "4 sessions", "ago"] {
            assert!(
                frame.contains(needle),
                "sessions frame missing {needle:?}\n{frame}"
            );
        }
        // …with every spawned turn nested beneath it, the judge turn included.
        for needle in [
            "Plan",
            "Build · iter 1 · coder",
            "Build · iter 1 · judge",
            "Seal",
        ] {
            assert!(
                frame.contains(needle),
                "sessions frame missing nested turn {needle:?}\n{frame}"
            );
        }
        // A coherent per-session bar (coder 120k/200k = 60%) and the judge's
        // window-only stat (no live usage), proving each turn carries its own window.
        assert!(frame.contains("60%"), "expected the coder 60% bar\n{frame}");
        assert!(
            frame.contains("— / 200.0k"),
            "expected the judge window-only stat\n{frame}"
        );
        assert!(
            frame.contains('━') && frame.contains('─'),
            "expected bar glyphs\n{frame}"
        );
    }

    #[test]
    fn sessions_view_shows_the_running_phase_live() {
        let frame = render(110, 16, |s| {
            s.view = View::Sessions;
            s.phases = vec![Phase {
                id: "P2".into(),
                title: "wire it".into(),
                status: PhaseStatus::Building,
                gated: false,
                strategy: BuildStrategy::Plain,
                ..Default::default()
            }];
            s.running = Some("P2".into());
            s.cur_act = Some(Act::Build);
            s.cur_iter = Some((2, Some(3)));
            // The first iteration's coder turn already recorded; the second is in flight.
            s.sessions = vec![sess(
                "P2",
                Some(Act::Build),
                Some(1),
                Some("coder"),
                Some(50_000),
                Some(200_000),
            )];
            // Live gauge data for the in-flight turn.
            s.ctx_seen = true;
            s.ctx_used = 90_000;
            s.ctx_size = 200_000;
        });
        eprintln!("\n{frame}");
        assert!(
            frame.contains("[building] P2 - wire it")
                || frame.contains("P2 — wire it")
                || frame.contains("P2 - wire it"),
            "missing running phase header\n{frame}"
        );
        // The header counts the in-flight turn (1 recorded + 1 live) and reads live.
        assert!(
            frame.contains("2 sessions"),
            "running count should include the in-flight turn\n{frame}"
        );
        assert!(
            frame.contains("live"),
            "running phase header should read live\n{frame}"
        );
        // The recorded coder turn and the live in-flight row both show.
        assert!(
            frame.contains("Build · iter 1 · coder"),
            "missing the recorded turn\n{frame}"
        );
        assert!(
            frame.contains("Build · iter 2 (running)"),
            "missing the live in-flight row\n{frame}"
        );
    }

    #[test]
    fn rail_colour_tracks_the_act() {
        assert_eq!(act_color(&YORU, None), YORU.turn);
        assert_eq!(act_color(&YORU, Some(Act::Plan)), YORU.plan);
        assert_eq!(act_color(&YORU, Some(Act::Build)), YORU.build);
        assert_eq!(act_color(&YORU, Some(Act::Seal)), YORU.seal);
    }

    #[test]
    fn gradient_spans_one_per_char() {
        let spans = gradient_spans("yokai", YORU.grad_a, YORU.grad_b, Modifier::BOLD);
        assert_eq!(spans.len(), 5);
    }

    #[test]
    fn theme_cycles_through_the_registry_with_t() {
        let mut s = UiState::new(test_cfg());
        assert_eq!(s.theme_idx, 0);
        assert_eq!(s.target_theme().name, "terminal"); // default
        s.switch_theme();
        assert_eq!(s.target_theme().name, "yoru");
        s.switch_theme();
        assert_eq!(s.target_theme().name, "hiru");
        s.switch_theme(); // wraps back to the first theme
        assert_eq!(s.theme_idx, 0);
        assert_eq!(s.target_theme().name, "terminal");
    }

    #[test]
    fn theme_switch_snaps_immediately() {
        let mut s = UiState::new(test_cfg());
        s.anims.clear();
        assert_eq!(s.theme().bg, TERMINAL.bg);
        s.switch_theme(); // terminal → yoru
        assert_eq!(s.theme().bg, YORU.bg);
        assert_eq!(s.target_theme().name, "yoru");
        assert!(
            !s.needs_anim(),
            "theme snap must not keep the anim tick alive"
        );
    }

    #[test]
    fn resolve_theme_hour_defaults_to_terminal() {
        assert_eq!(resolve_theme_hour(None), ThemeHour::Terminal);
        assert_eq!(resolve_theme_hour(Some(ThemeHour::Yoru)), ThemeHour::Yoru);
    }

    #[test]
    fn terminal_theme_uses_reset_and_named_ansi() {
        assert_eq!(TERMINAL.bg, Color::Reset);
        assert_eq!(TERMINAL.agent, Color::Reset);
        assert_eq!(act_color(&TERMINAL, Some(Act::Plan)), Color::LightBlue);
        assert_eq!(act_color(&TERMINAL, Some(Act::Build)), Color::Yellow);
        assert_eq!(act_color(&TERMINAL, Some(Act::Seal)), Color::LightGreen);
        assert_eq!(ctx_color(&TERMINAL, 0.0), Color::Green);
        assert_eq!(ctx_color(&TERMINAL, CTX_WARN), Color::Yellow);
        assert_eq!(ctx_color(&TERMINAL, 1.0), Color::Red);
        assert_eq!(
            highlight_add_del_bg(&TERMINAL),
            (Color::Reset, Color::Reset)
        );
        assert_eq!(mascot::void_for(ThemeHour::Terminal), Color::Reset);
        assert!(ThemeHour::Terminal.is_terminal());
    }

    #[test]
    fn terminal_theme_paints_reset_ground_and_keeps_kitsune_rgb() {
        use ratatui::layout::Position;
        use ratatui::{backend::TestBackend, Terminal};
        let (w, h) = (70u16, 16u16);
        let mut state = UiState::new(test_cfg());
        state.theme_idx = theme_idx_for(ThemeHour::Terminal);
        state.apply_event(SupervisorEvent::PhaseStarted {
            id: "P1".into(),
            title: "match the term".into(),
        });
        state.apply_event(progress(ProgressEvent::AgentText(
            "hello from the terminal theme.\n".into(),
        )));
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| ui(f, &mut state, FxDuration::from_millis(5000)))
            .unwrap();
        let buf = term.backend().buffer();
        let reset_bg = (0..h).any(|y| {
            (0..w).any(|x| buf.cell(Position::new(x, y)).map(|c| c.bg) == Some(Color::Reset))
        });
        assert!(
            reset_bg,
            "terminal theme must leave the emulator background"
        );
        let hour_void = (0..h).any(|y| {
            (0..w).any(|x| {
                matches!(
                    buf.cell(Position::new(x, y)).map(|c| c.bg),
                    Some(bg) if bg == YORU.bg || bg == HIRU.bg
                )
            })
        });
        assert!(
            !hour_void,
            "terminal cockpit must not paint an hour void over the emulator"
        );
    }

    #[test]
    fn terminal_splash_keeps_kitsune_blood_on_reset_void() {
        use ratatui::layout::Position;
        use ratatui::{backend::TestBackend, Terminal};
        let (w, h) = (60u16, 30u16);
        let mut state = UiState::new(test_cfg());
        state.theme_idx = theme_idx_for(ThemeHour::Terminal);
        state.arm_intro();
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| ui(f, &mut state, FxDuration::from_millis(5000)))
            .unwrap();
        let buf = term.backend().buffer();
        let mut blood = false;
        let mut face = false;
        let mut reset_void = false;
        for y in 0..h {
            for x in 0..w {
                if let Some(c) = buf.cell(Position::new(x, y)) {
                    if c.bg == Color::Reset {
                        reset_void = true;
                    }
                    if matches!(c.fg, Color::Rgb(223, 74, 93))
                        || matches!(c.bg, Color::Rgb(223, 74, 93))
                    {
                        blood = true;
                    }
                    if matches!(c.fg, Color::Rgb(203, 197, 236))
                        || matches!(c.bg, Color::Rgb(203, 197, 236))
                    {
                        face = true;
                    }
                }
            }
        }
        assert!(
            reset_void,
            "terminal splash void is the emulator background"
        );
        assert!(blood, "kitsune blood markings stay branded RGB");
        assert!(face, "kitsune pale face stays branded RGB");
    }

    #[test]
    fn readable_ink_keeps_pills_legible() {
        // Bright pills (dark theme) take near-black ink; amber stays dark-ink even in
        // the light theme (its luminance is high); the light theme's blue pill flips to
        // near-white ink. So an act banner is always readable, whatever the palette.
        assert_eq!(readable_ink(YORU.build), Color::Rgb(17, 18, 28));
        assert_eq!(readable_ink(HIRU.build), Color::Rgb(247, 248, 250));
        assert_eq!(readable_ink(HIRU.plan), Color::Rgb(247, 248, 250));
    }

    #[test]
    fn needs_anim_is_false_when_settled() {
        let mut s = UiState::new(test_cfg());
        // Drop the intro coalesce queued by `new`.
        s.anims.clear();
        s.ctx_shown = 0.0;
        s.ctx_used = 0;
        s.ctx_size = 0;
        assert!(
            !s.needs_anim(),
            "settled idle must not request a frame tick"
        );
        s.anims.push(Anim {
            target: FxTarget::Full,
            fx: fx::coalesce((100, Interpolation::Linear)),
        });
        assert!(s.needs_anim(), "splash coalesce keeps the anim tick alive");
        s.anims.clear();
        s.arm_intro();
        assert!(s.needs_anim(), "armed splash needs frames");
    }

    #[test]
    fn short_terminal_keeps_chrome_to_four_rows() {
        let small = chrome(Rect::new(0, 0, 80, 24), true);
        let used = small.header + small.context + small.rail + small.footer;
        assert_eq!(used, 4, "80x24 gives the stream the rest of the rows");
        assert!(!small.boxed);
        let tall = chrome(Rect::new(0, 0, 100, 40), true);
        assert!(tall.boxed);
        assert!(tall.header + tall.context + tall.rail + tall.footer < 14);
        let sessions = chrome(Rect::new(0, 0, 80, 24), false);
        assert_eq!(sessions.rail, 0);
    }

    #[test]
    fn cockpit_names_the_driver_and_the_method() {
        let frame = render(100, 24, |s| {
            s.cur_phase = Some("P4".into());
            s.status = "running".into();
        });
        assert!(frame.contains("junji"), "method mark\n{frame}");
        assert!(frame.contains("driver"), "driver role\n{frame}");
        assert!(frame.contains("method"), "method role\n{frame}");
        assert!(frame.contains("P4"), "live phase is junji's unit\n{frame}");
        assert!(frame.contains("yokai"), "wordmark\n{frame}");
    }

    #[test]
    fn cockpit_draws_at_narrow_ordinary_and_wide_sizes() {
        for (w, h) in [(40u16, 12), (80, 24), (120, 40)] {
            let frame = render(w, h, |s| {
                s.apply_event(SupervisorEvent::PhaseStarted {
                    id: "P1".into(),
                    title: "scale".into(),
                });
            });
            assert!(
                frame.contains("junji"),
                "{w}x{h} still names the method\n{frame}"
            );
            if (w, h) == (80, 24) {
                assert!(
                    frame.contains("claude"),
                    "80x24 keeps the driver agent\n{frame}"
                );
                assert!(
                    frame.contains("P1"),
                    "80x24 keeps the method phase\n{frame}"
                );
            }
            if (w, h) == (40, 12) {
                let header = frame.lines().next().unwrap_or("");
                assert!(
                    header.contains("claude"),
                    "40x12 header keeps the agent\n{header}\n{frame}"
                );
                assert!(
                    header.contains(" P1 ") || header.contains("· P1"),
                    "40x12 header keeps the phase\n{header}\n{frame}"
                );
                assert!(
                    header.contains("waiting on agent… (P1)"),
                    "40x12 header keeps the status\n{header}\n{frame}"
                );
            }
        }
    }

    #[test]
    fn boxed_context_gauge_does_not_repeat_its_title() {
        let frame = render(120, 40, |_| {});
        assert_eq!(
            frame.matches("context").count(),
            1,
            "the bordered gauge is the meter; the block title already says context\n{frame}"
        );
    }

    #[test]
    fn usage_snaps_context_gauge() {
        let mut s = UiState::new(test_cfg());
        s.anims.clear();
        s.apply_event(progress(ProgressEvent::Usage {
            used: 50,
            size: 100,
        }));
        assert!((s.ctx_shown - 0.5).abs() < f64::EPSILON);
        assert!(!s.needs_anim());
    }

    #[test]
    fn usage_does_not_reset_quiet_fps_timer() {
        let mut s = UiState::new(test_cfg());
        s.anims.clear();
        s.running = Some("P0".into());
        s.set_wait(WaitKind::Agent);
        s.last_progress = Instant::now() - QUIET_AFTER - Duration::from_millis(50);
        assert_eq!(s.frame_ms(), FRAME_MS_QUIET);
        assert!(s.quiet_waiting());
        for i in 0..5 {
            s.apply_event(progress(ProgressEvent::Usage {
                used: 10 + i,
                size: 100,
            }));
        }
        s.apply_event(progress(ProgressEvent::ContextWindow { size: 200_000 }));
        assert_eq!(
            s.frame_ms(),
            FRAME_MS_QUIET,
            "side-band usage must not re-arm streaming FPS"
        );
        assert!(s.quiet_waiting());
        assert_eq!(s.ctx_used, 14);
        assert_eq!(s.ctx_declared, 200_000);
        // Real stream progress re-arms the full streaming budget.
        s.apply_event(progress(ProgressEvent::AgentText("hi\n".into())));
        assert_eq!(s.frame_ms(), FRAME_MS);
        assert!(!s.quiet_waiting());
    }

    #[test]
    fn view_switch_snaps_without_extra_anims() {
        let mut s = UiState::new(test_cfg());
        s.anims.clear();
        let before = s.anims.len();
        s.cycle_view();
        assert_eq!(s.anims.len(), before);
        assert_eq!(s.view, View::Sessions);
    }

    #[test]
    fn stream_scroll_clears_follow_and_rearms_at_bottom() {
        let mut s = UiState::new(test_cfg());
        for i in 0..40 {
            s.push(Entry::Agent(format!("line {i}")));
        }
        s.stream_viewport_h = 10;
        assert!(s.stream_follow);
        // Pin as if a frame had followed to the bottom.
        let max = stream_line_count(&s).saturating_sub(10) as u16;
        s.stream_scroll = max;
        s.scroll_stream(-5);
        assert!(!s.stream_follow, "scrolling up leaves follow");
        assert_eq!(s.stream_scroll, max.saturating_sub(5));
        // Overshoot past the bottom — clamp and re-arm follow.
        s.scroll_stream(100);
        assert_eq!(s.stream_scroll, max);
        assert!(s.stream_follow, "reaching the bottom re-arms follow");
    }

    #[test]
    fn stream_scroll_clamps_to_content() {
        let mut s = UiState::new(test_cfg());
        s.push(Entry::Agent("only one".into()));
        s.stream_viewport_h = 20;
        s.stream_follow = false;
        s.stream_scroll = 99;
        s.scroll_stream(0);
        assert_eq!(s.stream_scroll, 0, "empty overflow clamps to 0");
        assert!(s.stream_follow, "already at bottom ⇒ follow");
    }

    #[test]
    fn stream_horizontal_scroll_does_not_clear_follow() {
        let mut s = UiState::new(test_cfg());
        s.push(Entry::Agent("x".repeat(200)));
        populate_hits(&mut s, 40, 16);
        assert!(s.stream_follow);
        s.scroll_stream_x(8);
        assert!(
            s.stream_scroll_x > 0,
            "long line must overflow horizontally"
        );
        assert!(s.stream_follow, "horizontal pan keeps follow");
        s.scroll_stream_x(10_000);
        assert_eq!(s.stream_scroll_x, stream_max_scroll_x(&s));
    }

    #[test]
    fn preparation_control_queues_without_abort_or_resume() {
        let mut state = UiState::new(test_cfg());
        assert!(press(&mut state, 'p').is_empty());
        assert!(!state.preparation_queued);
        state.apply_event(SupervisorEvent::Stopped("aborted".into()));
        assert_eq!(press(&mut state, 'p'), vec![Control::Prepare]);
        assert!(state.preparation_queued);
        let frame = render_with(test_cfg(), 120, 40, |state| {
            state.preparation_queued = true;
        });
        assert!(frame.contains("Setup queued"));
    }

    #[test]
    fn observed_tool_activity_replaces_the_waiting_label() {
        let mut state = UiState::new(test_cfg());
        state.apply_event(SupervisorEvent::PhaseStarted {
            id: "P1".into(),
            title: "Interface".into(),
        });
        state.apply_event(SupervisorEvent::Progress {
            worker: None,
            event: ProgressEvent::ToolCall {
                name: "read".into(),
                detail: "src/main.rs".into(),
            },
        });
        assert_eq!(state.status, "latest tool · read");
        state.apply_event(SupervisorEvent::Progress {
            worker: None,
            event: ProgressEvent::AgentText("Reviewing the result".into()),
        });
        assert_eq!(state.status, "receiving agent output");
    }

    #[test]
    fn spacious_cockpit_shows_the_run_map_and_unknown_usage() {
        let frame = render_with(test_cfg(), 160, 42, |state| {
            state.apply_event(SupervisorEvent::PhaseStarted {
                id: "P1".into(),
                title: "Interface".into(),
            });
            state.apply_event(SupervisorEvent::ActStarted { act: Act::Plan });
        });
        for label in [
            "Scope and approach",
            "Implement and verify",
            "Record the deliverable",
            "● active",
            "cost —",
            "tokens —",
        ] {
            assert!(frame.contains(label), "missing {label}: {frame}");
        }
    }

    #[test]
    fn session_history_navigation_does_not_scroll_the_agent_stream() {
        let mut state = UiState::new(test_cfg());
        state.view = View::Sessions;
        let (tx, _rx) = unbounded_channel();
        handle_input(
            &mut state,
            &tx,
            Event::Key(KeyEvent::new(KeyCode::PageUp, KeyModifiers::NONE)),
        );
        assert_eq!(state.sessions_scroll, 10);
        assert_eq!(state.stream_scroll, 0);
        handle_input(
            &mut state,
            &tx,
            Event::Key(KeyEvent::new(KeyCode::End, KeyModifiers::NONE)),
        );
        assert_eq!(state.sessions_scroll, 0);
    }

    #[test]
    fn quit_confirm_toggles_without_side_effects() {
        let mut s = UiState::new(test_cfg());
        assert!(!s.quit_confirm);
        s.quit_confirm = true;
        assert!(s.quit_confirm);
        s.quit_confirm = false;
        assert!(!s.quit_confirm);
        // Scroll keys must idle while the popup is open.
        for i in 0..30 {
            s.push(Entry::Agent(format!("l{i}")));
        }
        s.stream_viewport_h = 5;
        s.stream_scroll = 10;
        s.stream_follow = false;
        s.quit_confirm = true;
        s.scroll_stream(-3);
        assert_eq!(s.stream_scroll, 10, "scroll ignored while confirming quit");
        assert!(!s.stream_follow);
    }

    #[test]
    fn sessions_view_shows_recorded_model_and_window() {
        // A turn recorded with the ACP-reported id + its 1M window must render those
        // values — not invent a different size, and not invent a bar when size is None.
        let frame = render(110, 14, |s| {
            s.view = View::Sessions;
            s.phases = vec![Phase {
                id: "P1".into(),
                title: "ship it".into(),
                status: PhaseStatus::Done,
                gated: false,
                strategy: BuildStrategy::Plain,
                ..Default::default()
            }];
            s.ledger = vec![ledger_record(
                "P1",
                true,
                Some(500_000),
                Some(1_000_000),
                ledger::now_unix(),
            )];
            s.sessions = vec![sess_model(
                "P1",
                None,
                None,
                None,
                "opus[1m]",
                Some(500_000),
                Some(1_000_000),
            )];
        });
        eprintln!("\n{frame}");
        assert!(
            frame.contains("opus"),
            "expected the recorded model (short form)\n{frame}"
        );
        assert!(
            frame.contains("P1") && frame.contains("ship it"),
            "expected the phase label\n{frame}"
        );
        assert!(
            frame.contains("1.0M") || frame.contains("50%"),
            "expected the recorded 1M window / occupancy\n{frame}"
        );

        let bare = render(110, 14, |s| {
            s.view = View::Sessions;
            s.phases = vec![Phase {
                id: "P2".into(),
                title: "unknown window".into(),
                status: PhaseStatus::Done,
                gated: false,
                strategy: BuildStrategy::Plain,
                ..Default::default()
            }];
            s.sessions = vec![sess_model(
                "P2",
                None,
                None,
                None,
                "haiku",
                Some(12_000),
                None,
            )];
        });
        eprintln!("\n{bare}");
        assert!(
            bare.contains("haiku"),
            "expected the recorded model\n{bare}"
        );
        // No invented denominator when context_size is absent — only the dim "—"
        // occupancy placeholder from ctx_bar_spans.
        assert!(
            !bare.contains("200.0k") && !bare.contains("1.0M"),
            "must not invent a window size when context_size is None\n{bare}"
        );
    }

    #[test]
    fn quit_popup_renders_when_confirming() {
        let frame = render(80, 20, |s| {
            s.quit_confirm = true;
        });
        eprintln!("\n{frame}");
        assert!(frame.contains("quit"), "popup title missing\n{frame}");
        assert!(
            frame.contains("leave the run?"),
            "popup body missing\n{frame}"
        );
        assert!(frame.contains("[y]"), "confirm key missing\n{frame}");
        assert!(frame.contains("[n]"), "cancel key missing\n{frame}");
    }

    fn press(s: &mut UiState, c: char) -> Vec<Control> {
        let (tx, mut rx) = unbounded_channel();
        let ev = Event::Key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        handle_input(s, &tx, ev);
        let mut out = Vec::new();
        while let Ok(ctrl) = rx.try_recv() {
            out.push(ctrl);
        }
        out
    }

    #[test]
    fn stopped_chrome_shows_resume_not_stop() {
        let frame = render(100, 18, |s| {
            s.apply_event(SupervisorEvent::Stopped(
                "aborted — in-flight phase killed; [r] to resume".into(),
            ));
        });
        assert!(
            frame.contains("STOPPED"),
            "expected STOPPED chrome\n{frame}"
        );
        assert!(frame.contains("resume"), "expected resume chip\n{frame}");
        assert!(
            !frame.contains(" x "),
            "stop chip must hide while parked\n{frame}"
        );
        assert!(
            frame.contains("stopped"),
            "expected stopped footer\n{frame}"
        );
    }

    #[test]
    fn halt_chrome_hides_stop_and_resume() {
        let frame = render(100, 18, |s| {
            s.apply_event(SupervisorEvent::Halted("gate red after phase P0".into()));
        });
        assert!(frame.contains("HALT"), "expected HALT chrome\n{frame}");
        assert!(
            !frame.contains("resume"),
            "no resume on contract halt\n{frame}"
        );
        assert!(
            !frame.contains(" x "),
            "stop chip must hide after halt\n{frame}"
        );
    }

    #[test]
    fn live_footer_shows_stop() {
        let frame = render(100, 18, |s| {
            s.drive = DriveUi::Live;
        });
        assert!(frame.contains(" x "), "live run shows stop\n{frame}");
        assert!(!frame.contains(" r "), "live run hides resume\n{frame}");
    }

    #[test]
    fn x_aborts_only_while_live() {
        let mut s = UiState::new(test_cfg());
        assert_eq!(press(&mut s, 'x'), vec![Control::Abort]);
        s.drive = DriveUi::Stopped;
        assert!(press(&mut s, 'x').is_empty());
        s.drive = DriveUi::Halted;
        assert!(press(&mut s, 'x').is_empty());
    }

    #[test]
    fn r_resumes_only_while_stopped() {
        let mut s = UiState::new(test_cfg());
        assert!(press(&mut s, 'r').is_empty());
        s.drive = DriveUi::Stopped;
        assert_eq!(press(&mut s, 'r'), vec![Control::Resume]);
        s.drive = DriveUi::Halted;
        assert!(press(&mut s, 'r').is_empty());
    }

    #[test]
    fn resize_marks_dirty_so_idle_cockpit_redraws() {
        let mut s = UiState::new(test_cfg());
        s.dirty = false;
        let (tx, mut rx) = unbounded_channel();
        assert!(matches!(
            handle_input(&mut s, &tx, Event::Resize(120, 40)),
            InputOutcome::Continue
        ));
        assert!(s.dirty);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn stopped_event_sets_drive_ui() {
        let mut s = UiState::new(test_cfg());
        s.apply_event(SupervisorEvent::Stopped("aborted".into()));
        assert_eq!(s.drive, DriveUi::Stopped);
        assert!(s.status.starts_with("STOPPED"));
        s.apply_event(SupervisorEvent::PhaseStarted {
            id: "P0".into(),
            title: "t".into(),
        });
        assert_eq!(s.drive, DriveUi::Live);
    }

    fn populate_hits(s: &mut UiState, width: u16, height: u16) {
        use ratatui::{backend::TestBackend, Terminal};
        let mut term = Terminal::new(TestBackend::new(width, height)).unwrap();
        term.draw(|f| ui(f, s, FxDuration::from_millis(5000)))
            .unwrap();
    }

    fn click_rect(s: &mut UiState, r: Rect) -> Vec<Control> {
        let (tx, mut rx) = unbounded_channel();
        let ev = Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: r.x,
            row: r.y,
            modifiers: KeyModifiers::NONE,
        });
        handle_input(s, &tx, ev);
        let mut out = Vec::new();
        while let Ok(ctrl) = rx.try_recv() {
            out.push(ctrl);
        }
        out
    }

    #[test]
    fn footer_stop_chip_is_clickable_while_live() {
        let mut s = UiState::new(test_cfg());
        s.drive = DriveUi::Live;
        populate_hits(&mut s, 120, 18);
        let chip = s.hits.footer_action.expect("live footer shows stop");
        assert_eq!(click_rect(&mut s, chip), vec![Control::Abort]);
    }

    #[test]
    fn setup_and_quit_controls_remain_visible_and_clickable_at_eighty_columns() {
        let mut s = UiState::new(test_cfg());
        populate_hits(&mut s, 80, 24);
        assert_eq!(s.hits.footer_prepare, Rect::default());
        s.apply_event(SupervisorEvent::Stopped("aborted".into()));
        populate_hits(&mut s, 80, 24);
        let setup = s.hits.footer_prepare;
        assert!(setup.width >= 8);
        assert_eq!(click_rect(&mut s, setup), vec![Control::Prepare]);
        let quit = s.hits.footer_quit;
        assert!(quit.width >= 7);
        click_rect(&mut s, quit);
        assert!(s.quit_confirm);
    }

    #[test]
    fn footer_resume_chip_is_clickable_while_stopped() {
        let mut s = UiState::new(test_cfg());
        s.apply_event(SupervisorEvent::Stopped("aborted".into()));
        populate_hits(&mut s, 120, 18);
        let chip = s.hits.footer_action.expect("stopped footer shows resume");
        assert_eq!(click_rect(&mut s, chip), vec![Control::Resume]);
    }

    #[test]
    fn halt_footer_has_no_action_chip() {
        let mut s = UiState::new(test_cfg());
        s.apply_event(SupervisorEvent::Halted("gate red".into()));
        populate_hits(&mut s, 120, 18);
        assert!(s.hits.footer_action.is_none());
    }

    #[test]
    fn intro_is_off_by_default_and_armed_only_explicitly() {
        // The headless/test path constructs state directly and must never see the card.
        let mut s = UiState::new(test_cfg());
        assert!(s.splash.is_none(), "no intro unless `run` arms it");
        s.arm_intro();
        assert!(s.splash.is_some(), "arm_intro raises the title card");
    }

    #[test]
    fn ending_the_splash_hands_off_to_a_cockpit_coalesce() {
        let mut s = UiState::new(test_cfg());
        s.arm_intro();
        s.anims.clear(); // drop the intro coalesce queued by `new`
        s.end_splash();
        assert!(s.splash.is_none(), "the card lifts");
        assert!(
            matches!(s.anims.last(), Some(a) if matches!(a.target, FxTarget::Full)),
            "the cockpit materializes in with a full-frame coalesce"
        );
        // Idempotent: a second dismissal (deadline after a key) adds nothing.
        let n = s.anims.len();
        s.end_splash();
        assert_eq!(s.anims.len(), n);
    }

    #[test]
    fn reduced_motion_setting_is_explicit() {
        assert!(!reduced_motion_setting(None));
        assert!(!reduced_motion_setting(Some("")));
        assert!(!reduced_motion_setting(Some("0")));
        assert!(reduced_motion_setting(Some("1")));
        assert!(reduced_motion_setting(Some("true")));
        assert!(reduced_motion_setting(Some("yes")));
    }

    #[test]
    fn reduced_motion_skips_splash_and_coalesce() {
        assert!(
            intro_coalesce(true).is_empty(),
            "reduced motion must not queue the intro coalesce"
        );
        assert_eq!(intro_coalesce(false).len(), 1);
        let mut s = UiState::new(test_cfg());
        s.reduced_motion = true;
        s.anims = intro_coalesce(true);
        s.arm_intro();
        assert!(
            s.splash.is_none(),
            "reduced motion must not hold the cockpit behind a splash"
        );
        assert!(
            !s.needs_anim(),
            "reduced motion must not delay the cockpit for animation frames"
        );
        s.splash = Some(Instant::now() + Duration::from_millis(SPLASH_MS));
        s.end_splash();
        assert!(
            s.anims.is_empty(),
            "reduced motion must not coalesce over the cockpit"
        );
        assert!(!s.needs_anim());
    }

    #[test]
    fn hiru_theme_paints_a_light_ground_and_dark_text() {
        use ratatui::layout::Position;
        use ratatui::{backend::TestBackend, Terminal};
        let (w, h) = (70u16, 16u16);
        let mut state = UiState::new(test_cfg());
        state.theme_idx = theme_idx_for(ThemeHour::Hiru);
        state.apply_event(SupervisorEvent::PhaseStarted {
            id: "P1".into(),
            title: "make it pretty".into(),
        });
        state.apply_event(progress(ProgressEvent::AgentText(
            "Designing the hiru theme.\n".into(),
        )));
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| ui(f, &mut state, FxDuration::from_millis(5000)))
            .unwrap();
        let buf = term.backend().buffer();
        let painted_light = (0..h)
            .any(|y| (0..w).any(|x| buf.cell(Position::new(x, y)).map(|c| c.bg) == Some(HIRU.bg)));
        assert!(painted_light, "hiru theme must paint its light background");
        let dark_text = (0..h).any(|y| {
            (0..w).any(|x| {
                matches!(
                    buf.cell(Position::new(x, y)).map(|c| c.fg),
                    Some(Color::Rgb(r, g, b)) if r < 100 && g < 100 && b < 120
                )
            })
        });
        assert!(
            dark_text,
            "light theme must render dark, legible foreground text"
        );
    }

    #[test]
    fn stream_folds_act_context_and_separates_banners() {
        let mut s = UiState::new(test_cfg());
        s.log.clear();
        s.push(Entry::Phase {
            id: "P3".into(),
            title: "wire it".into(),
        });
        s.push(Entry::Act(Act::Build));
        s.push(Entry::Agent("hello".into()));
        let lines = build_stream(&YORU, &s, 40);
        // phase banner + (blank + act banner) + agent line = 4 (no leading blank).
        assert_eq!(lines.len(), 4);
    }

    /// Render a frame to a string of cell symbols, driving the live `ui` path
    /// (including the effects pass) headlessly. `dt` is large so one-shot effects
    /// complete and reveal their content.
    fn render(width: u16, height: u16, build: impl FnOnce(&mut UiState)) -> String {
        render_with(test_cfg(), width, height, build)
    }

    fn render_with(
        cfg: RunConfig,
        width: u16,
        height: u16,
        build: impl FnOnce(&mut UiState),
    ) -> String {
        use ratatui::layout::Position;
        use ratatui::{backend::TestBackend, Terminal};
        let mut state = UiState::new(cfg);
        build(&mut state);
        let mut term = Terminal::new(TestBackend::new(width, height)).unwrap();
        term.draw(|f| ui(f, &mut state, FxDuration::from_millis(5000)))
            .unwrap();
        let buf = term.backend().buffer();
        let mut out = String::new();
        for y in 0..height {
            for x in 0..width {
                if let Some(cell) = buf.cell(Position::new(x, y)) {
                    out.push_str(cell.symbol());
                }
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn renders_attributed_frame_without_panicking() {
        let frame = render(90, 30, |s| {
            s.apply_event(SupervisorEvent::PhaseStarted {
                id: "P3".into(),
                title: "wire the gate".into(),
            });
            s.apply_event(progress(ProgressEvent::Model("opus".into())));
            s.apply_event(progress(ProgressEvent::Usage {
                used: 124_000,
                size: 200_000,
            }));
            s.apply_event(SupervisorEvent::ActStarted { act: Act::Plan });
            s.apply_event(progress(ProgressEvent::Thought(
                "The gate sensors must compare stdout byte-for-byte.\n".into(),
            )));
            s.apply_event(progress(ProgressEvent::AgentText(
                "Reading METHOD and drafting the plan…\n".into(),
            )));
            s.apply_event(SupervisorEvent::ActStarted { act: Act::Build });
            s.apply_event(SupervisorEvent::IterationStarted { n: 2, max: Some(3) });
            s.apply_event(progress(ProgressEvent::ToolCall {
                name: "edit".into(),
                detail: "src/lib.rs".into(),
            }));
            s.apply_event(SupervisorEvent::SensorResult {
                name: "gate".into(),
                passed: false,
            });
            s.apply_event(SupervisorEvent::JudgeReviewed {
                blocking: 1,
                nits: 2,
            });
            s.apply_event(progress(ProgressEvent::AgentText(
                "Fixing the off-by-one in the parser.\n".into(),
            )));
        });
        // Dumped for manual inspection under `--nocapture`.
        eprintln!("\n{frame}");
        for needle in [
            "yokai",
            "phases",
            "agent",
            "P3",
            "PLAN",
            "BUILD",
            "iteration 2/3",
            "sensor gate",
            "judge",
            "wire the gate",
            "The gate sensors must compare",
            "context", // the live context-window gauge panel title
            "62%",     // 124k / 200k of the window, rendered in the gauge stats
        ] {
            assert!(frame.contains(needle), "frame missing {needle:?}\n{frame}");
        }
        // Reasoning renders as text, never the raw 💭 emoji.
        assert!(
            !frame.contains('💭'),
            "thoughts must render as text, not 💭\n{frame}"
        );
    }

    #[test]
    fn intro_shows_the_kitsune_and_holds_back_the_cockpit() {
        use ratatui::layout::Position;
        use ratatui::style::Color;
        use ratatui::{backend::TestBackend, Terminal};
        let (w, h) = (60u16, 30u16);
        let mut state = UiState::new(test_cfg());
        state.arm_intro(); // deadline is ~2.1s out, so one immediate frame is the card
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| ui(f, &mut state, FxDuration::from_millis(5000)))
            .unwrap();
        let buf = term.backend().buffer();

        let mut text = String::new();
        let mut half_blocks = 0usize;
        let mut blood = false;
        let mut face = false;
        for y in 0..h {
            for x in 0..w {
                if let Some(c) = buf.cell(Position::new(x, y)) {
                    text.push_str(c.symbol());
                    if c.symbol() == "▀" || c.symbol() == "▄" {
                        half_blocks += 1;
                    }
                    // Blood lacquer markings.
                    if matches!(c.fg, Color::Rgb(223, 74, 93))
                        || matches!(c.bg, Color::Rgb(223, 74, 93))
                    {
                        blood = true;
                    }
                    // Pale face (bone / face bright).
                    if matches!(c.fg, Color::Rgb(203, 197, 236))
                        || matches!(c.bg, Color::Rgb(203, 197, 236))
                    {
                        face = true;
                    }
                }
            }
        }
        eprintln!("\n{text}");
        assert!(half_blocks > 40, "the figure renders in half blocks");
        assert!(blood, "the kitsune's blood markings must show");
        assert!(face, "the kitsune's pale face must show");
        assert!(text.contains("y o k a i"), "the wordmark sits below");
        assert!(
            !text.contains("the sentinel stands watch"),
            "the splash has no tagline"
        );
        // The cockpit is held back — none of its chrome shows during the intro.
        for chrome in ["phases", "context", "autonomous"] {
            assert!(
                !text.contains(chrome),
                "cockpit chrome {chrome:?} must not show during the intro\n{text}"
            );
        }
    }

    #[test]
    fn phase_start_wipes_prior_agent_stream() {
        let mut s = UiState::new(test_cfg());
        s.push(Entry::Agent("old chatter".into()));
        s.cur = "partial".into();
        s.cur_thought = "thinking".into();
        s.apply_event(SupervisorEvent::PhaseStarted {
            id: "P1".into(),
            title: "next".into(),
        });
        assert!(
            s.log
                .iter()
                .all(|e| !matches!(&e.entry, Entry::Agent(t) if t == "old chatter")),
            "prior phase agent lines must leave RAM"
        );
        assert!(s.cur.is_empty() && s.cur_thought.is_empty());
        assert!(
            matches!(s.log.front(), Some(LogItem { entry: Entry::Phase { id, .. }, .. }) if id == "P1"),
            "new phase banner is the stream start"
        );
        assert_eq!(
            s.log_bytes,
            s.log.iter().map(LogItem::retained_bytes).sum::<usize>()
        );
    }

    #[test]
    fn stream_evicts_by_line_ceiling() {
        let mut s = UiState::new(test_cfg());
        for i in 0..(LOG_LINE_CAP + 50) {
            s.push(Entry::Agent(format!("l{i}")));
        }
        assert!(s.log.len() <= LOG_LINE_CAP);
        assert!(s.stream_budget_notified);
        assert!(
            s.log.iter().any(|e| matches!(
                &e.entry,
                Entry::Driver(m) if m.contains("memory budget")
            )),
            "first eviction notifies once"
        );
        assert_eq!(
            s.log_bytes,
            s.log.iter().map(LogItem::retained_bytes).sum::<usize>()
        );
    }

    #[test]
    fn stream_evicts_by_byte_budget() {
        let mut s = UiState::new(test_cfg());
        // A few oversized lines exceed the byte budget without hitting the line ceiling.
        let fat = "x".repeat(100 * 1024);
        for _ in 0..4 {
            s.push(Entry::Agent(fat.clone()));
        }
        assert!(s.log_bytes <= LOG_BYTE_BUDGET);
        assert!(s.log.len() < 4, "oldest fat lines must have been dropped");
        assert_eq!(
            s.log_bytes,
            s.log.iter().map(LogItem::retained_bytes).sum::<usize>()
        );
    }

    #[test]
    fn in_flight_cur_truncates_without_newline() {
        let mut s = UiState::new(test_cfg());
        let big = "y".repeat(CUR_BYTE_CAP + 4096);
        s.accumulate(&big);
        assert!(s.cur.len() <= CUR_BYTE_CAP);
        assert!(s.cur.ends_with('…'));
        assert!(s.log.is_empty(), "no newline ⇒ nothing flushed to the ring");
        // Further chunks are ignored once truncated.
        s.accumulate("more");
        assert!(s.cur.ends_with('…'));
        assert!(s.cur.len() <= CUR_BYTE_CAP);
    }

    #[test]
    fn sessions_ring_respects_cap() {
        let mut s = UiState::new(test_cfg());
        for i in 0..(SESSION_CAP + 20) {
            let mut rec = sess(&format!("P{i}"), None, None, None, None, None);
            rec.session_id = Some(format!("s{i}"));
            s.push_session(rec);
        }
        assert_eq!(s.sessions.len(), SESSION_CAP);
        assert_eq!(s.sessions[0].session_id.as_deref(), Some("s20"));
    }

    #[test]
    fn phase_rail_advances_through_happy_path() {
        let mut s = UiState::new(test_cfg());
        assert!(s.rail_muted);

        s.apply_event(SupervisorEvent::PhaseStarted {
            id: "P1".into(),
            title: "wire".into(),
        });
        assert!(!s.rail_muted);
        assert_eq!(s.rail_current, None);

        s.apply_event(SupervisorEvent::ActStarted { act: Act::Plan });
        assert_eq!(s.rail_current, Some(PhaseRailStation::Plan));
        assert_eq!(s.rail[0], PhaseRailMark::Current);

        s.apply_event(SupervisorEvent::ActStarted { act: Act::Build });
        assert_eq!(s.rail[0], PhaseRailMark::Done);

        s.apply_event(SupervisorEvent::IterationStarted { n: 1, max: Some(3) });
        assert_eq!(s.rail_current, Some(PhaseRailStation::Coder));
        assert_eq!(s.rail[1], PhaseRailMark::Current);
        assert_eq!(s.rail[2], PhaseRailMark::Upcoming);
        assert_eq!(s.rail[3], PhaseRailMark::Upcoming);

        let mut coder = sess("P1", Some(Act::Build), Some(1), Some("coder"), None, None);
        coder.session_id = Some("c1".into());
        s.apply_event(SupervisorEvent::SessionRecorded(coder));
        assert_eq!(s.rail_current, Some(PhaseRailStation::Sensors));
        assert_eq!(s.rail[1], PhaseRailMark::Done);

        s.apply_event(SupervisorEvent::JudgeStarted);
        assert_eq!(s.rail_current, Some(PhaseRailStation::Judge));
        assert_eq!(s.rail[2], PhaseRailMark::Done);

        s.apply_event(SupervisorEvent::JudgeReviewed {
            blocking: 0,
            nits: 0,
        });
        assert_eq!(s.rail[3], PhaseRailMark::Done);

        s.apply_event(SupervisorEvent::ActStarted { act: Act::Seal });
        assert_eq!(s.rail_current, Some(PhaseRailStation::Seal));

        s.apply_event(SupervisorEvent::GateStarted);
        assert_eq!(s.rail_current, Some(PhaseRailStation::Gate));
        assert_eq!(s.rail[4], PhaseRailMark::Done);

        s.apply_event(SupervisorEvent::PhaseVerified {
            id: "P1".into(),
            gate_passed: true,
            advanced: true,
            commit_made: true,
            cost_usd: None,
            tokens: None,
        });
        assert!(s.rail_muted);
        assert_eq!(s.rail_current, None);
    }

    #[test]
    fn phase_rail_replays_build_and_skips_judge() {
        let mut s = UiState::new(test_cfg());
        s.apply_event(SupervisorEvent::PhaseStarted {
            id: "P2".into(),
            title: "loop".into(),
        });
        s.apply_event(SupervisorEvent::ActStarted { act: Act::Plan });
        s.apply_event(SupervisorEvent::ActStarted { act: Act::Build });
        s.apply_event(SupervisorEvent::IterationStarted { n: 1, max: Some(5) });
        s.apply_event(SupervisorEvent::SensorResult {
            name: "gate".into(),
            passed: false,
        });
        assert_eq!(s.rail_current, Some(PhaseRailStation::Sensors));

        s.apply_event(SupervisorEvent::JudgeSkipped);
        assert_eq!(s.rail[3], PhaseRailMark::Skipped);
        assert_eq!(s.rail_current, None);

        s.apply_event(SupervisorEvent::IterationStarted { n: 2, max: Some(5) });
        assert_eq!(s.rail_current, Some(PhaseRailStation::Coder));
        assert_eq!(s.rail[1], PhaseRailMark::Current);
        assert_eq!(s.rail[2], PhaseRailMark::Upcoming);
        assert_eq!(s.rail[3], PhaseRailMark::Upcoming);
        assert_eq!(s.cur_iter, Some((2, Some(5))));

        s.apply_event(SupervisorEvent::Recovering {
            phase: "P2".into(),
            mode: crate::domain::RecoveryMode::Diagnose,
        });
        assert!(s.rail_muted);
    }

    #[test]
    fn phase_rail_renders_in_cockpit_frame() {
        let frame = render(90, 30, |s| {
            s.apply_event(SupervisorEvent::PhaseStarted {
                id: "P3".into(),
                title: "rail".into(),
            });
            s.apply_event(SupervisorEvent::ActStarted { act: Act::Build });
            s.apply_event(SupervisorEvent::IterationStarted { n: 1, max: Some(3) });
        });
        assert!(
            frame.contains("plan") && frame.contains("coder") && frame.contains("gate"),
            "cockpit must paint phase rail stations: {frame}"
        );
        assert!(
            frame.contains("iter 1/3"),
            "Build iter badge should appear on the rail: {frame}"
        );
    }

    #[test]
    fn phase_rail_swarm_first_pass_lights_workers_not_coder() {
        let mut s = UiState::new(cfg_swarm());
        arm_live_swarm(&mut s, "P1");
        s.apply_event(SupervisorEvent::PhaseStarted {
            id: "P1".into(),
            title: "swarm".into(),
        });
        s.apply_event(SupervisorEvent::ActStarted { act: Act::Plan });
        s.apply_event(SupervisorEvent::ActStarted { act: Act::Build });
        s.apply_event(SupervisorEvent::IterationStarted { n: 1, max: Some(3) });
        assert_eq!(s.rail_current, None, "first swarm pass waits for split");
        assert_eq!(
            s.rail_get(PhaseRailStation::Coder),
            PhaseRailMark::Upcoming,
            "must not pretend the rail is on coder during swarm"
        );

        s.apply_event(SupervisorEvent::SplitStarted {
            kind: SwarmKind::Implement,
        });
        assert_eq!(s.rail_current, Some(PhaseRailStation::Split));

        s.apply_event(SupervisorEvent::WorkersStarted {
            kind: SwarmKind::Implement,
            items: work_items(&["a", "b"]),
        });
        assert_eq!(s.rail_current, Some(PhaseRailStation::Workers));
        assert_eq!(s.rail_get(PhaseRailStation::Coder), PhaseRailMark::Upcoming);

        s.apply_event(SupervisorEvent::WorkersEnded {
            kind: SwarmKind::Implement,
        });
        s.apply_event(SupervisorEvent::MergeStarted {
            kind: SwarmKind::Implement,
        });
        assert_eq!(s.rail_current, Some(PhaseRailStation::Merge));

        let mut merge = sess("P1", Some(Act::Build), Some(1), Some("merge"), None, None);
        merge.session_id = Some("m1".into());
        s.apply_event(SupervisorEvent::SessionRecorded(merge));
        assert_eq!(s.rail_current, Some(PhaseRailStation::Sensors));
        assert_eq!(s.rail_get(PhaseRailStation::Merge), PhaseRailMark::Done);

        s.apply_event(SupervisorEvent::IterationStarted { n: 2, max: Some(3) });
        assert_eq!(
            s.rail_current, None,
            "later swarm iteration waits for split"
        );
        assert_eq!(s.rail_get(PhaseRailStation::Split), PhaseRailMark::Upcoming);
        assert_eq!(s.rail_get(PhaseRailStation::Coder), PhaseRailMark::Upcoming);

        s.apply_event(SupervisorEvent::SplitStarted {
            kind: SwarmKind::Implement,
        });
        assert_eq!(s.rail_current, Some(PhaseRailStation::Split));
    }

    #[test]
    fn phase_rail_swarm_skip_fanout_lights_coder() {
        let mut s = UiState::new(cfg_swarm());
        arm_live_swarm(&mut s, "P1");
        s.apply_event(SupervisorEvent::PhaseStarted {
            id: "P1".into(),
            title: "one".into(),
        });
        s.apply_event(SupervisorEvent::ActStarted { act: Act::Build });
        s.apply_event(SupervisorEvent::IterationStarted { n: 1, max: Some(2) });
        s.apply_event(SupervisorEvent::SplitStarted {
            kind: SwarmKind::Implement,
        });
        s.apply_event(SupervisorEvent::CoderStarted);
        assert_eq!(s.rail_current, Some(PhaseRailStation::Coder));
        assert_eq!(s.rail_get(PhaseRailStation::Split), PhaseRailMark::Done);
    }

    #[test]
    fn phase_rail_plain_phase_hides_swarm_stations_when_enabled() {
        let mut s = UiState::new(cfg_swarm());
        s.cur_phase = Some("P1".into());
        s.phases = vec![Phase {
            id: "P1".into(),
            title: "small slice".into(),
            status: PhaseStatus::Building,
            gated: false,
            strategy: BuildStrategy::Plain,
            ..Default::default()
        }];
        s.rail_reset();
        s.apply_event(SupervisorEvent::ActStarted { act: Act::Build });
        s.apply_event(SupervisorEvent::IterationStarted { n: 1, max: Some(3) });
        assert_eq!(s.rail_current, Some(PhaseRailStation::Coder));
        assert!(
            s.station_index(PhaseRailStation::Split).is_none(),
            "plain phase must not show swarm stations"
        );
    }

    #[test]
    fn phase_rail_swarm_renders_extra_stations() {
        let frame = render_with(cfg_swarm(), 160, 30, |s| {
            arm_live_swarm(s, "P3");
            s.apply_event(SupervisorEvent::PhaseStarted {
                id: "P3".into(),
                title: "rail".into(),
            });
            s.apply_event(SupervisorEvent::ActStarted { act: Act::Build });
            s.apply_event(SupervisorEvent::IterationStarted { n: 1, max: Some(3) });
            s.apply_event(SupervisorEvent::SplitStarted {
                kind: SwarmKind::Implement,
            });
        });
        for needle in ["split", "workers", "merge", "judge-split", "coder", "gate"] {
            assert!(
                frame.contains(needle),
                "swarm rail missing {needle:?}: {frame}"
            );
        }
    }

    #[test]
    fn sessions_view_groups_worker_turns_under_the_phase() {
        let frame = render(110, 24, |s| {
            s.view = View::Sessions;
            s.phases = vec![Phase {
                id: "P0".into(),
                title: "fan out".into(),
                status: PhaseStatus::Building,
                gated: false,
                strategy: BuildStrategy::Plain,
                ..Default::default()
            }];
            s.sessions = vec![
                sess("P0", Some(Act::Build), Some(1), Some("split"), None, None),
                sess("P0", Some(Act::Build), Some(1), Some("worker"), None, None),
                sess("P0", Some(Act::Build), Some(1), Some("worker"), None, None),
                sess("P0", Some(Act::Build), Some(1), Some("merge"), None, None),
            ];
        });
        for needle in [
            "Build · iter 1 · split",
            "Build · iter 1 · worker",
            "Build · iter 1 · merge",
        ] {
            assert!(
                frame.contains(needle),
                "sessions missing {needle:?}\n{frame}"
            );
        }
    }

    #[test]
    fn phases_pane_uses_yaml_tiers_and_strategies_after_refresh() {
        let dir = tempfile::tempdir().unwrap();
        let backlog = "### [todo] P1 - Rules\n### [todo] P2 - Interface\n### [plain] [low] [todo] P3 - Polish";
        write_backlog(dir.path(), backlog);
        std::fs::write(dir.path().join("yokai.yml"), "phases:\n  P1: {tier: medium, strategy: plain, reason: Rules}\n  P2: {tier: high, strategy: plain, reason: Interface}\n  P3: {tier: high, strategy: swarm, reason: Independent polish}\n").unwrap();
        let mut cfg = cfg_in(dir.path());
        cfg.phases = crate::config::load_project(dir.path())
            .unwrap()
            .phases
            .unwrap();
        cfg.swarm.enabled = true;
        let frame = render_with(cfg, 160, 40, |s| {
            assert_eq!(s.phases[1].tier, crate::ModelTier::High);
            write_backlog(dir.path(), &backlog.replace("[todo] P3", "[planning] P3"));
            s.apply_event(SupervisorEvent::PhaseStarted {
                id: "P3".into(),
                title: "Polish".into(),
            });
            s.apply_event(SupervisorEvent::ActStarted { act: Act::Plan });
            assert_eq!(s.phase_tier(), crate::ModelTier::High);
            assert!(s.swarm_rail());
        });
        for label in [
            "[plain] [medium] [todo] P1",
            "[plain] [high] [todo] P2",
            "[swarm] [high] [planning] P3",
        ] {
            assert!(frame.contains(label), "missing {label}: {frame}");
        }
        assert!(!std::fs::read_to_string(dir.path().join("BACKLOG.md"))
            .unwrap()
            .contains("[high]"));
    }

    #[test]
    fn phases_pane_shows_planning_tag_after_act_started() {
        let dir = tempfile::tempdir().unwrap();
        write_backlog(dir.path(), "### [todo] P0 - wire it");
        let mut s = UiState::new(cfg_in(dir.path()));
        assert_eq!(s.phases[0].status, PhaseStatus::Todo);

        s.apply_event(SupervisorEvent::PhaseStarted {
            id: "P0".into(),
            title: "wire it".into(),
        });
        assert_eq!(s.phases[0].status, PhaseStatus::Todo);

        write_backlog(dir.path(), "### [planning] P0 - wire it");
        s.apply_event(SupervisorEvent::ActStarted { act: Act::Plan });
        assert_eq!(s.phases[0].status, PhaseStatus::Planning);
        assert_eq!(s.phases[0].id, "P0");
    }

    #[test]
    fn phases_pane_shows_todo_tag_after_halted_unmark() {
        let dir = tempfile::tempdir().unwrap();
        write_backlog(dir.path(), "### [done] P0 - wire it (2026-08-30)");
        let mut s = UiState::new(cfg_in(dir.path()));
        assert_eq!(s.phases[0].status, PhaseStatus::Done);

        write_backlog(dir.path(), "### [todo] P0 - wire it");
        s.apply_event(SupervisorEvent::Halted("gate red after phase P0".into()));
        assert_eq!(s.phases[0].status, PhaseStatus::Todo);
    }

    #[test]
    fn swarm_roster_opens_on_workers_started_and_counts_on_the_rail() {
        let mut s = UiState::new(cfg_swarm());
        arm_live_swarm(&mut s, "P1");
        s.apply_event(SupervisorEvent::PhaseStarted {
            id: "P1".into(),
            title: "swarm".into(),
        });
        s.apply_event(SupervisorEvent::ActStarted { act: Act::Build });
        s.apply_event(SupervisorEvent::IterationStarted { n: 1, max: Some(3) });
        s.apply_event(SupervisorEvent::WorkersStarted {
            kind: SwarmKind::Implement,
            items: work_items(&["auth", "api"]),
        });
        assert_eq!(s.swarm.as_ref().map(|r| r.rows.len()), Some(2));
        assert_eq!(s.focused_id(), Some("auth"));
        assert_eq!(s.swarm_running_total(), Some((2, 2, SwarmKind::Implement)));

        let frame = render_with(cfg_swarm(), 100, 28, |st| {
            arm_live_swarm(st, "P1");
            st.apply_event(SupervisorEvent::PhaseStarted {
                id: "P1".into(),
                title: "swarm".into(),
            });
            st.apply_event(SupervisorEvent::ActStarted { act: Act::Build });
            st.apply_event(SupervisorEvent::IterationStarted { n: 1, max: Some(3) });
            st.apply_event(SupervisorEvent::WorkersStarted {
                kind: SwarmKind::Implement,
                items: work_items(&["auth", "api"]),
            });
        });
        assert!(
            frame.contains("workers 2/2"),
            "rail should show running/total: {frame}"
        );
        assert!(
            frame.contains("auth") && frame.contains("api"),
            "roster should list work-item ids: {frame}"
        );
    }

    #[test]
    fn tagged_progress_updates_that_row_last_line_only() {
        let mut s = UiState::new(cfg_swarm());
        arm_live_swarm(&mut s, "P1");
        s.apply_event(SupervisorEvent::WorkersStarted {
            kind: SwarmKind::Implement,
            items: work_items(&["a", "b"]),
        });
        s.apply_event(worker_progress(
            "b",
            ProgressEvent::ToolCall {
                name: "Read".into(),
                detail: String::new(),
            },
        ));
        let rows = &s.swarm.as_ref().unwrap().rows;
        assert_eq!(rows[0].last_line, "");
        assert!(rows[1].last_line.contains("Read"), "{}", rows[1].last_line);
        assert_eq!(
            s.focused_id(),
            Some("a"),
            "sibling activity must not steal focus"
        );
    }

    #[test]
    fn fmt_quiet_age_hides_recent_emits() {
        assert_eq!(fmt_quiet_age(0), None);
        assert_eq!(fmt_quiet_age(4), None);
        assert_eq!(fmt_quiet_age(120).as_deref(), Some("quiet 2m"));
    }

    #[test]
    fn running_roster_row_shows_quiet_age_after_silence() {
        let mut s = UiState::new(cfg_swarm());
        arm_live_swarm(&mut s, "P1");
        s.apply_event(SupervisorEvent::WorkersStarted {
            kind: SwarmKind::Implement,
            items: work_items(&["auth", "api"]),
        });
        if let Some(row) = s.swarm.as_mut().and_then(|r| r.rows.first_mut()) {
            row.last_emit = Instant::now()
                .checked_sub(Duration::from_secs(120))
                .unwrap_or_else(Instant::now);
        }
        let th = s.theme();
        let roster = s.swarm.as_ref().unwrap();
        let lines = swarm_roster_lines(&th, roster, s.focused_id(), Instant::now());
        let text: String = lines
            .iter()
            .flat_map(|l| l.spans.iter().map(|sp| sp.content.as_ref()))
            .collect();
        assert!(
            text.contains("quiet 2m"),
            "running row should show quiet age: {text}"
        );
    }

    #[test]
    fn focus_worker_stays_after_that_worker_ends() {
        let mut s = UiState::new(cfg_swarm());
        arm_live_swarm(&mut s, "P1");
        s.apply_event(SupervisorEvent::WorkersStarted {
            kind: SwarmKind::Implement,
            items: work_items(&["a", "b"]),
        });
        s.focus_worker("a");
        s.apply_event(worker_progress(
            "b",
            ProgressEvent::ToolCall {
                name: "Write".into(),
                detail: String::new(),
            },
        ));
        assert_eq!(s.focused_id(), Some("a"));

        let mut rec = sess("P1", Some(Act::Build), Some(1), Some("worker"), None, None);
        rec.work_item = Some("a".into());
        rec.work_title = Some("a slice".into());
        s.running = Some("P1".into());
        s.apply_event(SupervisorEvent::SessionRecorded(rec));
        assert_eq!(s.focused_id(), Some("a"), "finished worker stays focused");
        assert_eq!(s.swarm.as_ref().unwrap().rows[0].status, RosterStatus::Done);

        s.focus_worker("a");
        assert_eq!(
            s.focused_id(),
            Some("a"),
            "clicking the focused row is a no-op"
        );
    }

    #[test]
    fn worker_error_marks_fail_and_workers_ended_aborts_siblings() {
        let mut s = UiState::new(cfg_swarm());
        arm_live_swarm(&mut s, "P1");
        s.apply_event(SupervisorEvent::WorkersStarted {
            kind: SwarmKind::Implement,
            items: work_items(&["a", "b"]),
        });
        let mut rec = sess("P1", Some(Act::Build), Some(1), Some("worker"), None, None);
        rec.work_item = Some("a".into());
        rec.is_error = true;
        s.apply_event(SupervisorEvent::SessionRecorded(rec));
        assert_eq!(s.swarm.as_ref().unwrap().rows[0].status, RosterStatus::Fail);
        assert_eq!(
            s.swarm.as_ref().unwrap().rows[1].status,
            RosterStatus::Running
        );
        s.apply_event(SupervisorEvent::WorkersEnded {
            kind: SwarmKind::Implement,
        });
        assert!(s.swarm.is_none(), "morph lifts after WorkersEnded");
    }

    #[test]
    fn one_item_skip_does_not_open_a_roster() {
        let mut s = UiState::new(cfg_swarm());
        arm_live_swarm(&mut s, "P1");
        s.apply_event(SupervisorEvent::SplitStarted {
            kind: SwarmKind::Implement,
        });
        s.apply_event(SupervisorEvent::CoderStarted);
        assert!(s.swarm.is_none());
    }

    #[test]
    fn judge_workers_use_the_same_morph() {
        let mut s = UiState::new(cfg_swarm());
        arm_live_swarm(&mut s, "P1");
        s.apply_event(SupervisorEvent::WorkersStarted {
            kind: SwarmKind::Judge,
            items: work_items(&["corr", "style"]),
        });
        assert_eq!(s.rail_current, Some(PhaseRailStation::JudgeWorkers));
        assert_eq!(s.swarm_running_total(), Some((2, 2, SwarmKind::Judge)));
        let frame = render_with(cfg_swarm(), 100, 28, |st| {
            arm_live_swarm(st, "P1");
            st.apply_event(SupervisorEvent::WorkersStarted {
                kind: SwarmKind::Judge,
                items: work_items(&["corr", "style"]),
            });
        });
        assert!(
            frame.contains("judge-workers 2/2"),
            "judge rail count: {frame}"
        );
    }

    #[test]
    fn sessions_shows_one_running_row_per_work_item() {
        let frame = render_with(cfg_swarm(), 110, 24, |s| {
            s.view = View::Sessions;
            s.running = Some("P0".into());
            s.phases = vec![Phase {
                id: "P0".into(),
                title: "fan out".into(),
                status: PhaseStatus::Building,
                gated: false,
                strategy: BuildStrategy::Plain,
                ..Default::default()
            }];
            s.apply_event(SupervisorEvent::WorkersStarted {
                kind: SwarmKind::Implement,
                items: work_items(&["auth", "api"]),
            });
        });
        assert!(
            frame.contains("worker · auth (running)"),
            "live worker row: {frame}"
        );
        assert!(
            frame.contains("worker · api (running)"),
            "second live worker: {frame}"
        );
    }

    #[test]
    fn roster_click_sets_focused_worker() {
        let mut s = UiState::new(cfg_swarm());
        arm_live_swarm(&mut s, "P1");
        s.apply_event(SupervisorEvent::WorkersStarted {
            kind: SwarmKind::Implement,
            items: work_items(&["a", "b"]),
        });
        populate_hits(&mut s, 120, 30);
        assert_eq!(s.focused_id(), Some("a"));
        let roster = s.hits.swarm_roster.expect("roster hit area");
        let (tx, _) = unbounded_channel();
        handle_input(
            &mut s,
            &tx,
            Event::Mouse(MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: roster.x.saturating_add(2),
                row: roster.y.saturating_add(2),
                modifiers: KeyModifiers::NONE,
            }),
        );
        assert_eq!(s.focused_id(), Some("b"));
    }

    #[test]
    fn roster_scroll_is_independent_of_the_stream() {
        let mut s = UiState::new(cfg_swarm());
        arm_live_swarm(&mut s, "P1");
        s.apply_event(SupervisorEvent::WorkersStarted {
            kind: SwarmKind::Implement,
            items: work_items(&["w1", "w2", "w3", "w4", "w5", "w6", "w7", "w8"]),
        });
        if let Some(r) = s.swarm.as_mut() {
            r.viewport_h = 3;
            r.viewport_w = 10;
            r.content_w = 80;
        }
        s.scroll_roster(10);
        assert_eq!(s.swarm.as_ref().unwrap().scroll_y, 5);
        s.stream_follow = true;
        s.scroll_roster_x(100);
        assert_eq!(s.swarm.as_ref().unwrap().scroll_x, 70);
        assert!(s.stream_follow);
        assert_eq!(s.stream_scroll_x, 0);
        assert_eq!(s.focused_id(), Some("w1"));
    }

    #[test]
    fn wheel_over_roster_does_not_pan_the_stream() {
        let mut s = UiState::new(cfg_swarm());
        arm_live_swarm(&mut s, "P1");
        s.apply_event(SupervisorEvent::WorkersStarted {
            kind: SwarmKind::Implement,
            items: work_items(&["a", "b"]),
        });
        if let Some(row) = s.roster_row_mut("a") {
            row.title = "x".repeat(80);
        }
        populate_hits(&mut s, 120, 30);
        let roster = s.hits.swarm_roster.expect("roster hit area");
        let (tx, _) = unbounded_channel();
        handle_input(
            &mut s,
            &tx,
            Event::Mouse(MouseEvent {
                kind: MouseEventKind::ScrollDown,
                column: roster.x.saturating_add(2),
                row: roster.y.saturating_add(1),
                modifiers: KeyModifiers::SHIFT,
            }),
        );
        assert!(
            s.swarm.as_ref().unwrap().scroll_x > 0,
            "shift+wheel over roster pans the roster"
        );
        assert_eq!(s.stream_scroll_x, 0);
        assert_eq!(s.focused_id(), Some("a"));
    }

    const FOCUS_BACKLOG: &str = "\
### [done] P0 - Bootstrap
Shipped the CLI skeleton.

### [building] P1 - Wire the loop

### [todo] P2 - Polish
Tighten the error copy so every halt names its phase and the next command to run.
";

    fn focus_state() -> (tempfile::TempDir, UiState) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("BACKLOG.md"), FOCUS_BACKLOG).unwrap();
        let s = UiState::new(cfg_in(dir.path()));
        (dir, s)
    }

    fn start(s: &mut UiState, id: &str) {
        s.apply_event(SupervisorEvent::PhaseStarted {
            id: id.into(),
            title: "t".into(),
        });
    }

    fn key(s: &mut UiState, code: KeyCode) {
        let (tx, _) = unbounded_channel();
        handle_input(s, &tx, Event::Key(KeyEvent::new(code, KeyModifiers::NONE)));
    }

    fn frame_of(s: &mut UiState, width: u16, height: u16) -> String {
        use ratatui::{backend::TestBackend, Terminal};
        let mut term = Terminal::new(TestBackend::new(width, height)).unwrap();
        term.draw(|f| ui(f, s, FxDuration::from_millis(5000)))
            .unwrap();
        term.backend()
            .buffer()
            .content()
            .chunks(usize::from(width))
            .map(|row| row.iter().map(|c| c.symbol()).collect::<String>() + "\n")
            .collect()
    }

    #[test]
    fn focus_follows_the_streamed_phase_into_the_next_one() {
        let (_dir, mut s) = focus_state();
        start(&mut s, "P1");
        start(&mut s, "P2");
        assert_eq!(s.focused_phase_id(), Some("P2"));
    }

    #[test]
    fn moving_off_the_streamed_phase_pins_the_detail_pane() {
        let (_dir, mut s) = focus_state();
        start(&mut s, "P1");
        key(&mut s, KeyCode::Up);
        assert_eq!(
            (s.focused_phase_id(), s.shows_phase_detail()),
            (Some("P0"), true)
        );
    }

    #[test]
    fn a_later_phase_start_does_not_steal_a_pinned_focus() {
        let (_dir, mut s) = focus_state();
        start(&mut s, "P1");
        press(&mut s, 'k');
        start(&mut s, "P2");
        assert_eq!(s.focused_phase_id(), Some("P0"));
    }

    #[test]
    fn a_pinned_phase_that_starts_is_followed_again() {
        let (_dir, mut s) = focus_state();
        start(&mut s, "P1");
        press(&mut s, 'j');
        start(&mut s, "P2");
        assert!(!s.shows_phase_detail());
    }

    #[test]
    fn moving_back_onto_the_streamed_phase_follows_it_again() {
        let (_dir, mut s) = focus_state();
        start(&mut s, "P1");
        key(&mut s, KeyCode::Down);
        key(&mut s, KeyCode::Up);
        assert!(!s.shows_phase_detail());
    }

    #[test]
    fn esc_returns_to_the_live_phase_without_asking_to_quit() {
        let (_dir, mut s) = focus_state();
        start(&mut s, "P1");
        key(&mut s, KeyCode::Up);
        key(&mut s, KeyCode::Esc);
        assert_eq!((s.focused_phase_id(), s.quit_confirm), (Some("P1"), false));
    }

    #[test]
    fn end_returns_to_the_live_phase() {
        let (_dir, mut s) = focus_state();
        start(&mut s, "P1");
        key(&mut s, KeyCode::Up);
        key(&mut s, KeyCode::End);
        assert_eq!(s.focused_phase_id(), Some("P1"));
    }

    #[test]
    fn q_still_asks_to_quit() {
        let (_dir, mut s) = focus_state();
        press(&mut s, 'q');
        assert!(s.quit_confirm);
    }

    #[test]
    fn esc_skips_the_splash_instead_of_asking_to_quit() {
        let (_dir, mut s) = focus_state();
        s.splash = Some(Instant::now() + Duration::from_secs(60));
        key(&mut s, KeyCode::Esc);
        assert_eq!((s.splash.is_none(), s.quit_confirm), (true, false));
    }

    #[test]
    fn fresh_launch_follows_with_no_focused_phase() {
        let (_dir, s) = focus_state();
        assert_eq!(
            (s.focused_phase_id(), s.shows_phase_detail()),
            (None, false)
        );
    }

    #[test]
    fn first_move_on_a_fresh_launch_lands_on_the_first_runnable_phase() {
        let (_dir, mut s) = focus_state();
        key(&mut s, KeyCode::Down);
        assert_eq!(s.focused_phase_id(), Some("P1"));
    }

    #[test]
    fn clicking_a_phase_row_focuses_it() {
        let (_dir, mut s) = focus_state();
        start(&mut s, "P1");
        populate_hits(&mut s, 120, 30);
        let list = s.hits.phases.expect("phase list hit area");
        click_rect(
            &mut s,
            Rect {
                y: list.y + 2,
                ..list
            },
        );
        assert_eq!(s.focused_phase_id(), Some("P2"));
    }

    #[test]
    fn todo_phase_without_a_plan_shows_its_backlog_entry() {
        let (_dir, mut s) = focus_state();
        start(&mut s, "P1");
        key(&mut s, KeyCode::Down);
        let frame = frame_of(&mut s, 120, 30);
        assert!(
            frame.contains("not planned yet") && frame.contains("Tighten the error"),
            "{frame}"
        );
    }

    #[test]
    fn done_phase_shows_its_summary_and_plan_with_outcome() {
        let (dir, mut s) = focus_state();
        let phases = dir.path().join("phases");
        std::fs::create_dir(&phases).unwrap();
        std::fs::write(
            phases.join("phase-00-bootstrap.md"),
            "# P0 plan\n## Outcome\nGate green on first try.\n",
        )
        .unwrap();
        start(&mut s, "P1");
        key(&mut s, KeyCode::Up);
        let frame = frame_of(&mut s, 120, 30);
        for want in [
            "Shipped the CLI skeleton.",
            "plan · phase-00-bootstrap.md",
            "Gate green on first try.",
        ] {
            assert!(frame.contains(want), "missing {want:?}\n{frame}");
        }
    }

    #[test]
    fn detail_pane_wraps_long_lines() {
        let (_dir, mut s) = focus_state();
        start(&mut s, "P1");
        key(&mut s, KeyCode::Down);
        let frame = frame_of(&mut s, 100, 30);
        assert!(frame.contains("command to run."), "{frame}");
    }

    #[test]
    fn page_keys_scroll_the_detail_pane_not_the_stream() {
        let (dir, mut s) = focus_state();
        let phases = dir.path().join("phases");
        std::fs::create_dir(&phases).unwrap();
        let plan: String = (0..80).map(|i| format!("line {i}\n")).collect();
        std::fs::write(phases.join("phase-00-bootstrap.md"), plan).unwrap();
        start(&mut s, "P1");
        key(&mut s, KeyCode::Up);
        populate_hits(&mut s, 120, 30);
        key(&mut s, KeyCode::PageDown);
        assert!(s.detail_scroll > 0 && s.stream_follow);
    }
}
