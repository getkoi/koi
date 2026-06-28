//! ratatui terminal UI — a live cockpit over the supervisor.
//!
//! Layout: header (junji · agent · model · cost · status) · a live context-window
//! gauge strip · phases | agent stream · footer. The agent pane
//! is **attributed** (ADR-0008): every line is tied to its
//! phase → act → iteration context by a colour-keyed left rail, act/phase banners
//! mark transitions, and per-source glyphs separate the agent's own prose from
//! anubis instrumentation (sensors, the judge) and tool/file/driver lines. The live
//! context shows in the pane's border title (`agent · P3 · BUILD · iter 2/3`).
//!
//! Motion is purposeful, via tachyonfx: a new act/phase banner sweeps in, a phase
//! verify flashes the header green and a halt flashes it red, the running phase row
//! breathes. Steady-state is calm. Keys: [x] abort the in-flight phase and halt ·
//! [q]/Esc quit — escape hatches only (ADR-0004); the run is autonomous, with no
//! pacing. The UI is just another `SupervisorEvent` consumer; the supervisor runs
//! in a `drive` task.

use crate::config::RunConfig;
use crate::domain::{Act, Phase, PhaseStatus, RunRecord};
use crate::supervisor::{Control, Supervisor, SupervisorEvent};
use crate::{ledger, worklog};
use acp_connector::{AgentConnector, ProgressEvent};
use anyhow::Result;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ratatui::{
    crossterm::event::{self, Event, KeyCode, KeyEventKind},
    layout::{Constraint, Direction, Layout, Margin, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, LineGauge, List, ListItem, Paragraph, Wrap},
    Frame,
};
use tachyonfx::{fx, CellFilter, Duration as FxDuration, Effect, Interpolation, Motion};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

const LOG_CAP: usize = 1000;

// ── Palette (tuned for dark terminals) ──────────────────────────────────────
// Acts colour the left rail (the "where in the phase" axis); source glyphs colour
// the line (the "what kind of line" axis). The two together answer "which act?"
// and "agent or anubis?" at a glance.
const C_PLAN: Color = Color::Rgb(96, 165, 250); // blue   — Plan act
const C_BUILD: Color = Color::Rgb(251, 191, 36); // amber  — Build act
const C_SEAL: Color = Color::Rgb(52, 211, 153); // emerald— Seal act
const C_TURN: Color = Color::Rgb(34, 211, 238); // cyan   — no act (single-turn / driver)
const C_AGENT: Color = Color::Rgb(226, 232, 240); // the agent's own prose
const C_TOOL: Color = Color::Rgb(56, 189, 248); // tool calls
const C_FILE: Color = Color::Rgb(74, 222, 128); // file edits
const C_ANUBIS: Color = Color::Rgb(192, 132, 252); // anubis instrumentation (judge)
const C_PASS: Color = Color::Rgb(74, 222, 128);
const C_FAIL: Color = Color::Rgb(248, 113, 113);
const C_DRIVER: Color = Color::Rgb(116, 124, 146); // driver log lines
const C_MUTE: Color = Color::Rgb(148, 163, 184); // notices / model / secondary text
const C_THINK: Color = Color::Rgb(129, 140, 175); // the agent's reasoning (thoughts)
const C_RUN: Color = Color::Rgb(250, 204, 21); // the running phase row (the pulse target)
const C_DONE: Color = Color::Rgb(74, 222, 128);
const C_HALT: Color = Color::Rgb(248, 113, 113);
const C_RULE: Color = Color::Rgb(68, 71, 90); // banner rules / dim fills
const C_BORDER: Color = Color::Rgb(88, 91, 112);
const GRAD_A: (u8, u8, u8) = (34, 211, 238); // cyan   — wordmark gradient start
const GRAD_B: (u8, u8, u8) = (167, 139, 250); // purple — wordmark gradient end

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
        max: u32,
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

/// Which layout rect a transient effect plays over — resolved fresh each frame, so
/// effects stay correct across a terminal resize.
#[derive(Clone, Copy)]
enum FxTarget {
    Header,
    /// The context-window gauge strip (its own panel below the header).
    Context,
    Stream,
    Full,
}

/// A transient (one-shot) effect plus the pane it animates.
struct Anim {
    target: FxTarget,
    fx: Effect,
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
}

impl View {
    /// The next view in the cycle — `[w]` walks this round-robin.
    fn next(self) -> Self {
        match self {
            View::Cockpit => View::Sessions,
            View::Sessions => View::Cockpit,
        }
    }
}

struct UiState {
    cfg: RunConfig,
    /// Which body the cockpit shows; cycled by `[w]`.
    view: View,
    phases: Vec<Phase>,
    ledger: Vec<RunRecord>,
    log: VecDeque<Entry>,
    status: String,
    running: Option<String>,
    /// The model the running (or last) phase reported; shown in the header.
    model: Option<String>,
    total_cost: f64,
    total_tokens: u64,
    // ── live context-window gauge (per running model) ──
    /// Tokens currently in the running model's context window (last `usage_update`).
    ctx_used: u64,
    /// The running model's context window size, in tokens (0 until the first update).
    ctx_size: u64,
    /// The running model's *declared* window (`ProgressEvent::ContextWindow`, parsed
    /// from the model's metadata) — the gauge denominator when the agent streams no
    /// live usage (cursor). 0 when none was declared (claude reports its window live via
    /// `usage_update`). `ctx_declared > 0 && !ctx_seen` is exactly "this agent gives no
    /// live usage", which drives the honest message in place of a blank bar.
    ctx_declared: u64,
    /// Whether any usage update has arrived for the current model — else the bar
    /// reads "awaiting usage" rather than a misleading 0%.
    ctx_seen: bool,
    /// The displayed fill ratio, eased toward `ctx_used/ctx_size` each frame so the
    /// bar glides instead of snapping — the animated part.
    ctx_shown: f64,
    /// The model the gauge is tracking; a switch resets the bar and sweeps it.
    ctx_model: Option<String>,
    done: bool,
    /// Partial agent-text line being streamed (flushed on newline / next event).
    cur: String,
    /// Partial reasoning line being streamed — a stream separate from `cur`.
    cur_thought: String,
    // ── live attribution context (drives the pane title) ──
    cur_phase: Option<String>,
    cur_act: Option<Act>,
    cur_iter: Option<(u32, u32)>,
    // ── effects ──
    anims: Vec<Anim>,
    /// The running-phase "breathing" pulse — present only while a phase runs.
    pulse: Option<Effect>,
    last_draw: Instant,
}

