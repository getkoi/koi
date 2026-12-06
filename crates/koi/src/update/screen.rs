//! `koi update` on a terminal (framework ADR-0018): the two koi swim in, then each step of the
//! update runs in a live region, and a summary of what moved stays on screen.

use crate::progress::Progress;
use crate::ui::{self, accent, bold, ink, mute, print_above, span, warn, End};
use anyhow::{anyhow, Result};
use ratatui::backend::Backend;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::{Frame, Terminal};
use std::process::ExitCode;
use std::time::{Duration, Instant};
use tachyonfx::{fx, Effect, Interpolation};

/// Shorter than the setup's welcome: an update is run more often than a setup.
const WELCOME: Duration = Duration::from_millis(2600);

struct Screen {
    /// The update, once the welcome is over.
    progress: Option<Progress>,
    boot: Instant,
    since: Instant,
    last_draw: Instant,
    reveal: Option<Effect>,
}

impl Screen {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            progress: None,
            boot: now,
            since: now,
            last_draw: now,
            reveal: (!ui::reduced_motion()).then(|| fx::coalesce((900, Interpolation::QuadOut))),
        }
    }

    /// Leaves the welcome and shows the update's steps.
    fn work(&mut self, progress: Progress) {
        self.progress = Some(progress);
        self.since = Instant::now();
        self.reveal = (!ui::reduced_motion()).then(|| fx::coalesce((240, Interpolation::QuadOut)));
    }

    fn render(&mut self, f: &mut Frame) {
        let dt = self.last_draw.elapsed();
        self.last_draw = Instant::now();
        let area = f.area();
        let t = self.since.elapsed();
        let effect_area = match &self.progress {
            None => {
                ui::welcome(f, t, WELCOME, "Updating koi", "Checking the release");
                area
            }
            Some(progress) => {
                let mut lines = vec![
                    Line::default(),
                    ui::header(area.width, self.boot.elapsed(), "update"),
                    Line::default(),
                    Line::from(span("  Updating", bold())),
                    Line::from(span(
                        "  koi and yokai move to the same release, and the skills follow.",
                        mute(),
                    )),
                    Line::default(),
                ];
                lines.extend(progress.lines(t));
                f.render_widget(Paragraph::new(lines), area);
                // The header stays put; only what is under it is revealed.
                Rect::new(
                    area.x,
                    area.y.saturating_add(3).min(area.bottom()),
                    area.width,
                    area.height.saturating_sub(3),
                )
            }
        };
        if let Some(effect) = &mut self.reveal {
            effect.process(dt.into(), f.buffer_mut(), effect_area);
            if effect.done() {
                self.reveal = None;
            }
        }
    }

    /// What stays on screen when the update is over.
    fn summary(&self) -> Vec<Line<'static>> {
        let Some(progress) = &self.progress else {
            return Vec::new();
        };
        let changed = progress.outcomes().any(|outcome| outcome.changed);
        let mut lines = vec![
            Line::default(),
            Line::from(vec![
                span(
                    if changed {
                        "  koi is updated"
                    } else {
                        "  koi is up to date"
                    },
                    bold(),
                ),
                span(format!("   {}", ui::secs(self.boot.elapsed())), mute()),
            ]),
            Line::default(),
        ];
        for ((name, _), outcome) in progress.labels.iter().zip(progress.outcomes()) {
            lines.push(Line::from(vec![
                span(format!("  {} ", outcome.mark.glyph()), outcome.mark.style()),
                span(format!("{name:<10}"), mute()),
                span(outcome.text.clone().unwrap_or_default(), ink()),
            ]));
        }
        lines.push(Line::default());
        let row = |name: &str, command: &str, why: &str| {
            Line::from(vec![
                span(format!("    {name:<10}"), mute()),
                span(command.to_string(), accent()),
                span(format!("   {why}"), mute()),
            ])
        };
        if changed {
            lines.push(Line::from(vec![
                span(format!("    {:<10}", "Next"), mute()),
                span("restart your agent, or reload its skills", ink()),
            ]));
        }
        lines.push(row(
            "Check",
            "koi doctor",
            "agents update with koi agents update",
        ));
        lines
    }
}

fn interrupts(code: KeyCode, modifiers: KeyModifiers) -> bool {
    code == KeyCode::Char('c') && modifiers.contains(KeyModifiers::CONTROL)
}

