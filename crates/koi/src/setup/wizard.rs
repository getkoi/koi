//! The interactive `koi setup` (framework ADR-0016): a live region at the bottom of the
//! terminal that welcomes, shows the detected agents, asks what to install, installs it and
//! leaves one line per finished stage in the scrollback.

use super::{steps, tilde, Plan, Runner, Source, Step};
use crate::ui::{self, accent, bad, bold, ink, mute, ok, span, warn, Pond};
use crate::VERSION;
use anyhow::{anyhow, Context as _, Result};
use koi_shared::agents::{Agent, Homes, AGENTS};
use ratatui::backend::Backend;
use ratatui::crossterm::cursor::MoveTo;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::crossterm::execute;
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Widget};
use ratatui::{Frame, Terminal, TerminalOptions, Viewport};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use tachyonfx::{fx, Effect, Interpolation};

/// What the wizard starts from: the flags, and what koi found on this machine.
pub struct Context<'a> {
    /// `--agent` ids; when empty the detected agents start selected.
    pub preselected: &'a [String],
    pub detected: &'a [Agent],
    /// Whether the helper skill starts on (`--no-helper-skill` turns it off).
    pub helper: bool,
    /// Whether yokai may be offered (`--no-yokai` withholds it).
    pub yokai: bool,
    /// `--source`, when given; otherwise the wizard asks if npx exists.
    pub source: Option<Source>,
    pub npx: bool,
    pub installed_yokai: Option<&'a (PathBuf, String)>,
    pub homes: &'a Homes,
    pub location: &'a str,
}

/// Rows of the live region: the welcome logo plus a margin above and below.
const HEIGHT: u16 = 16;
const TAGLINE: &str = "Long engineering work, carried across sessions.";
/// The logo's width in columns on the welcome screen and in the banner it leaves behind.
const WELCOME_LOGO: usize = 28;
const BANNER_LOGO: usize = 20;
const WELCOME: Duration = Duration::from_millis(3400);
/// The least width that fits the welcome logo beside its text.
const WELCOME_WIDTH: u16 = 84;
/// How long a finished install step stays the active row, so a fast install can be read.
const STEP_BEAT: Duration = Duration::from_millis(140);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    Welcome,
    Detect,
    Pick,
    Options,
    Install,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ask {
    Yokai,
    Helper,
    Source,
}

/// One two-way question on the options screen.
struct Choice {
    ask: Ask,
    name: &'static str,
    sides: [&'static str; 2],
    /// Whether the first side is chosen.
    first: bool,
    what: String,
}

struct AgentRow {
    agent: Agent,
    found: bool,
    dir: String,
}

/// The wizard's answers so far. No terminal, no clock: keys in, a plan out.
struct Answers {
    agents: Vec<AgentRow>,
    picked: Vec<bool>,
    cursor: usize,
    choices: Vec<Choice>,
    choice: usize,
    /// Set when Enter was pressed with no agent picked.
    nothing_picked: bool,
    /// The source when the wizard does not ask.
    source: Source,
    /// Said under the options title, when yokai is already current.
    note: Option<String>,
}

impl Answers {
    fn new(ctx: &Context) -> Self {
        let agents: Vec<AgentRow> = AGENTS
            .into_iter()
            .map(|agent| AgentRow {
                agent,
                found: ctx.detected.contains(&agent),
                dir: tilde(&agent.install_dir(ctx.homes), ctx.homes),
            })
            .collect();
        let picked = agents
            .iter()
            .map(|row| {
                if ctx.preselected.is_empty() {
                    row.found
                } else {
                    ctx.preselected.iter().any(|id| id == row.agent.id)
                }
            })
            .collect();

        let mut choices = Vec::new();
        let mut note = None;
        match ctx.installed_yokai {
            Some((path, version)) if version == VERSION => {
                note = Some(format!(
                    "yokai {version} is already installed at {}.",
                    tilde(path, ctx.homes)
                ));
            }
            _ if !ctx.yokai => {}
            other => choices.push(Choice {
                ask: Ask::Yokai,
                name: "yokai driver",
                sides: ["Yes", "No"],
                first: true,
                what: match other {
                    Some((_, version)) => format!("updates yokai {version} to {VERSION}"),
                    None => "runs phases unattended, checks each on disk".into(),
                },
            }),
        }
        choices.push(Choice {
            ask: Ask::Helper,
            name: "yokai helper skill",
            sides: ["Yes", "No"],
            first: ctx.helper,
            what: "prepares checks and model tiers".into(),
        });
        if ctx.source.is_none() && ctx.npx {
            choices.push(Choice {
                ask: Ask::Source,
                name: "skills from",
                sides: ["release", "npx"],
                first: true,
                what: "the release matches this koi; npx follows the main branch".into(),
            });
        }
        Self {
            agents,
            picked,
            cursor: 0,
            choices,
            choice: 0,
            nothing_picked: false,
            source: ctx.source.unwrap_or(Source::Archive),
            note,
        }
    }