impl UiState {
    fn new(cfg: RunConfig) -> Self {
        let mut s = Self {
            cfg,
            view: View::Cockpit,
            phases: Vec::new(),
            ledger: Vec::new(),
            log: VecDeque::new(),
            status: "starting…".to_string(),
            running: None,
            model: None,
            total_cost: 0.0,
            total_tokens: 0,
            ctx_used: 0,
            ctx_size: 0,
            ctx_declared: 0,
            ctx_seen: false,
            ctx_shown: 0.0,
            ctx_model: None,
            done: false,
            cur: String::new(),
            cur_thought: String::new(),
            cur_phase: None,
            cur_act: None,
            cur_iter: None,
            // Intro: the whole cockpit coalesces into place on first paint.
            anims: vec![Anim {
                target: FxTarget::Full,
                fx: fx::coalesce((650, Interpolation::QuadOut)),
            }],
            pulse: None,
            last_draw: Instant::now(),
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

    fn push(&mut self, e: Entry) {
        self.log.push_back(e);
        while self.log.len() > LOG_CAP {
            self.log.pop_front();
        }
    }

    /// Append streamed agent text, flushing complete lines into the stream.
    fn accumulate(&mut self, t: &str) {
        self.cur.push_str(t);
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
        self.cur_thought.push_str(t);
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

    /// One-shot left-to-right colour sweep over the agent stream — fires when the
    /// run reaches a new act or phase, so the eye catches the transition.
    fn sweep(&mut self, tint: Color) {
        self.anims.push(Anim {
            target: FxTarget::Stream,
            fx: fx::sweep_in(
                Motion::LeftToRight,
                14,
                0,
                tint,
                (430, Interpolation::QuadOut),
            ),
        });
    }

    /// One-shot header flash — green on a verified phase, red on a halt.
    fn flash(&mut self, color: Color) {
        self.anims.push(Anim {
            target: FxTarget::Header,
            fx: fx::fade_from(color, color, (700, Interpolation::QuadOut)),
        });
    }

    /// Start the running-phase pulse: a gentle, endless lightness "breath" applied
    /// only to the running row (filtered to its exact `C_RUN` foreground).
    fn start_pulse(&mut self) {
        self.pulse = Some(
            fx::repeating(fx::ping_pong(fx::hsl_shift(
                Some([0.0, 0.0, 45.0]),
                None,
                (950, Interpolation::SineInOut),
            )))
            .with_filter(CellFilter::FgColor(C_RUN)),
        );
    }

    /// One-shot sweep over the context gauge — fires when the model switches, so the
    /// bar visibly refills for the new window.
    fn ctx_sweep(&mut self) {
        self.anims.push(Anim {
            target: FxTarget::Context,
            fx: fx::sweep_in(
                Motion::LeftToRight,
                12,
                0,
                C_TURN,
                (430, Interpolation::QuadOut),
            ),
        });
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

    /// Ease the displayed context ratio toward the live target, framerate-independent
    /// (`tau` ≈ 0.18s ⇒ a snappy but smooth glide). Called once per frame from `ui`.
    fn tick_context(&mut self, dt: FxDuration) {
        let target = ctx_ratio(self.ctx_used, self.effective_size());
        let k = 1.0 - (-dt.as_secs_f32() / 0.18).exp();
        self.ctx_shown += (target - self.ctx_shown) * f64::from(k);
        self.ctx_shown = self.ctx_shown.clamp(0.0, 1.0);
    }

    fn apply_event(&mut self, ev: SupervisorEvent) {
        // Coalesce streamed text and reasoning into flowing lines. Agent text and
        // thoughts are separate streams: starting one flushes the other, and any
        // non-streaming event flushes both, so arrival order is preserved.
        match &ev {
            SupervisorEvent::Progress(ProgressEvent::AgentText(_)) => self.flush_thought(),
            SupervisorEvent::Progress(ProgressEvent::Thought(_)) => self.flush_cur(),
            // Usage and the declared context window are side-band telemetry — they
            // drive the gauge and must neither flush nor appear in the streams.
            SupervisorEvent::Progress(ProgressEvent::Usage { .. })
            | SupervisorEvent::Progress(ProgressEvent::ContextWindow { .. }) => {}
            _ => {
                self.flush_cur();
                self.flush_thought();
            }
        }
        match ev {
            SupervisorEvent::Log(m) => self.push(Entry::Driver(m)),
            SupervisorEvent::PhaseStarted { id, title } => {
                self.running = Some(id.clone());
                self.status = format!("running {id}");
                self.cur_phase = Some(id.clone());
                self.cur_act = None;
                self.cur_iter = None;
                self.refresh_phases();
                self.start_pulse();
                self.sweep(C_TURN);
                self.push(Entry::Phase { id, title });
            }
            SupervisorEvent::ActStarted { act } => {
                self.cur_act = Some(act);
                self.cur_iter = None;
                self.sweep(act_color(Some(act)));
                self.push(Entry::Act(act));
            }
            SupervisorEvent::IterationStarted { n, max } => {
                self.cur_iter = Some((n, max));
                self.push(Entry::Iter { n, max });
            }
            SupervisorEvent::SensorResult { name, passed } => {
                self.push(Entry::Sensor { name, passed })
            }
            SupervisorEvent::JudgeReviewed { blocking, nits } => {
                self.push(Entry::Judge { blocking, nits })
            }
            SupervisorEvent::Progress(p) => match p {
                ProgressEvent::AgentText(t) => self.accumulate(&t),
                ProgressEvent::Thought(t) => self.accumulate_thought(&t),
                ProgressEvent::ToolCall { name, detail } => {
                    let text = if detail.is_empty() {
                        name
                    } else {
                        format!("{name} · {detail}")
                    };
                    self.push(Entry::Tool(text));
                }
                ProgressEvent::FileEdit { path } => self.push(Entry::File(path)),
                ProgressEvent::Model(m) => {
                    // A model switch (e.g. opus coder → sonnet judge) starts a fresh
                    // context window: reset the gauge and sweep it so the change reads.
                    if self.ctx_model.as_deref() != Some(m.as_str()) {
                        self.ctx_used = 0;
                        self.ctx_size = 0;
                        self.ctx_declared = 0;
                        self.ctx_seen = false;
                        self.ctx_shown = 0.0;
                        self.ctx_model = Some(m.clone());
                        self.ctx_sweep();
                    }
                    self.model = Some(m.clone());
                    self.push(Entry::Model(m));
                }
                ProgressEvent::Usage { used, size } => {
                    // Side-band: update the gauge, never push a stream line. Flash once
                    // when the fill first crosses into the danger zone.
                    let before = ctx_ratio(self.ctx_used, self.ctx_size);
                    self.ctx_used = used;
                    self.ctx_size = size;
                    self.ctx_seen = true;
                    if before < CTX_ALERT && ctx_ratio(used, size) >= CTX_ALERT {
                        self.anims.push(Anim {
                            target: FxTarget::Context,
                            fx: fx::fade_from(C_FAIL, C_FAIL, (700, Interpolation::QuadOut)),
                        });
                    }
                }
                ProgressEvent::ContextWindow { size } => {
                    // Side-band: the model's declared window — the gauge denominator for
                    // an agent that streams no live usage (cursor). No stream line.
                    self.ctx_declared = size;
                }
                ProgressEvent::Notice(n) => self.push(Entry::Notice(n)),
                ProgressEvent::Raw(r) => {
                    let r: String = r.chars().take(200).collect();
                    self.push(Entry::Raw(r));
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
                self.pulse = None;
                self.cur_act = None;
                self.cur_iter = None;
                self.total_cost += cost_usd.unwrap_or(0.0);
                self.total_tokens += tokens.unwrap_or(0);
                self.refresh_phases();
                self.refresh_ledger();
                let ok = gate_passed && advanced && commit_made;
                self.flash(if ok { C_DONE } else { C_HALT });
                self.push(Entry::Verified {
                    id,
                    gate: gate_passed,
                    advanced,
                    commit: commit_made,
                });
            }
            SupervisorEvent::Halted(r) => {
                self.running = None;
                self.pulse = None;
                self.status = format!("HALT — {r}");
                self.flash(C_HALT);
                self.push(Entry::Halt(r));
            }
            SupervisorEvent::Completed => {
                self.running = None;
                self.pulse = None;
                self.done = true;
                self.status = "complete — no pending phases".into();
                self.flash(C_DONE);
                self.push(Entry::System("complete — all phases ✅".to_string()));
            }
        }
    }
}

/// The rail colour for a line, by the act it belongs to.
fn act_color(a: Option<Act>) -> Color {
    match a {
        None => C_TURN,
        Some(Act::Plan) => C_PLAN,
        Some(Act::Build) => C_BUILD,
        Some(Act::Seal) => C_SEAL,
    }
}

/// Per-character RGB-interpolated spans — the "degrade" used for the wordmark.
fn gradient_spans(
    text: &str,
    a: (u8, u8, u8),
    b: (u8, u8, u8),
    modifier: Modifier,
) -> Vec<Span<'static>> {
    let chars: Vec<char> = text.chars().collect();
    let last = chars.len().saturating_sub(1).max(1) as f32;
    chars
        .iter()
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

fn fg(c: Color) -> Style {
    Style::default().fg(c)
}
fn bold(c: Color) -> Style {
    Style::default().fg(c).add_modifier(Modifier::BOLD)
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

/// The "fuller is hotter" degrade: green → amber → red across the fill ratio, so the
/// bar's colour alone reads how close the window is to full.
fn ctx_color(ratio: f64) -> Color {
    let lerp = |a: (u8, u8, u8), b: (u8, u8, u8), t: f64| {
        let t = t.clamp(0.0, 1.0) as f32;
        let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
        Color::Rgb(f(a.0, b.0), f(a.1, b.1), f(a.2, b.2))
    };
    let green = (74, 222, 128);
    let amber = (251, 191, 36);
    let red = (248, 113, 113);
    if ratio < CTX_WARN {
        lerp(green, amber, ratio / CTX_WARN)
    } else {
        lerp(amber, red, (ratio - CTX_WARN) / (1.0 - CTX_WARN))
    }
}

/// Pad a label out to `width` with a box-drawing rule, returned as a styled span.
fn rule_to(width: usize, used: usize, color: Color) -> Span<'static> {
    let n = width.saturating_sub(used);
    Span::styled("─".repeat(n), fg(color))
}

/// Render one entry to a styled line, given the act context for its rail.
fn entry_line(e: &Entry, act: Option<Act>) -> Line<'static> {
    let rail = act_color(act);
    // The rail: a thin coloured bar + space, tying the line to its act column.
    let bar = |spans: Vec<Span<'static>>| {
        let mut v = vec![Span::styled("▎ ", fg(rail))];
        v.extend(spans);
        Line::from(v)
    };
    match e {
        Entry::Agent(t) => bar(vec![Span::styled(t.clone(), fg(C_AGENT))]),
        Entry::Thought(t) => bar(vec![
            Span::styled("✻ ", fg(C_THINK)),
            Span::styled(
                t.clone(),
                Style::default().fg(C_THINK).add_modifier(Modifier::ITALIC),
            ),
        ]),
        Entry::Tool(t) => bar(vec![
            Span::styled("⚙ ", bold(C_TOOL)),
            Span::styled(t.clone(), fg(C_TOOL)),
        ]),
        Entry::File(p) => bar(vec![
            Span::styled("✎ ", bold(C_FILE)),
            Span::styled(p.clone(), fg(C_FILE)),
        ]),
        Entry::Model(m) => bar(vec![
            Span::styled("⊙ ", fg(C_MUTE)),
            Span::styled(format!("model {m}"), fg(C_MUTE)),
        ]),
        Entry::Notice(n) => bar(vec![
            Span::styled("… ", fg(C_MUTE)),
            Span::styled(n.clone(), fg(C_MUTE)),
        ]),
        Entry::Raw(r) => bar(vec![Span::styled(format!("? {r}"), fg(C_DRIVER))]),
        Entry::Driver(m) => bar(vec![
            Span::styled("· ", fg(C_DRIVER)),
            Span::styled(m.clone(), fg(C_DRIVER)),
        ]),
        Entry::Sensor { name, passed } => {
            let c = if *passed { C_PASS } else { C_FAIL };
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
            let c = if *blocking > 0 { C_FAIL } else { C_ANUBIS };
            bar(vec![
                Span::styled("⚖ ", bold(C_ANUBIS)),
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
            let c = if ok { C_DONE } else { C_HALT };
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
                    fg(C_MUTE),
                ),
            ])
        }
        Entry::Halt(r) => Line::from(vec![
            Span::styled("⚠ ", bold(C_HALT)),
            Span::styled(r.clone(), fg(C_HALT)),
        ]),
        Entry::System(m) => Line::from(vec![
            Span::styled("✓ ", bold(C_DONE)),
            Span::styled(m.clone(), bold(C_DONE)),
        ]),
        // Banners are handled in `build_stream` (they need blank-line spacing and
        // reset the rail context); never reached here.
        Entry::Phase { .. } | Entry::Act(_) | Entry::Iter { .. } => Line::from(""),
    }
}

/// A phase banner: a heavy left mark, the id + title, then a rule to the edge.
fn phase_banner(id: &str, title: &str, width: usize) -> Line<'static> {
    let used = 2 + id.len() + 3 + title.len() + 1;
    Line::from(vec![
        Span::styled("▌ ", bold(C_TURN)),
        Span::styled(id.to_string(), bold(C_TURN)),
        Span::styled(" · ", fg(C_RULE)),
        Span::styled(title.to_string(), bold(C_AGENT)),
        Span::raw(" "),
        rule_to(width, used, C_RULE),
    ])
}

/// An act banner: a reversed-video pill in the act colour, then a tinted rule.
fn act_banner(act: Act, width: usize) -> Line<'static> {
    let c = act_color(Some(act));
    let label = format!(" {} ", act.label());
    let used = 2 + label.len() + 1;
    Line::from(vec![
        Span::raw("  "),
        Span::styled(
            label,
            Style::default()
                .fg(Color::Rgb(17, 18, 28))
                .bg(c)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        rule_to(width, used, c),
    ])
}

/// An iteration sub-banner inside the Build act.
fn iter_banner(n: u32, max: u32, act: Option<Act>, width: usize) -> Line<'static> {
    let c = act_color(act);
    let label = format!("◦ iteration {n}/{max} ");
    let used = 4 + label.len();
    Line::from(vec![
        Span::raw("    "),
        Span::styled(label, fg(c).add_modifier(Modifier::ITALIC)),
        rule_to(width, used, C_RULE),
    ])
}

