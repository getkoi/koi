//! Steps running on a worker thread, as koi's live screens show them (framework ADR-0016,
//! ADR-0018): finished steps get a check mark and a time, the running one a spinner, and a
//! failure stops the list.

use crate::ui::{self, accent, bad, bold, ink, mute, ok, span, warn};
use ratatui::text::Line;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

/// How long a finished step stays the active row, so a fast run can be read.
const STEP_BEAT: Duration = Duration::from_millis(140);

/// What a finished step says about itself.
#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// Replaces the step's detail once it is done.
    pub text: Option<String>,
    pub mark: Mark,
    /// Whether the step changed anything on disk.
    pub changed: bool,
}

/// How a finished step is marked.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// `✓`: the step did its work, or found it already done.
    #[default]
    Done,
    /// `·`: there was nothing for the step to work on.
    Skipped,
    /// `⚠`: the step could not do its work, and the run goes on.
    Warned,
}

impl Mark {
    pub fn glyph(self) -> &'static str {
        match self {
            Mark::Done => "✓",
            Mark::Skipped => "·",
            Mark::Warned => "⚠",
        }
    }

    pub fn style(self) -> ratatui::style::Style {
        match self {
            Mark::Done => ok(),
            Mark::Skipped => mute(),
            Mark::Warned => warn(),
        }
    }
}

/// The run as the screen shows it: the worker reports each finished step, and the screen
/// follows no faster than one step per `STEP_BEAT`.
pub struct Progress {
    /// Each step's label and detail.
    pub labels: Vec<(String, String)>,
    /// How long each finished step took and what it said, in order.
    pub(crate) finished: Vec<(Duration, Outcome)>,
    pub(crate) failed: Option<String>,
    /// Steps shown as finished.
    pub(crate) shown: usize,
    pub(crate) last_shown: Instant,
    pub(crate) from: Receiver<(Duration, Result<Outcome, String>)>,
}

impl Progress {
    /// Runs `step` for each label, in order, on a new thread. A failure ends the run.
    pub fn start(
        labels: Vec<(String, String)>,
        mut step: impl FnMut(usize) -> anyhow::Result<Outcome> + Send + 'static,
    ) -> Self {
        let (to, from) = mpsc::channel();
        let steps = labels.len();
        std::thread::spawn(move || {
            for i in 0..steps {
                let began = Instant::now();
                let result = step(i).map_err(|e| format!("{e:#}"));
                let failed = result.is_err();
                if to.send((began.elapsed(), result)).is_err() || failed {
                    break;
                }
            }
        });
        Self {
            labels,
            finished: Vec::new(),
            failed: None,
            shown: 0,
            last_shown: Instant::now(),
            from,
        }
    }

    /// Takes in what the worker reported and moves the shown progress one beat.
    pub fn tick(&mut self) {
        while let Ok((took, result)) = self.from.try_recv() {
            match result {
                Ok(outcome) => self.finished.push((took, outcome)),
                Err(message) => self.failed = Some(message),
            }
        }
        let beat = if ui::reduced_motion() {
            Duration::ZERO
        } else {
            STEP_BEAT
        };
        if self.shown < self.finished.len() && self.last_shown.elapsed() >= beat {
            self.shown += 1;
            self.last_shown = Instant::now();
        }
    }

    /// The step that failed and why, once the screen has caught up with it.
    pub fn failure(&self) -> Option<(usize, &str)> {
        match &self.failed {
            Some(message) if self.shown == self.finished.len() => Some((self.shown, message)),
            _ => None,
        }
    }

    /// How the screen ends when a step failed: the step, and the reason as the command's error.
    pub fn failed_end(&self) -> Option<ui::End> {
        let (step, message) = self.failure()?;
        Some(ui::End {
            lines: vec![
                Line::default(),
                Line::from(vec![
                    span("  ✗ ", bad()),
                    span(self.labels[step].0.clone(), bold()),
                ]),
                Line::from(span(
                    "    the steps after it did not run; the reason is below",
                    mute(),
                )),
            ],
            result: Err(anyhow::anyhow!(message.to_string())),
        })
    }