    /// Handles a key on `stage`; true when it finishes the stage.
    fn key(&mut self, stage: Stage, code: KeyCode) -> bool {
        match stage {
            Stage::Welcome | Stage::Detect => matches!(code, KeyCode::Enter | KeyCode::Char(' ')),
            Stage::Pick => {
                match code {
                    KeyCode::Up | KeyCode::Char('k') => self.cursor = self.cursor.saturating_sub(1),
                    KeyCode::Down | KeyCode::Char('j') => {
                        self.cursor = (self.cursor + 1).min(self.agents.len() - 1)
                    }
                    KeyCode::Char(' ') => {
                        self.picked[self.cursor] = !self.picked[self.cursor];
                        self.nothing_picked = false;
                    }
                    KeyCode::Enter => {
                        self.nothing_picked = !self.picked.contains(&true);
                        return !self.nothing_picked;
                    }
                    _ => {}
                }
                false
            }
            Stage::Options => {
                match code {
                    KeyCode::Up | KeyCode::Char('k') => self.choice = self.choice.saturating_sub(1),
                    KeyCode::Down | KeyCode::Char('j') => {
                        self.choice = (self.choice + 1).min(self.choices.len() - 1)
                    }
                    KeyCode::Left | KeyCode::Char('h') | KeyCode::Char('y') => {
                        self.choices[self.choice].first = true
                    }
                    KeyCode::Right | KeyCode::Char('l') | KeyCode::Char('n') => {
                        self.choices[self.choice].first = false
                    }
                    KeyCode::Char(' ') | KeyCode::Tab => {
                        let choice = &mut self.choices[self.choice];
                        choice.first = !choice.first;
                    }
                    KeyCode::Enter => return true,
                    _ => {}
                }
                false
            }
            Stage::Install => false,
        }
    }

    fn chose(&self, ask: Ask) -> Option<bool> {
        self.choices.iter().find(|c| c.ask == ask).map(|c| c.first)
    }

    fn plan(&self) -> Plan {
        Plan {
            agents: self
                .agents
                .iter()
                .zip(&self.picked)
                .filter(|(_, on)| **on)
                .map(|(row, _)| row.agent)
                .collect(),
            helper: self.chose(Ask::Helper).unwrap_or(false),
            source: match self.chose(Ask::Source) {
                Some(true) => Source::Archive,
                Some(false) => Source::Npx,
                None => self.source,
            },
            yokai: self.chose(Ask::Yokai).unwrap_or(false),
        }
    }

    fn picked_names(&self) -> String {
        let names: Vec<&str> = self
            .agents
            .iter()
            .zip(&self.picked)
            .filter(|(_, on)| **on)
            .map(|(row, _)| row.agent.name)
            .collect();
        names.join(", ")
    }
}

/// The install as the screen shows it: the worker thread reports each finished step, and the
/// screen follows no faster than one step per `STEP_BEAT`.
struct Progress {
    labels: Vec<(String, String)>,
    /// How long each finished step took, in order.
    took: Vec<Duration>,
    failed: Option<String>,
    /// Steps shown as finished.
    shown: usize,
    last_shown: Instant,
    from: Receiver<(Duration, Result<(), String>)>,
}

impl Progress {
    fn start(plan: &Plan, list: Vec<Step>, homes: &Homes) -> Self {
        let labels = list
            .iter()
            .map(|step| (step.label(), step.detail(homes)))
            .collect();
        let (to, from) = mpsc::channel();
        let mut runner = Runner::new(plan, true);
        std::thread::spawn(move || {
            for step in &list {
                let began = Instant::now();
                let result = runner.run(step).map_err(|e| format!("{e:#}"));
                let failed = result.is_err();
                if to.send((began.elapsed(), result)).is_err() || failed {
                    break;
                }
            }
        });
        Self {
            labels,
            took: Vec::new(),
            failed: None,
            shown: 0,
            last_shown: Instant::now(),
            from,
        }
    }

    /// Takes in what the worker reported and moves the shown progress one beat.
    fn tick(&mut self) {
        while let Ok((took, result)) = self.from.try_recv() {
            match result {
                Ok(()) => self.took.push(took),
                Err(message) => self.failed = Some(message),
            }
        }
        let beat = if ui::reduced_motion() {
            Duration::ZERO
        } else {
            STEP_BEAT
        };
        if self.shown < self.took.len() && self.last_shown.elapsed() >= beat {
            self.shown += 1;
            self.last_shown = Instant::now();
        }
    }

    /// The step that failed and why, once the screen has caught up with it.
    fn failure(&self) -> Option<(usize, &str)> {
        match &self.failed {
            Some(message) if self.shown == self.took.len() => Some((self.shown, message)),
            _ => None,
        }
    }

    fn done(&self) -> bool {
        self.shown == self.labels.len() && self.last_shown.elapsed() >= Duration::from_millis(400)
    }