/// Build the full set of stream lines, folding the rail/act context as we go and
/// expanding banners with a blank line of separation above them.
fn build_stream(s: &UiState, width: usize) -> Vec<Line<'static>> {
    let mut out: Vec<Line> = Vec::new();
    let mut act: Option<Act> = None;
    for e in &s.log {
        match e {
            Entry::Phase { id, title } => {
                if !out.is_empty() {
                    out.push(Line::from(""));
                }
                act = None;
                out.push(phase_banner(id, title, width));
            }
            Entry::Act(a) => {
                if !out.is_empty() {
                    out.push(Line::from(""));
                }
                act = Some(*a);
                out.push(act_banner(*a, width));
            }
            Entry::Iter { n, max } => out.push(iter_banner(*n, *max, act, width)),
            other => out.push(entry_line(other, act)),
        }
    }
    out
}

/// The agent pane's border title — the live attribution context.
fn stream_title(s: &UiState) -> Line<'static> {
    let mut spans = vec![Span::styled(" agent ", bold(C_AGENT))];
    if let Some(p) = &s.cur_phase {
        spans.push(Span::styled(format!("· {p} "), fg(C_TURN)));
    }
    if let Some(a) = s.cur_act {
        let c = act_color(Some(a));
        spans.push(Span::styled(format!("· {} ", a.label()), bold(c)));
        if a == Act::Build {
            if let Some((n, m)) = s.cur_iter {
                spans.push(Span::styled(format!("· iter {n}/{m} "), fg(c)));
            }
        }
    }
    Line::from(spans)
}

