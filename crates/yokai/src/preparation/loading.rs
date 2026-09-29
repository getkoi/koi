//! Quiet jobs keep a bounded animation clock. Progress labels come from job events.
use super::*;
use yokai::{kitsune::KitsuneLoader, tui::Theme};

#[derive(Default)]
pub(super) struct Activity {
    partial: String,
    current: String,
}

impl Activity {
    pub fn observe(&mut self, chunk: &str) {
        for ch in chunk.chars() {
            if ch == '\n' || ch == '\r' {
                let line = self.partial.trim();
                if line.starts_with("Running ")
                    || line.starts_with("Reading:")
                    || line.starts_with("Checking ")
                {
                    self.current = line.chars().filter(|c| !c.is_control()).take(160).collect();
                }
                self.partial.clear();
            } else if self.partial.len() < 4096 {
                self.partial.push(ch);
            }
        }
    }
}

impl Pending {
    pub fn tick(&mut self, reduced_motion: bool) -> bool {
        let frame = self.started.elapsed().as_millis() / if reduced_motion { 1000 } else { 250 };
        let changed = frame != self.frame;
        self.frame = frame;
        changed
    }
}

impl Wizard {
    pub(super) fn loading_message(&self) -> &'static str {
        match self.pending.as_ref().map(|job| job.kind) {
            Some(JobKind::Generate) if self.step == Step::Assessment => {
                "Reviewing phase scope and execution strategy…"
            }
            Some(JobKind::Generate) => "Finding your project's verification commands…",
            Some(JobKind::Smoke) => "Running the checks you approved…",
            Some(JobKind::Environment) => "Checking Git and the agent's tools…",
            Some(JobKind::Build) => "Building the approved sandbox image…",
            Some(JobKind::Dockerfile) => "Preparing a Dockerfile for your review…",
            _ => "Checking the environment and final readiness…",
        }
    }

    pub(super) fn draw_loading(&self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let Some(job) = &self.pending else {
            return;
        };
        let compact = area.height < KitsuneLoader::HEIGHT || area.width < 40;
        let [mark, _, text] = Layout::horizontal([
            Constraint::Length(if compact {
                KitsuneLoader::COMPACT_WIDTH
            } else {
                KitsuneLoader::WIDTH
            }),
            Constraint::Length(2),
            Constraint::Min(1),
        ])
        .areas(area);
        frame.render_widget(
            KitsuneLoader {
                frame: (!self.reduced_motion).then_some(job.frame),
            },
            mark,
        );
        let elapsed = job.started.elapsed().as_secs();
        let mut lines = vec![
            Line::styled(
                self.loading_message(),
                Style::default().fg(theme.turn).add_modifier(Modifier::BOLD),
            ),
            "".into(),
            format!("{}:{:02} elapsed", elapsed / 60, elapsed % 60).into(),
        ];
        if !job.activity.current.is_empty() {
            lines.push("".into());
            lines.push(job.activity.current.clone().into());
        }
        lines.push("".into());
        lines.push(Line::styled(
            "Working · open Details for output",
            Style::default().fg(theme.mute),
        ));
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn quiet_jobs_blink_pixels_but_reduced_motion_keeps_the_kitsune_static() {
        let (_dir, overrides) = super::super::tests::fixture();
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.start(JobKind::Generate, |_| tokio::spawn(std::future::pending()));
        let theme = yokai::tui::preparation_theme(ThemeHour::Terminal);
        for (width, height, mark_width) in [
            (70, 10, KitsuneLoader::WIDTH),
            (45, 4, KitsuneLoader::COMPACT_WIDTH),
            (34, 1, KitsuneLoader::COMPACT_WIDTH),
        ] {
            let mut terminal =
                ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
            let mark = |buffer: &ratatui::buffer::Buffer| -> Vec<Option<ratatui::style::Color>> {
                buffer
                    .content
                    .chunks(width as usize)
                    .flat_map(|row| {
                        row[..mark_width as usize]
                            .iter()
                            .flat_map(|cell| match cell.symbol() {
                                "▀" => [Some(cell.fg), (cell.bg != theme.bg).then_some(cell.bg)],
                                "▄" => [(cell.bg != theme.bg).then_some(cell.bg), Some(cell.fg)],
                                _ => [None, None],
                            })
                    })
                    .collect()
            };
            wizard.reduced_motion = false;
            let pending = wizard.pending.as_mut().unwrap();
            pending.started = Instant::now();
            pending.frame = 0;
            terminal
                .draw(|frame| wizard.draw_loading(frame, frame.area(), &theme))
                .unwrap();
            let initial = mark(terminal.backend().buffer());
            wizard.pending.as_mut().unwrap().started -= Duration::from_millis(500);
            assert!(
                wizard.poll_job().await,
                "quiet work must request a new frame"
            );
            terminal
                .draw(|frame| wizard.draw_loading(frame, frame.area(), &theme))
                .unwrap();
            let blinking = mark(terminal.backend().buffer());
            assert_ne!(blinking, initial, "Kitsune pixels must blink at {width}x{height}, independently of the surrounding status");

            wizard.reduced_motion = true;
            terminal
                .draw(|frame| wizard.draw_loading(frame, frame.area(), &theme))
                .unwrap();
            let static_mark = mark(terminal.backend().buffer());
            for animated in [&initial, &blinking] {
                assert!(
                    animated
                        .iter()
                        .zip(&static_mark)
                        .all(|(pixel, original)| pixel.is_none() || pixel == original),
                    "blinking must keep each pixel's position and color"
                );
            }
            wizard.pending.as_mut().unwrap().frame += 3;
            terminal
                .draw(|frame| wizard.draw_loading(frame, frame.area(), &theme))
                .unwrap();
            assert_eq!(mark(terminal.backend().buffer()), static_mark);
        }
        wizard.cancel_job().await;
        assert!(!wizard.poll_job().await, "idle setup must stop animation");
    }

    #[test]
    fn progress_labels_survive_split_output_and_ignore_raw_noise() {
        let mut activity = Activity::default();
        activity.observe("Running type");
        activity.observe("check · check 2 of 4\nraw command output\n");
        assert_eq!(activity.current, "Running typecheck · check 2 of 4");
    }
}