    fn lines(&self, t: Duration) -> Vec<Line<'static>> {
        let mut lines = Vec::new();
        for (i, (label, detail)) in self.labels.iter().enumerate() {
            let label = format!("{label:<32}");
            lines.push(if i < self.shown {
                Line::from(vec![
                    span("  ✓ ", ok()),
                    span(label, ink()),
                    span(format!("{detail:<40}"), mute()),
                    // Copies take a few milliseconds; a time is worth showing from 0.1s.
                    span(
                        if self.took[i] >= Duration::from_millis(50) {
                            ui::secs(self.took[i])
                        } else {
                            String::new()
                        },
                        mute(),
                    ),
                ])
            } else if i > self.shown {
                Line::from(vec![span("  · ", mute()), span(label, mute())])
            } else if self.failure().is_some() {
                Line::from(vec![
                    span("  ✗ ", bad()),
                    span(label, bold()),
                    span(detail.clone(), mute()),
                ])
            } else {
                Line::from(vec![
                    span(format!("  {} ", ui::spinner(t)), accent()),
                    span(label, bold()),
                    span(detail.clone(), mute()),
                ])
            });
        }
        let total = self.labels.len().max(1);
        let mut overall = vec![span("  ", ink())];
        overall.extend(ui::bar(self.shown as f64 / total as f64, 30));
        overall.push(span(
            format!(
                "  {} of {}   {}",
                self.shown,
                self.labels.len(),
                ui::secs(t)
            ),
            mute(),
        ));
        lines.push(Line::default());
        lines.push(Line::from(overall));
        lines
    }
}

/// The wizard on screen: the answers, the stage, and the clocks that animate it.
struct Screen<'a> {
    ctx: &'a Context<'a>,
    answers: Answers,
    stage: Stage,
    boot: Instant,
    since: Instant,
    last_draw: Instant,
    reveal: Option<Effect>,
    progress: Option<Progress>,
}

impl<'a> Screen<'a> {
    fn new(ctx: &'a Context<'a>) -> Self {
        let now = Instant::now();
        Self {
            ctx,
            answers: Answers::new(ctx),
            stage: Stage::Welcome,
            boot: now,
            since: now,
            last_draw: now,
            reveal: None,
            progress: None,
        }
    }

    fn enter(&mut self, stage: Stage) {
        self.stage = stage;
        self.since = Instant::now();
        self.reveal = (!ui::reduced_motion()).then(|| {
            let ms = if stage == Stage::Welcome { 900 } else { 240 };
            fx::coalesce((ms, Interpolation::QuadOut))
        });
        if stage == Stage::Install {
            let plan = self.answers.plan();
            let list = steps(&plan, self.ctx.homes, self.ctx.location);
            self.progress = Some(Progress::start(&plan, list, self.ctx.homes));
        }
    }

    fn next(&self) -> Stage {
        match self.stage {
            Stage::Welcome => Stage::Detect,
            Stage::Detect => Stage::Pick,
            Stage::Pick => Stage::Options,
            Stage::Options | Stage::Install => Stage::Install,
        }
    }

    /// When agent `i` shows up on the detect screen, and when its answer does.
    fn detect_at(i: usize) -> (Duration, Duration) {
        let i = i as u64;
        (
            Duration::from_millis(80 * i),
            Duration::from_millis(300 + 120 * i),
        )
    }

    /// Whether the stage ends on its own now.
    fn finished(&self) -> bool {
        let t = self.since.elapsed();
        match self.stage {
            Stage::Welcome => t > WELCOME,
            Stage::Detect => t > Self::detect_at(AGENTS.len() - 1).1 + Duration::from_millis(450),
            Stage::Install => self.progress.as_ref().is_some_and(Progress::done),
            Stage::Pick | Stage::Options => false,
        }
    }