/// The phase glyph: lock prefix + status mark.
fn glyph(p: &Phase) -> &'static str {
    match (p.gated, p.status) {
        (true, PhaseStatus::Pending) => "🔒⬜",
        (true, PhaseStatus::InProgress) => "🔒🟡",
        (true, PhaseStatus::Done) => "🔒✅",
        (false, PhaseStatus::InProgress) => "  🟡",
        (false, PhaseStatus::Done) => "  ✅",
        (false, PhaseStatus::Pending) => "  ⬜",
    }
}

/// One ledger row as styled spans: outcome mark · phase · model · cost · tokens.
fn ledger_line(r: &RunRecord) -> Line<'static> {
    let ok = r.advanced && r.commit_made && r.gate_passed;
    let (mark, mc) = if ok { ("✔", C_DONE) } else { ("✗", C_FAIL) };
    let cost = r
        .cost_usd
        .map(|c| format!("${c:.4}"))
        .unwrap_or_else(|| "—".into());
    let toks = r.tokens.map(fmt_tokens).unwrap_or_else(|| "—".into());
    let model = r.model.as_deref().unwrap_or("—").to_string();
    Line::from(vec![
        Span::styled(format!("{mark} "), bold(mc)),
        Span::styled(format!("{} ", r.phase), fg(C_AGENT)),
        Span::styled(format!("{model} "), fg(C_MUTE)),
        Span::styled(format!("{cost} "), fg(C_SEAL)),
        Span::styled(toks, fg(C_TOOL)),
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
/// context panel): the eased colour-graded bar, then a right-hand readout. Three states:
/// - **live** (the agent streams `usage_update`, e.g. claude) — a coloured bar and
///   `pct  used / size` (red past the alert line);
/// - **declared, but no live usage** (`ctx_declared > 0 && !ctx_seen`, e.g. cursor —
///   it exposes its window size but streams no occupancy) — a dim bar and an honest,
///   agent-named note plus the window size, rather than a blank or a fake 0 %;
/// - **nothing yet** — "awaiting usage" (claude before its first update, or an agent
///   with neither).
fn render_context(f: &mut Frame, area: Rect, s: &UiState) {
    let shown = s.ctx_shown.clamp(0.0, 1.0);
    let size = s.effective_size();
    let live = ctx_ratio(s.ctx_used, size);

    let (right, rstyle, filled) = if s.ctx_seen && s.ctx_size > 0 {
        let style = if live >= CTX_ALERT {
            bold(C_FAIL)
        } else {
            fg(C_MUTE)
        };
        (
            format!(
                " {:>3.0}%   {} / {} ",
                live * 100.0,
                fmt_tokens(s.ctx_used),
                fmt_tokens(s.ctx_size)
            ),
            style,
            fg(ctx_color(shown)).add_modifier(Modifier::BOLD),
        )
    } else if s.ctx_declared > 0 {
        // The model declares a window but the agent streams no live occupancy: show the
        // window and say so, naming the agent. The fill is unknown, so the bar stays dim.
        (
            format!(
                " {} sends no live usage   — / {} ",
                s.cfg.agent,
                fmt_tokens(s.ctx_declared)
            ),
            fg(C_MUTE),
            fg(C_RULE),
        )
    } else {
        (" awaiting usage ".to_string(), fg(C_DRIVER), fg(C_RULE))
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
            // No left label — the model lives in the panel title; the bar spans the
            // full width. An empty label suppresses LineGauge's default percent.
            .label("")
            .ratio(shown)
            .filled_style(filled)
            .unfilled_style(fg(C_RULE))
            .filled_symbol("━")
            .unfilled_symbol("─"),
        cols[0],
    );
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(right, rstyle))),
        cols[1],
    );
}