    pub fn done(&self) -> bool {
        self.shown == self.labels.len() && self.last_shown.elapsed() >= Duration::from_millis(400)
    }

    /// What each finished step said, in order.
    pub fn outcomes(&self) -> impl Iterator<Item = &Outcome> {
        self.finished.iter().map(|(_, outcome)| outcome)
    }

    pub fn lines(&self, t: Duration) -> Vec<Line<'static>> {
        let width = self.labels.iter().map(|(label, _)| label.chars().count());
        let width = width.max().unwrap_or(0) + 3;
        let mut lines = Vec::new();
        for (i, (label, detail)) in self.labels.iter().enumerate() {
            let label = format!("{label:<width$}");
            lines.push(if i < self.shown {
                let (took, outcome) = &self.finished[i];
                let said = outcome.text.as_ref().unwrap_or(detail);
                Line::from(vec![
                    span(format!("  {} ", outcome.mark.glyph()), outcome.mark.style()),
                    span(label, ink()),
                    span(format!("{said:<40}"), mute()),
                    // Copies take a few milliseconds; a time is worth showing from 0.1s.
                    span(
                        if *took >= Duration::from_millis(50) {
                            ui::secs(*took)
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

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn text(lines: &[Line]) -> String {
        lines
            .iter()
            .map(|l| {
                l.spans
                    .iter()
                    .map(|s| s.content.as_ref())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Lets the worker finish and the screen catch up, without waiting out the beats.
    pub fn settle(progress: &mut Progress) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while progress.shown < progress.labels.len()
            && progress.failure().is_none()
            && Instant::now() < deadline
        {
            progress.last_shown = Instant::now() - Duration::from_secs(1);
            progress.tick();
            std::thread::sleep(Duration::from_millis(2));
        }
        progress.last_shown = Instant::now() - Duration::from_secs(1);
    }

    #[test]
    fn the_screen_follows_the_worker_and_stops_at_a_failure() {
        let labels = vec![
            ("Fetch and verify the skills".to_string(), "x.tar.gz".into()),
            ("Install the junji skill".to_string(), "~/.claude".into()),
            ("Install yokai".to_string(), "installer".into()),
        ];
        let (to, from) = mpsc::channel();
        let mut progress = Progress {
            labels,
            finished: Vec::new(),
            failed: None,
            shown: 0,
            last_shown: Instant::now() - Duration::from_secs(1),
            from,
        };
        let shown = |p: &Progress| text(&p.lines(Duration::ZERO));
        assert!(shown(&progress).contains("0 of 3"));
        to.send((Duration::from_millis(1200), Ok(Outcome::default())))
            .unwrap();
        to.send((Duration::from_millis(5), Err("disk full".into())))
            .unwrap();
        progress.tick();
        assert_eq!(progress.shown, 1);
        let shown = shown(&progress);
        assert!(shown.contains("✓ Fetch and verify the skills"), "{shown}");
        assert!(shown.contains("1.2s"), "{shown}");
        assert!(shown.contains("✗ Install the junji skill"), "{shown}");
        assert!(shown.contains("· Install yokai"), "{shown}");
        assert_eq!(progress.failure(), Some((1, "disk full")));
        assert!(!progress.done());
    }

    #[test]
    fn a_finished_step_shows_what_it_said() {
        let labels = vec![
            ("Update koi".to_string(), "checking".to_string()),
            ("Match yokai".to_string(), "same release".to_string()),
        ];
        let mut progress = Progress::start(labels, |i| {
            Ok(Outcome {
                text: Some(["1.0.0 → 1.1.0", "not updated"][i].to_string()),
                mark: if i == 1 { Mark::Warned } else { Mark::Done },
                changed: i == 0,
            })
        });
        settle(&mut progress);
        let shown = text(&progress.lines(Duration::ZERO));
        assert!(shown.contains("✓ Update koi    1.0.0 → 1.1.0"), "{shown}");
        assert!(shown.contains("⚠ Match yokai   not updated"), "{shown}");
        assert!(!shown.contains("checking"), "{shown}");
        assert!(progress.done());
    }
}