    /// What `koi setup` leaves at the top of its output.
    fn banner(&self, width: u16) -> Vec<Line<'static>> {
        let title = Line::from(vec![
            span("koi setup", bold()),
            span(format!("  {VERSION}"), mute()),
        ]);
        let tagline = Line::from(span(TAGLINE, mute()));
        if (width as usize) < BANNER_LOGO + 5 + TAGLINE.len() {
            let indent = |line: Line<'static>| {
                let mut spans = vec![span("  ", ink())];
                spans.extend(line.spans);
                Line::from(spans)
            };
            return vec![
                Line::default(),
                indent(title),
                indent(tagline),
                Line::default(),
            ];
        }
        let mut text = vec![Line::default(); BANNER_LOGO / 4 - 1];
        text.extend([title, tagline]);
        let mut lines = vec![Line::default()];
        lines.extend(ui::beside(
            ui::logo_lines(BANNER_LOGO, Pond::STILL),
            BANNER_LOGO,
            text,
        ));
        lines.push(Line::default());
        lines
    }

    /// What a finished stage leaves in the scrollback.
    fn receipt(&self, width: u16) -> Vec<Line<'static>> {
        let (label, value) = match self.stage {
            Stage::Welcome => return self.banner(width),
            Stage::Detect => {
                let found = self.answers.agents.iter().filter(|a| a.found).count();
                (
                    "Agents",
                    format!("{found} of {} found", self.answers.agents.len()),
                )
            }
            Stage::Pick => ("Skills for", self.answers.picked_names()),
            Stage::Options => {
                let plan = self.answers.plan();
                let mut extras = Vec::new();
                if plan.yokai {
                    extras.push("yokai driver");
                }
                if plan.helper {
                    extras.push("yokai helper skill");
                }
                if plan.source == Source::Npx {
                    extras.push("skills through npx");
                }
                let value = if extras.is_empty() {
                    "the junji skill only".into()
                } else {
                    extras.join(", ")
                };
                ("Also", value)
            }
            Stage::Install => {
                let steps = self.progress.as_ref().map_or(0, |p| p.labels.len());
                (
                    "Installed",
                    format!("{steps} steps in {}", ui::secs(self.since.elapsed())),
                )
            }
        };
        vec![Line::from(vec![
            span("  ✓ ", ok()),
            span(format!("{label:<12}"), mute()),
            span(value, ink()),
        ])]
    }

    /// The current stage below the header: title, subtitle, rows, and the key hints.
    fn body(&self) -> (String, String, Vec<Line<'static>>, Line<'static>) {
        let t = self.since.elapsed();
        let hints = |text: &str| Line::from(span(format!("  {text}"), mute()));
        match self.stage {
            Stage::Welcome => (String::new(), String::new(), Vec::new(), Line::default()),
            Stage::Detect => {
                let mut lines = Vec::new();
                for (i, row) in self.answers.agents.iter().enumerate() {
                    let (appears, answers) = Self::detect_at(i);
                    if t < appears {
                        break;
                    }
                    let name = format!("{:<14}", row.agent.name);
                    lines.push(if t < answers {
                        Line::from(vec![
                            span(format!("  {} ", ui::spinner(t)), accent()),
                            span(name, ink()),
                            span("looking…", mute()),
                        ])
                    } else if row.found {
                        Line::from(vec![
                            span("  ✓ ", ok()),
                            span(name, ink()),
                            span(row.dir.clone(), mute()),
                        ])
                    } else {
                        Line::from(vec![
                            span("  · ", mute()),
                            span(name, mute()),
                            span("not found", mute()),
                        ])
                    });
                }
                (
                    "Looking for your coding agents".into(),
                    "koi installs the junji skill where each agent reads skills.".into(),
                    lines,
                    Line::default(),
                )
            }
            Stage::Pick => {
                let lines = self
                    .answers
                    .agents
                    .iter()
                    .enumerate()
                    .map(|(i, row)| {
                        let here = i == self.answers.cursor;
                        let on = self.answers.picked[i];
                        Line::from(vec![
                            span(if here { "  › " } else { "    " }, accent()),
                            span(
                                if on { "■ " } else { "□ " },
                                if on { accent() } else { mute() },
                            ),
                            span(
                                format!("{:<14}", row.agent.name),
                                if here { bold() } else { ink() },
                            ),
                            span(
                                if row.found {
                                    row.dir.clone()
                                } else {
                                    format!("{}  (not detected)", row.dir)
                                },
                                mute(),
                            ),
                        ])
                    })
                    .collect();
                let sub = if self.ctx.detected.is_empty() {
                    "None was detected. koi installs only for the agents you select."
                } else if self.ctx.preselected.is_empty() {
                    "Detected agents are already selected."
                } else {
                    "The agents you named are already selected."
                };
                let hint = if self.answers.nothing_picked {
                    Line::from(span("  pick at least one agent with space", warn()))
                } else {
                    hints("↑↓ move   space toggle   enter confirm   esc cancel")
                };
                (
                    "Which agents get the junji skill?".into(),
                    sub.into(),
                    lines,
                    hint,
                )
            }
            Stage::Options => {
                let lines = self
                    .answers
                    .choices
                    .iter()
                    .enumerate()
                    .map(|(i, choice)| {
                        let here = i == self.answers.choice;
                        let side = |first: bool| {
                            let text = format!(" {} ", choice.sides[usize::from(!first)]);
                            if choice.first == first {
                                span(text, ui::chosen())
                            } else {
                                span(text, mute())
                            }
                        };
                        let sides = choice.sides[0].len() + choice.sides[1].len() + 4;
                        Line::from(vec![
                            span(if here { "  › " } else { "    " }, accent()),
                            span(
                                format!("{:<20}", choice.name),
                                if here { bold() } else { ink() },
                            ),
                            side(true),
                            side(false),
                            span(" ".repeat(15usize.saturating_sub(sides)), ink()),
                            span(choice.what.clone(), mute()),
                        ])
                    })
                    .collect();
                let sub = match &self.answers.note {
                    Some(note) => note.clone(),
                    None => format!("Everything installs at koi {VERSION}."),
                };
                (
                    "Anything else from this release?".into(),
                    sub,
                    lines,
                    hints("↑↓ move   ←→ change   enter install   esc cancel"),
                )
            }
            Stage::Install => {
                let npx = self.answers.plan().source == Source::Npx;
                (
                    "Installing".into(),
                    if npx {
                        "npx fetches the skills; koi does not check them against the release."
                    } else {
                        "The skills archive is checked against the release checksum."
                    }
                    .into(),
                    self.progress
                        .as_ref()
                        .map(|p| p.lines(t))
                        .unwrap_or_default(),
                    Line::default(),
                )
            }
        }
    }

    /// The welcome screen: the two koi swim in and circle while the greeting types itself.
    fn render_welcome(&self, f: &mut Frame) {
        let t = self.since.elapsed();
        let ms = t.as_millis() as u64;
        let greeting = "Welcome to koi";
        let typed = (ms.saturating_sub(350) / 45).min(greeting.len() as u64) as usize;
        let mut first = vec![span(&greeting[..typed], bold())];
        if typed < greeting.len() {
            first.push(span("▏", accent()));
        }
        let after = |at: u64, line: Line<'static>| if ms > at { line } else { Line::default() };
        let text = vec![
            Line::from(first),
            Line::default(),
            after(1250, Line::from(span(TAGLINE, ink()))),
            after(1550, Line::from(span(format!("version {VERSION}"), mute()))),
            Line::default(),
            after(
                2000,
                Line::from(vec![
                    span(format!("{} ", ui::spinner(t)), accent()),
                    span("Setting up", ink()),
                    span("   enter to skip", mute()),
                ]),
            ),
        ];
        let rows = text.len() as u16;
        let area = f.area();
        let side = WELCOME_LOGO as u16;
        let (x, y) = if area.width >= WELCOME_WIDTH {
            let logo = Rect::new(area.x + 3, area.y + 1, side, side / 2).intersection(area);
            f.render_widget(
                Paragraph::new(ui::logo_lines(WELCOME_LOGO, Pond::entering(t, WELCOME))),
                logo,
            );
            (
                logo.right() + 4,
                logo.y + (side / 2).saturating_sub(rows) / 2,
            )
        } else {
            (area.x + 2, area.y + 1)
        };
        let text_area = Rect::new(x, y, area.right().saturating_sub(x), rows);
        f.render_widget(Paragraph::new(text), text_area.intersection(area));
    }

    fn render(&mut self, f: &mut Frame) {
        let dt = self.last_draw.elapsed();
        self.last_draw = Instant::now();
        let area = f.area();
        let effect_area = if self.stage == Stage::Welcome {
            self.render_welcome(f);
            area
        } else {
            let (title, sub, body, hints) = self.body();
            let step = match self.stage {
                Stage::Welcome => 0,
                Stage::Detect => 1,
                Stage::Pick => 2,
                Stage::Options => 3,
                Stage::Install => 4,
            };
            let dots: String = (1..=4).map(|i| if i <= step { '●' } else { '○' }).collect();
            let mut lines = vec![
                Line::default(),
                ui::header(area.width, self.boot.elapsed(), &format!("setup  {dots}")),
                Line::default(),
                Line::from(span(format!("  {title}"), bold())),
                Line::from(span(format!("  {sub}"), mute())),
                Line::default(),
            ];
            lines.extend(body);
            f.render_widget(Paragraph::new(lines), area);
            let row = Rect::new(area.x, area.bottom().saturating_sub(1), area.width, 1);
            f.render_widget(Paragraph::new(hints), row.intersection(area));
            // The header stays put between stages; only what is under it is revealed.
            Rect::new(
                area.x,
                area.y.saturating_add(3).min(area.bottom()),
                area.width,
                area.height.saturating_sub(3),
            )
        };
        if let Some(effect) = &mut self.reveal {
            effect.process(dt.into(), f.buffer_mut(), effect_area);
            if effect.done() {
                self.reveal = None;
            }
        }
    }

    /// What stays on screen when everything is installed.
    fn summary(&self) -> Vec<Line<'static>> {
        let row = |name: &str, value: Vec<ratatui::text::Span<'static>>| {
            let mut spans = vec![span(format!("    {name:<14}"), mute())];
            spans.extend(value);
            Line::from(spans)
        };
        let mut lines = vec![
            Line::default(),
            Line::from(vec![
                span(format!("  koi {VERSION} is ready"), bold()),
                span(format!("   {}", ui::secs(self.boot.elapsed())), mute()),
            ]),
            Line::default(),
            row(
                "junji skill",
                vec![span(self.answers.picked_names(), ink())],
            ),
        ];
        if let Some(path) = crate::yokai::find() {
            let version = crate::yokai::version(&path)
                .map(|v| format!("   {v}"))
                .unwrap_or_default();
            lines.push(row(
                "yokai",
                vec![
                    span(tilde(&path, self.ctx.homes), ink()),
                    span(version, mute()),
                ],
            ));
        }
        lines.extend([
            Line::default(),
            row(
                "Next",
                vec![
                    span("/junji begin", accent()),
                    span("   in your agent's chat, inside a project", mute()),
                ],
            ),
            row("", vec![span("$junji begin   in Codex", mute())]),
            row(
                "Check",
                vec![
                    span("koi doctor", accent()),
                    span("   update later with koi update", mute()),
                ],
            ),
        ]);
        lines
    }
}