fn ui(f: &mut Frame, s: &mut UiState, dt: FxDuration) {
    // Advance the context-gauge glide before laying anything out.
    s.tick_context(dt);

    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // header
            Constraint::Length(3), // context-window gauge strip
            Constraint::Min(0),    // body
            Constraint::Length(3), // footer
        ])
        .split(f.area());

    // ── Header: gradient wordmark + segmented status ──
    let model = s.model.as_deref().unwrap_or("—");
    let status_color = if s.done {
        C_DONE
    } else if s.status.starts_with("HALT") {
        C_HALT
    } else if s.running.is_some() {
        C_RUN
    } else {
        C_MUTE
    };
    let mut hspans = gradient_spans(" junji", GRAD_A, GRAD_B, Modifier::BOLD);
    hspans.extend([
        Span::styled("  │ ", fg(C_RULE)),
        Span::styled(format!("{} · {model}", s.cfg.agent), fg(C_TURN)),
        Span::styled("  │ ", fg(C_RULE)),
        Span::styled(format!("${:.4}", s.total_cost), fg(C_SEAL)),
        Span::styled("  │ ", fg(C_RULE)),
        // Σ = cumulative tokens spent this run (the gauge below shows *live* context).
        Span::styled(format!("Σ {} tok", fmt_tokens(s.total_tokens)), fg(C_TOOL)),
        Span::styled("  │ ", fg(C_RULE)),
        Span::styled(s.status.clone(), bold(status_color)),
    ]);
    f.render_widget(
        Paragraph::new(Line::from(hspans)).block(Block::bordered().border_style(fg(C_BORDER))),
        outer[0],
    );

    // ── Context-window gauge: its own padded strip, titled with the model it tracks
    //    so the bar reads as "this model's window" and has room to breathe. ──
    let ctx_model = short_model(s.ctx_model.as_deref().or(s.model.as_deref()).unwrap_or("—"));
    let ctx_block = Block::bordered()
        .title(Line::from(vec![
            Span::styled(" context ", bold(C_AGENT)),
            Span::styled(format!("· {ctx_model} "), fg(C_MUTE)),
        ]))
        .border_style(fg(C_BORDER));
    let ctx_inner = ctx_block.inner(outer[1]).inner(Margin::new(1, 0));
    f.render_widget(ctx_block, outer[1]);
    render_context(f, ctx_inner, s);

    // ── Body: the active view (cockpit or sessions); [w] toggles between them. ──
    let (stream_area, pulse_area) = match s.view {
        View::Cockpit => {
            let (stream, pulse) = render_cockpit_body(f, s, outer[2]);
            (Some(stream), Some(pulse))
        }
        View::Sessions => {
            render_sessions(f, s, outer[2]);
            (None, None)
        }
    };

    // ── Footer: status + escape-hatch keys + the view switch ([w]). ──
    let other_view = match s.view {
        View::Cockpit => "sessions",
        View::Sessions => "cockpit",
    };
    let mut fspans = vec![Span::styled(
        if s.done {
            " done — "
        } else {
            " autonomous — "
        },
        fg(C_MUTE),
    )];
    fspans.extend([
        Span::styled("[w]", bold(C_TURN)),
        Span::styled(format!(" {other_view}  "), fg(C_MUTE)),
    ]);
    if !s.done {
        fspans.extend([
            Span::styled("[x]", bold(C_HALT)),
            Span::styled(" stop  ", fg(C_MUTE)),
        ]);
    }
    fspans.extend([
        Span::styled("[q]", bold(C_TURN)),
        Span::styled(" quit ", fg(C_MUTE)),
    ]);
    f.render_widget(
        Paragraph::new(Line::from(fspans)).block(Block::bordered().border_style(fg(C_BORDER))),
        outer[3],
    );

    // ── Effects: drawn last, over the rendered widgets. A pane absent in the current
    //    view resolves to None, so its effect simply doesn't draw this frame. ──
    for anim in &mut s.anims {
        let area = match anim.target {
            FxTarget::Header => Some(outer[0]),
            FxTarget::Context => Some(outer[1]),
            FxTarget::Stream => stream_area,
            FxTarget::Full => Some(f.area()),
        };
        if let Some(area) = area {
            anim.fx.process(dt, f.buffer_mut(), area);
        }
    }
    s.anims.retain(|a| !a.fx.done());
    if let (Some(p), Some(area)) = (&mut s.pulse, pulse_area) {
        p.process(dt, f.buffer_mut(), area);
    }
}