fn drive<B: Backend>(terminal: &mut Terminal<B>, start: impl FnOnce() -> Progress) -> Result<End>
where
    B::Error: Send + Sync + 'static,
{
    let mut screen = Screen::new();
    let mut start = Some(start);
    loop {
        if screen.progress.is_some() {
            terminal.draw(|f| screen.render(f))?;
        } else if ui::reduced_motion() || screen.since.elapsed() > WELCOME {
            // The welcome is over (or there is none): the banner stays, the update starts.
            let width = terminal.size()?.width;
            print_above(terminal, ui::banner(width, "koi update"))?;
            if let Some(start) = start.take() {
                screen.work(start());
            }
            continue;
        } else {
            terminal.draw(|f| screen.render(f))?;
        }
        if event::poll(Duration::from_millis(16))? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                if screen.progress.is_some() {
                    if interrupts(key.code, key.modifiers) {
                        return Ok(End {
                            lines: vec![
                                Line::default(),
                                Line::from(span("  update interrupted", warn())),
                            ],
                            result: Err(anyhow!(
                                "interrupted; run `koi update` again to finish, or `koi doctor` to see what is installed"
                            )),
                        });
                    }
                } else if matches!(key.code, KeyCode::Esc | KeyCode::Char('q'))
                    || interrupts(key.code, key.modifiers)
                {
                    return Ok(End {
                        lines: vec![
                            Line::default(),
                            Line::from(span("  update cancelled, nothing changed", mute())),
                        ],
                        result: Ok(ExitCode::SUCCESS),
                    });
                } else if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
                    // Skips the rest of the welcome.
                    screen.since = Instant::now() - WELCOME - Duration::from_millis(1);
                }
            }
        }
        if let Some(progress) = &mut screen.progress {
            progress.tick();
            if let Some(end) = progress.failed_end() {
                return Ok(end);
            }
            if progress.done() {
                return Ok(End {
                    lines: screen.summary(),
                    result: Ok(ExitCode::SUCCESS),
                });
            }
        }
    }
}

/// Draws the update in a live region under the cursor. `start` begins the work; it is called
/// when the welcome is over, so leaving during the welcome changes nothing.
pub fn run(start: impl FnOnce() -> Progress) -> Result<ExitCode> {
    ui::live("could not open the terminal for `koi update`", |terminal| {
        drive(terminal, start)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::tests::{settle, text};
    use crate::progress::{Mark, Outcome};
    use crate::ui::HEIGHT;
    use ratatui::backend::TestBackend;

    fn progress(outcomes: Vec<Outcome>) -> Progress {
        let labels = ["koi", "yokai", "skills"]
            .iter()
            .map(|name| (name.to_string(), "working".to_string()))
            .collect();
        let mut progress = Progress::start(labels, move |i| Ok(outcomes[i].clone()));
        settle(&mut progress);
        progress
    }

    fn said(mark: Mark, changed: bool, text: &str) -> Outcome {
        Outcome {
            text: Some(text.into()),
            mark,
            changed,
        }
    }

    fn drawn(screen: &mut Screen, width: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, HEIGHT)).unwrap();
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
    fn an_update_shows_each_step_and_says_to_reload_the_skills() {
        let mut screen = Screen::new();
        for width in [1, 20, 60, 100] {
            drawn(&mut screen, width);
        }
        screen.work(progress(vec![
            said(Mark::Done, true, "1.0.0 → 1.1.0"),
            said(Mark::Done, true, "1.0.0 → 1.1.0"),
            said(Mark::Done, true, "2 copies refreshed to 1.1.0"),
        ]));
        for width in [1, 20, 60] {
            drawn(&mut screen, width);
        }
        let shown = drawn(&mut screen, 100);
        assert!(shown.contains("✓ koi      1.0.0 → 1.1.0"), "{shown}");
        assert!(shown.contains("3 of 3"), "{shown}");
        let summary = text(&screen.summary());
        assert!(summary.contains("koi is updated"), "{summary}");
        assert!(
            summary.contains("✓ skills    2 copies refreshed to 1.1.0"),
            "{summary}"
        );
        assert!(summary.contains("restart your agent"), "{summary}");
        assert!(summary.lines().count() < HEIGHT as usize, "{summary}");
    }

    #[test]
    fn nothing_to_update_says_so_and_keeps_each_mark() {
        let mut screen = Screen::new();
        screen.work(progress(vec![
            said(Mark::Done, false, "1.1.0 is the newest release"),
            said(
                Mark::Skipped,
                false,
                "is not installed; `koi setup` can install it",
            ),
            said(Mark::Warned, false, "could not be read"),
        ]));
        let summary = text(&screen.summary());
        assert!(summary.contains("koi is up to date"), "{summary}");
        assert!(
            summary.contains("· yokai     is not installed"),
            "{summary}"
        );
        assert!(
            summary.contains("⚠ skills    could not be read"),
            "{summary}"
        );
        assert!(!summary.contains("restart your agent"), "{summary}");
    }
}