/// True when the key means "leave now".
fn quits(code: KeyCode, modifiers: KeyModifiers) -> bool {
    matches!(code, KeyCode::Esc | KeyCode::Char('q')) || interrupts(code, modifiers)
}

fn interrupts(code: KeyCode, modifiers: KeyModifiers) -> bool {
    code == KeyCode::Char('c') && modifiers.contains(KeyModifiers::CONTROL)
}

fn print_above<B: Backend>(terminal: &mut Terminal<B>, lines: Vec<Line<'static>>) -> Result<()>
where
    B::Error: Send + Sync + 'static,
{
    terminal.insert_before(lines.len() as u16, |buf| {
        Paragraph::new(lines).render(buf.area, buf);
    })?;
    Ok(())
}

/// How the wizard ended: what to leave on screen, and the command's result.
struct End {
    lines: Vec<Line<'static>>,
    result: Result<ExitCode>,
}

fn drive<B: Backend>(terminal: &mut Terminal<B>, ctx: &Context) -> Result<End>
where
    B::Error: Send + Sync + 'static,
{
    let mut screen = Screen::new(ctx);
    let width = terminal.size()?.width;
    if ui::reduced_motion() {
        // No welcome and no detection reveal: say what they would have, then ask.
        print_above(terminal, screen.banner(width))?;
        screen.stage = Stage::Detect;
        print_above(terminal, screen.receipt(width))?;
        screen.enter(Stage::Pick);
    } else {
        screen.enter(Stage::Welcome);
    }
    loop {
        terminal.draw(|f| screen.render(f))?;
        let mut advance = false;
        if event::poll(Duration::from_millis(16))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    if screen.stage == Stage::Install {
                        if interrupts(key.code, key.modifiers) {
                            return Ok(End {
                                lines: vec![
                                    Line::default(),
                                    Line::from(span("  setup interrupted while installing", warn())),
                                ],
                                result: Err(anyhow!(
                                    "interrupted; run `koi setup` again to finish, or `koi doctor` to see what is installed"
                                )),
                            });
                        }
                    } else if quits(key.code, key.modifiers) {
                        return Ok(End {
                            lines: vec![
                                Line::default(),
                                Line::from(span("  setup cancelled, nothing changed", mute())),
                            ],
                            result: Ok(ExitCode::SUCCESS),
                        });
                    } else {
                        advance = screen.answers.key(screen.stage, key.code);
                    }
                }
            }
        }
        if let Some(progress) = &mut screen.progress {
            progress.tick();
            if let Some((step, message)) = progress.failure() {
                let label = progress.labels[step].0.clone();
                let message = message.to_string();
                return Ok(End {
                    lines: vec![
                        Line::default(),
                        Line::from(vec![span("  ✗ ", bad()), span(label, bold())]),
                        Line::from(span(
                            "    the steps after it did not run; the reason is below",
                            mute(),
                        )),
                    ],
                    result: Err(anyhow!(message)),
                });
            }
        }
        if !advance && !screen.finished() {
            continue;
        }
        let width = terminal.size()?.width;
        print_above(terminal, screen.receipt(width))?;
        if screen.stage == Stage::Install {
            return Ok(End {
                lines: screen.summary(),
                result: Ok(ExitCode::SUCCESS),
            });
        }
        screen.enter(screen.next());
    }
}