/// Render the cockpit body — phases + recent runs (left) | the attributed agent stream
/// (right) — into `area`. Returns `(stream_area, pulse_area)` for the effects pass: the
/// stream rect a sweep plays over, and the phase-list rect the running-row pulse filters.
fn render_cockpit_body(f: &mut Frame, s: &UiState, area: Rect) -> (Rect, Rect) {
    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(38), Constraint::Percentage(62)])
        .split(area);

    let left = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
        .split(body[0]);

    // Phases — the running row in C_RUN (the pulse filters on exactly this colour).
    let items: Vec<ListItem> = s
        .phases
        .iter()
        .map(|p| {
            let running = s.running.as_deref() == Some(p.id.as_str());
            let body_style = if running {
                bold(C_RUN)
            } else if p.status == PhaseStatus::Done {
                fg(C_DONE)
            } else {
                fg(C_MUTE)
            };
            let marker = if running { "▶ " } else { "  " };
            ListItem::new(Line::from(vec![
                Span::styled(format!("{}{} ", marker, glyph(p)), body_style),
                Span::styled(format!("{} — {}", p.id, p.title), body_style),
            ]))
        })
        .collect();
    f.render_widget(
        List::new(items).block(
            Block::bordered()
                .title(Span::styled(" phases ", bold(C_AGENT)))
                .border_style(fg(C_BORDER)),
        ),
        left[0],
    );

    // Recent runs (ledger), newest last, scrolled to the bottom.
    let runs: Vec<Line> = s.ledger.iter().map(ledger_line).collect();
    let runs_h = left[1].height.saturating_sub(2);
    let runs_scroll = (runs.len() as u16).saturating_sub(runs_h);
    f.render_widget(
        Paragraph::new(runs)
            .block(
                Block::bordered()
                    .title(Span::styled(" runs · ledger ", bold(C_AGENT)))
                    .border_style(fg(C_BORDER)),
            )
            .scroll((runs_scroll, 0)),
        left[1],
    );

    // Agent stream — attributed lines, scrolled to the bottom.
    let stream_w = body[1].width.saturating_sub(2) as usize;
    let lines = build_stream(s, stream_w);
    let inner_h = body[1].height.saturating_sub(2);
    let scroll = (lines.len() as u16).saturating_sub(inner_h);
    f.render_widget(
        Paragraph::new(lines)
            .block(
                Block::bordered()
                    .title(stream_title(s))
                    .border_style(fg(C_BORDER)),
            )
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0)),
        body[1],
    );

    (body[1], left[0])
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

/// A fixed-width inline context bar as styled spans — `width` cells, the filled portion
/// coloured by fill (green→amber→red), the remainder dim. `ratio` is clamped to `0..=1`.
fn inline_bar(ratio: f64, width: usize) -> Vec<Span<'static>> {
    let ratio = ratio.clamp(0.0, 1.0);
    let filled = ((ratio * width as f64).round() as usize).min(width);
    vec![
        Span::styled(
            "━".repeat(filled),
            fg(ctx_color(ratio)).add_modifier(Modifier::BOLD),
        ),
        Span::styled("─".repeat(width - filled), fg(C_RULE)),
    ]
}