/// Runs the wizard in a live region under the cursor and installs what the user chose.
pub fn run(ctx: &Context) -> Result<ExitCode> {
    let mut terminal = ratatui::try_init_with_options(TerminalOptions {
        viewport: Viewport::Inline(HEIGHT),
    })
    .context(
        "could not open the terminal for `koi setup`; rerun with --yes to skip the questions",
    )?;
    let end = drive(&mut terminal, ctx);
    let (lines, result) = match end {
        Ok(end) => (end.lines, end.result),
        Err(e) => (Vec::new(), Err(e)),
    };
    // The last frame replaces the live region, so nothing scrolls at the end; the shell gets
    // the row right under it.
    let rows = lines.len() as u16 + 1;
    let mut top = 0;
    let drawn = terminal.draw(|f| {
        top = f.area().y;
        f.render_widget(Paragraph::new(lines), f.area());
    });
    ratatui::restore();
    drawn?;
    execute!(std::io::stdout(), MoveTo(0, top + rows))?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use koi_shared::agents::agent;
    use ratatui::backend::TestBackend;

    struct Machine {
        _tmp: tempfile::TempDir,
        homes: Homes,
        detected: Vec<Agent>,
        preselected: Vec<String>,
        installed_yokai: Option<(PathBuf, String)>,
    }

    impl Machine {
        fn new(detected: &[&str]) -> Self {
            let tmp = tempfile::tempdir().unwrap();
            Self {
                homes: Homes::at(tmp.path()),
                _tmp: tmp,
                detected: detected.iter().map(|id| agent(id).unwrap()).collect(),
                preselected: Vec::new(),
                installed_yokai: None,
            }
        }

        fn ctx(&self) -> Context<'_> {
            Context {
                preselected: &self.preselected,
                detected: &self.detected,
                helper: true,
                yokai: true,
                source: None,
                npx: false,
                installed_yokai: self.installed_yokai.as_ref(),
                homes: &self.homes,
                location: "/nowhere/koi-skills.tar.gz",
            }
        }
    }

    fn asks(answers: &Answers) -> Vec<Ask> {
        answers.choices.iter().map(|c| c.ask).collect()
    }

    #[test]
    fn detected_agents_start_selected_and_the_defaults_install_everything() {
        let machine = Machine::new(&["claude", "codex"]);
        let answers = Answers::new(&machine.ctx());
        assert_eq!(answers.picked, [true, true, false, false, false]);
        assert_eq!(asks(&answers), [Ask::Yokai, Ask::Helper]);
        assert_eq!(
            answers.plan(),
            Plan {
                agents: vec![agent("claude").unwrap(), agent("codex").unwrap()],
                helper: true,
                source: Source::Archive,
                yokai: true,
            }
        );
    }

    #[test]
    fn named_agents_replace_the_detected_ones() {
        let mut machine = Machine::new(&["claude"]);
        machine.preselected = vec!["gemini".into()];
        let answers = Answers::new(&machine.ctx());
        assert_eq!(answers.picked, [false, false, false, false, true]);
    }

    #[test]
    fn enter_with_no_agent_picked_stays_and_says_why() {
        let machine = Machine::new(&[]);
        let mut answers = Answers::new(&machine.ctx());
        assert!(!answers.key(Stage::Pick, KeyCode::Enter));
        assert!(answers.nothing_picked);
        for code in [KeyCode::Down, KeyCode::Down, KeyCode::Char(' ')] {
            assert!(!answers.key(Stage::Pick, code));
        }
        assert!(!answers.nothing_picked);
        assert!(answers.key(Stage::Pick, KeyCode::Enter));
        assert_eq!(answers.plan().agents, [agent("cursor").unwrap()]);
        // The cursor stops at both ends.
        for _ in 0..9 {
            answers.key(Stage::Pick, KeyCode::Down);
        }
        assert_eq!(answers.cursor, 4);
        for _ in 0..9 {
            answers.key(Stage::Pick, KeyCode::Up);
        }
        assert_eq!(answers.cursor, 0);
    }

    #[test]
    fn options_follow_the_flags_and_what_is_installed() {
        let mut machine = Machine::new(&["claude"]);
        // --no-yokai withholds the driver; --no-helper-skill only changes the default.
        let ctx = Context {
            yokai: false,
            helper: false,
            ..machine.ctx()
        };
        let answers = Answers::new(&ctx);
        assert_eq!(asks(&answers), [Ask::Helper]);
        assert!(!answers.plan().helper && !answers.plan().yokai);

        // npx is offered only when it exists and --source did not choose.
        let ctx = Context {
            npx: true,
            ..machine.ctx()
        };
        let mut answers = Answers::new(&ctx);
        assert_eq!(asks(&answers), [Ask::Yokai, Ask::Helper, Ask::Source]);
        for code in [KeyCode::Down, KeyCode::Down, KeyCode::Right] {
            answers.key(Stage::Options, code);
        }
        assert_eq!(answers.plan().source, Source::Npx);
        let ctx = Context {
            npx: true,
            source: Some(Source::Npx),
            ..machine.ctx()
        };
        let answers = Answers::new(&ctx);
        assert_eq!(asks(&answers), [Ask::Yokai, Ask::Helper]);
        assert_eq!(answers.plan().source, Source::Npx);

        // A current yokai is not offered again; an older one is offered as an update.
        machine.installed_yokai = Some((machine.homes.home.join("bin/yokai"), VERSION.into()));
        let answers = Answers::new(&machine.ctx());
        assert_eq!(asks(&answers), [Ask::Helper]);
        assert!(answers.note.as_deref().unwrap().contains("~/bin/yokai"));
        assert!(!answers.plan().yokai);
        machine.installed_yokai = Some((machine.homes.home.join("bin/yokai"), "0.0.1".into()));
        let answers = Answers::new(&machine.ctx());
        assert_eq!(asks(&answers), [Ask::Yokai, Ask::Helper]);
        assert!(answers.choices[0].what.contains("0.0.1"));
    }

    #[test]
    fn a_choice_changes_with_arrows_space_and_letters() {
        let machine = Machine::new(&["claude"]);
        let mut answers = Answers::new(&machine.ctx());
        assert!(answers.plan().yokai);
        answers.key(Stage::Options, KeyCode::Right);
        assert!(!answers.plan().yokai);
        answers.key(Stage::Options, KeyCode::Char(' '));
        assert!(answers.plan().yokai);
        answers.key(Stage::Options, KeyCode::Char('n'));
        assert!(!answers.plan().yokai);
        answers.key(Stage::Options, KeyCode::Down);
        answers.key(Stage::Options, KeyCode::Left);
        assert!(answers.plan().helper);
        assert!(answers.key(Stage::Options, KeyCode::Enter));
    }

    fn screen_text(screen: &mut Screen, width: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, HEIGHT)).unwrap();
        // Past any reveal, so the text is whole.
        screen.reveal = None;
        terminal.draw(|f| screen.render(f)).unwrap();
        let buffer = terminal.backend().buffer();
        (0..HEIGHT)
            .map(|y| {
                (0..width)
                    .map(|x| buffer[(x, y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn every_stage_draws_at_any_width() {
        let machine = Machine::new(&["claude", "cursor"]);
        let ctx = machine.ctx();
        for width in [1, 20, 60, 100] {
            let mut screen = Screen::new(&ctx);
            for stage in [Stage::Welcome, Stage::Detect, Stage::Pick, Stage::Options] {
                screen.stage = stage;
                screen_text(&mut screen, width);
                assert!(screen.receipt(width).len() <= 12);
            }
        }
        let mut screen = Screen::new(&ctx);
        screen.stage = Stage::Pick;
        let text = screen_text(&mut screen, 100);
        assert!(
            text.contains("› ■ Claude Code   ~/.claude/skills"),
            "{text}"
        );
        assert!(
            text.contains("□ Gemini CLI    ~/.gemini/skills  (not detected)"),
            "{text}"
        );
        assert!(text.contains("setup  ●●○○"), "{text}");
        screen.answers.key(Stage::Pick, KeyCode::Char(' '));
        screen.answers.key(Stage::Pick, KeyCode::Down);
        screen.answers.key(Stage::Pick, KeyCode::Down);
        screen.answers.key(Stage::Pick, KeyCode::Char(' '));
        screen.answers.key(Stage::Pick, KeyCode::Enter);
        assert!(
            screen_text(&mut screen, 100).contains("pick at least one agent"),
            "the hint row says why Enter did nothing"
        );
        screen.stage = Stage::Options;
        let text = screen_text(&mut screen, 100);
        assert!(text.contains("› yokai driver         Yes  No"), "{text}");
    }

    #[test]
    fn the_install_screen_follows_the_worker_and_stops_at_a_failure() {
        let labels = vec![
            ("Fetch and verify the skills".to_string(), "x.tar.gz".into()),
            ("Install the junji skill".to_string(), "~/.claude".into()),
            ("Install yokai".to_string(), "installer".into()),
        ];
        let (to, from) = mpsc::channel();
        let mut progress = Progress {
            labels,
            took: Vec::new(),
            failed: None,
            shown: 0,
            last_shown: Instant::now() - Duration::from_secs(1),
            from,
        };
        let text = |p: &Progress| {
            p.lines(Duration::ZERO)
                .iter()
                .map(|l| {
                    l.spans
                        .iter()
                        .map(|s| s.content.as_ref())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        assert!(text(&progress).contains("0 of 3"));
        to.send((Duration::from_millis(1200), Ok(()))).unwrap();
        to.send((Duration::from_millis(5), Err("disk full".into())))
            .unwrap();
        progress.tick();
        assert_eq!(progress.shown, 1);
        let shown = text(&progress);
        assert!(shown.contains("✓ Fetch and verify the skills"), "{shown}");
        assert!(shown.contains("1.2s"), "{shown}");
        assert!(shown.contains("✗ Install the junji skill"), "{shown}");
        assert!(shown.contains("· Install yokai"), "{shown}");
        assert_eq!(progress.failure(), Some((1, "disk full")));
        assert!(!progress.done());
    }

    #[test]
    fn a_plan_runs_through_the_wizards_worker() {
        let machine = Machine::new(&["claude"]);
        let archive = crate::skills::tests::archive(machine.homes.home.as_path());
        let plan = Plan {
            agents: vec![agent("claude").unwrap(), agent("codex").unwrap()],
            helper: false,
            source: Source::Archive,
            yokai: false,
        };
        let list = steps(&plan, &machine.homes, archive.to_str().unwrap());
        assert_eq!(list.len(), 3, "{list:?}");
        let mut progress = Progress::start(&plan, list, &machine.homes);
        let deadline = Instant::now() + Duration::from_secs(20);
        while progress.shown < 3 && progress.failed.is_none() && Instant::now() < deadline {
            progress.last_shown = Instant::now() - Duration::from_secs(1);
            progress.tick();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(progress.failed, None);
        assert_eq!(progress.shown, 3);
        for dir in [".claude/skills", ".agents/skills"] {
            assert!(machine
                .homes
                .home
                .join(dir)
                .join("junji/SKILL.md")
                .is_file());
            assert!(!machine.homes.home.join(dir).join("yokai").exists());
        }
    }
}