/// One sessions-view row: outcome mark · age · phase — title · model · context bar · stats.
/// `used`/`size` drive the bar (used of size). When `size` is known but `used` isn't — an
/// agent that streams no live usage (cursor) — the bar stays dim and the stats show the
/// window only, never a fake 0 %.
#[allow(clippy::too_many_arguments)]
fn session_line(
    mark: &str,
    mark_color: Color,
    when: &str,
    label: &str,
    used: Option<u64>,
    size: Option<u64>,
    bar_w: usize,
) -> Line<'static> {
    let mut spans = vec![
        Span::styled(format!("{mark} "), bold(mark_color)),
        Span::styled(format!("{when:>9}  "), fg(C_DRIVER)),
        Span::styled(format!("{label}  "), fg(C_AGENT)),
    ];
    match (used, size) {
        (Some(u), Some(sz)) if sz > 0 => {
            let ratio = ctx_ratio(u, sz);
            spans.extend(inline_bar(ratio, bar_w));
            let stat = if ratio >= CTX_ALERT { C_FAIL } else { C_MUTE };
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
            spans.extend(inline_bar(0.0, bar_w));
            spans.push(Span::styled(
                format!("  — / {}", fmt_tokens(sz)),
                fg(C_DRIVER),
            ));
        }
        _ => {
            spans.extend(inline_bar(0.0, bar_w));
            spans.push(Span::styled("  —".to_string(), fg(C_DRIVER)));
        }
    }
    Line::from(spans)
}

/// The sessions view: every run from the ledger plus the in-flight session, each showing
/// what it ran (phase → title · model), when, and a context-fill bar — the per-session
/// view of the window the header gauges live. `[w]` toggles it with the cockpit.
fn render_sessions(f: &mut Frame, s: &UiState, area: Rect) {
    const BAR_W: usize = 16;
    let now = ledger::now_unix();
    let title_of = |id: &str| {
        s.phases
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.title.clone())
            .unwrap_or_default()
    };
    let label_of = |id: &str, model: &str| {
        let t = title_of(id);
        if t.is_empty() {
            format!("{id} · {model}")
        } else {
            format!("{id} — {t} · {model}")
        }
    };

    let mut lines: Vec<Line> = Vec::new();
    for r in &s.ledger {
        let ok = r.advanced && r.commit_made && r.gate_passed;
        let (mark, mc) = if ok { ("✔", C_DONE) } else { ("✗", C_FAIL) };
        let when = fmt_age(now.saturating_sub(r.ended_at_unix));
        let model = r.model.as_deref().map(short_model).unwrap_or_default();
        lines.push(session_line(
            mark,
            mc,
            &when,
            &label_of(&r.phase, &model),
            r.tokens,
            r.context_size,
            BAR_W,
        ));
    }
    // The in-flight session, if a phase is running — the live window the header gauges.
    if let Some(id) = &s.running {
        let model = s
            .ctx_model
            .as_deref()
            .or(s.model.as_deref())
            .map(short_model)
            .unwrap_or_default();
        let used = s.ctx_seen.then_some(s.ctx_used);
        let size = (s.effective_size() > 0).then(|| s.effective_size());
        lines.push(session_line(
            "●",
            C_RUN,
            "live",
            &label_of(id, &model),
            used,
            size,
            BAR_W,
        ));
    }
    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            "  no sessions yet — they appear here as phases run",
            fg(C_DRIVER),
        )));
    }

    let inner_h = area.height.saturating_sub(2);
    let scroll = (lines.len() as u16).saturating_sub(inner_h);
    f.render_widget(
        Paragraph::new(lines)
            .block(
                Block::bordered()
                    .title(Line::from(vec![
                        Span::styled(" sessions ", bold(C_AGENT)),
                        Span::styled("· context window per run ", fg(C_MUTE)),
                    ]))
                    .border_style(fg(C_BORDER)),
            )
            .scroll((scroll, 0)),
        area,
    );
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
    let sup = Supervisor::new(cfg.clone(), connector);

    let (ev_tx, mut ev_rx) = unbounded_channel::<SupervisorEvent>();
    let (ctrl_tx, ctrl_rx) = unbounded_channel::<Control>();
    let drive = tokio::spawn(sup.drive(ctrl_rx, ev_tx));

    let (key_tx, mut key_rx) = unbounded_channel::<Event>();
    let quit = Arc::new(AtomicBool::new(false));
    spawn_input(key_tx, quit.clone());

    let mut terminal = ratatui::init();
    let mut state = UiState::new(cfg);
    // ~30fps so effects animate smoothly even when no events arrive.
    let mut tick = tokio::time::interval(Duration::from_millis(33));

    let res: Result<()> = 'main: loop {
        let now = Instant::now();
        let dt: FxDuration = now.duration_since(state.last_draw).into();
        state.last_draw = now;
        if let Err(e) = terminal.draw(|f| ui(f, &mut state, dt)) {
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
                        KeyCode::Char('x') => {
                            let _ = ctrl_tx.send(Control::Abort);
                        }
                        // Window switch: cycle the body view (cockpit ↔ sessions). The
                        // next loop iteration redraws in the new view.
                        KeyCode::Char('w') => state.view = state.view.next(),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn test_cfg() -> RunConfig {
        cfg_for("claude")
    }

    fn cfg_for(agent: &str) -> RunConfig {
        RunConfig {
            repo: std::path::PathBuf::from("."),
            working_folder: std::path::PathBuf::from(".junji"),
            agent: agent.into(),
            model: None,
            effort: None,
            allow_gated: false,
            run_once: false,
            permission: acp_connector::PermissionMode::default(),
            anubis: None,
        }
    }

    #[test]
    fn tokens_format_compactly() {
        assert_eq!(fmt_tokens(0), "0");
        assert_eq!(fmt_tokens(950), "950");
        assert_eq!(fmt_tokens(18_000), "18.0k");
        assert_eq!(fmt_tokens(1_200_000), "1.2M");
    }

    #[test]
    fn context_ratio_clamps_to_unit() {
        assert_eq!(ctx_ratio(0, 0), 0.0); // no window known yet
        assert_eq!(ctx_ratio(100, 200), 0.5);
        assert_eq!(ctx_ratio(300, 200), 1.0); // never exceeds full — LineGauge would panic
    }

    #[test]
    fn context_colour_degrades_green_to_red() {
        assert_eq!(ctx_color(0.0), Color::Rgb(74, 222, 128)); // green when near-empty
        assert_eq!(ctx_color(CTX_WARN), Color::Rgb(251, 191, 36)); // amber at the warn line
        assert_eq!(ctx_color(1.0), Color::Rgb(248, 113, 113)); // red when full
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
        s.apply_event(SupervisorEvent::Progress(ProgressEvent::Model(
            "opus".into(),
        )));
        s.apply_event(SupervisorEvent::Progress(ProgressEvent::Usage {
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
        s.apply_event(SupervisorEvent::Progress(ProgressEvent::Model(
            "opus".into(),
        )));
        s.apply_event(SupervisorEvent::Progress(ProgressEvent::ContextWindow {
            size: 200_000,
        }));
        s.apply_event(SupervisorEvent::Progress(ProgressEvent::Usage {
            used: 180_000,
            size: 200_000,
        }));
        s.apply_event(SupervisorEvent::Progress(ProgressEvent::Model(
            "sonnet".into(),
        )));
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
        s.apply_event(SupervisorEvent::Progress(ProgressEvent::Model(
            "claude-sonnet-4-6[context=200k]".into(),
        )));
        s.apply_event(SupervisorEvent::Progress(ProgressEvent::ContextWindow {
            size: 200_000,
        }));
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
            s.apply_event(SupervisorEvent::Progress(ProgressEvent::Model(
                "claude-sonnet-4-6[context=200k]".into(),
            )));
            s.apply_event(SupervisorEvent::Progress(ProgressEvent::ContextWindow {
                size: 200_000,
            }));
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
    fn view_cycles_with_w() {
        assert_eq!(View::Cockpit.next(), View::Sessions);
        assert_eq!(View::Sessions.next(), View::Cockpit);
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
        let spans = inline_bar(0.5, 10);
        assert_eq!(spans[0].content.chars().count(), 5);
        assert_eq!(spans[1].content.chars().count(), 5);
        // clamped at the ends.
        assert_eq!(inline_bar(0.0, 8)[0].content.chars().count(), 0);
        assert_eq!(inline_bar(2.0, 8)[1].content.chars().count(), 0);
    }

    fn session_record(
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
            ended_at_unix,
        }
    }

    #[test]
    fn sessions_view_lists_runs_with_context_bars() {
        let now = ledger::now_unix();
        let frame = render(100, 16, |s| {
            s.view = View::Sessions;
            s.phases = vec![Phase {
                id: "P0".into(),
                title: "scaffold".into(),
                status: PhaseStatus::Done,
                gated: false,
            }];
            s.ledger = vec![
                // claude: used + window known ⇒ a real 60% bar.
                session_record(
                    "P0",
                    true,
                    Some(120_000),
                    Some(200_000),
                    now.saturating_sub(125),
                ),
                // cursor: window known, no usage ⇒ "— / 200.0k", no fake percentage.
                session_record("P1", true, None, Some(200_000), now.saturating_sub(30)),
            ];
        });
        eprintln!("\n{frame}");
        for needle in ["sessions", "P0", "scaffold", "ago", "60%", "— / 200.0k"] {
            assert!(
                frame.contains(needle),
                "sessions frame missing {needle:?}\n{frame}"
            );
        }
        // A context bar is drawn (filled + unfilled glyphs).
        assert!(frame.contains('━') && frame.contains('─'));
    }

    #[test]
    fn rail_colour_tracks_the_act() {
        assert_eq!(act_color(None), C_TURN);
        assert_eq!(act_color(Some(Act::Plan)), C_PLAN);
        assert_eq!(act_color(Some(Act::Build)), C_BUILD);
        assert_eq!(act_color(Some(Act::Seal)), C_SEAL);
    }

    #[test]
    fn gradient_spans_one_per_char() {
        let spans = gradient_spans("junji", GRAD_A, GRAD_B, Modifier::BOLD);
        assert_eq!(spans.len(), 5);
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
        let lines = build_stream(&s, 40);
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
            s.apply_event(SupervisorEvent::Progress(ProgressEvent::Model(
                "opus".into(),
            )));
            s.apply_event(SupervisorEvent::Progress(ProgressEvent::Usage {
                used: 124_000,
                size: 200_000,
            }));
            s.apply_event(SupervisorEvent::ActStarted { act: Act::Plan });
            s.apply_event(SupervisorEvent::Progress(ProgressEvent::Thought(
                "The gate oracle must compare stdout byte-for-byte.\n".into(),
            )));
            s.apply_event(SupervisorEvent::Progress(ProgressEvent::AgentText(
                "Reading HOW-WE-WORK and drafting the plan…\n".into(),
            )));
            s.apply_event(SupervisorEvent::ActStarted { act: Act::Build });
            s.apply_event(SupervisorEvent::IterationStarted { n: 2, max: 3 });
            s.apply_event(SupervisorEvent::Progress(ProgressEvent::ToolCall {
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
            s.apply_event(SupervisorEvent::Progress(ProgressEvent::AgentText(
                "Fixing the off-by-one in the parser.\n".into(),
            )));
        });
        // Dumped for manual inspection under `--nocapture`.
        eprintln!("\n{frame}");
        for needle in [
            "junji",
            "phases",
            "agent",
            "P3",
            "PLAN",
            "BUILD",
            "iteration 2/3",
            "sensor gate",
            "judge",
            "wire the gate",
            "The gate oracle must compare",
            "context", // the live context-window gauge panel title
            "62%",     // 124k / 200k of the window, rendered in the gauge stats
        ] {
            assert!(frame.contains(needle), "frame missing {needle:?}\n{frame}");
        }
        // Reasoning renders as text, never the raw 💭 emoji (the old bug).
        assert!(
            !frame.contains('💭'),
            "thoughts must render as text, not 💭\n{frame}"
        );
    }
}
