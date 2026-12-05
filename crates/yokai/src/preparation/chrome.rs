//! Setup keeps the current decision and its action in one compact reading area.
use super::*;
use yokai::tui::Theme;

impl Wizard {
    pub(super) fn runtime_form(&self) -> bool {
        self.step == Step::Runtime
            && !self.expanded
            && self.pending.is_none()
            && !self.choosing_style
    }

    pub(super) fn runtime_fields(&self) -> Vec<(char, &'static str)> {
        if self.editing_tier.is_some() {
            return vec![('A', "Agent"), ('M', "Model")];
        }
        let mut fields = if self.runtime.use_tiers {
            vec![('6', "Low"), ('7', "Medium"), ('8', "High"), ('9', "Ultra")]
        } else {
            vec![('A', "Agent"), ('M', "Model")]
        };
        fields.push(('E', "Environment"));
        if self.runtime.environment != 0 {
            fields.push(('I', "Image"));
        }
        fields
    }

    pub(super) fn controls(&self) -> Vec<(char, &'static str)> {
        let mut controls = if self.runtime_form() && self.input.is_none() && self.confirm.is_none()
        {
            self.runtime_fields()
        } else {
            vec![]
        };
        controls.extend(self.actions());
        controls
    }

    pub(super) fn focused_key(&self) -> Option<char> {
        self.controls().get(self.focus).map(|(key, _)| *key)
    }

    pub(super) fn reset_focus(&mut self) {
        self.focus = usize::from(
            self.step == Step::Runtime && self.choosing_style && self.runtime.use_tiers,
        );
        self.focus_moved = true;
    }

    fn step_heading(&self) -> String {
        let total = self.steps().len();
        if self.method_issue.is_some() && self.displayed_step() == Step::Ready {
            return format!("{total}/{total}  Continue with Junji");
        }
        let number = self.number(self.displayed_step());
        if let Some(tier) = self.editing_tier.filter(|_| self.runtime_form()) {
            return format!("1/{total}  Configure {} tier", tier.as_str());
        }
        format!("{number}/{total}  {}", self.displayed_step().label())
    }

    fn instruction(&self) -> &'static str {
        if self.trail.preview.is_some() {
            return "Inspect this step while work continues. Editing cancels the active job.";
        }
        if let Some(job) = &self.pending {
            return match job.kind {
                JobKind::Generate if self.step == Step::Assessment => {
                    "Assessing phases. You will review and approve the choices before saving."
                }
                JobKind::Generate => "Reading project checks to prepare a proposal for review.",
                JobKind::Smoke => {
                    "Running approved checks. The gate saves only if every check passes."
                }
                JobKind::Environment => "Checking tools in the selected environment.",
                JobKind::Build => "Building the approved image and replacing the named sandbox.",
                JobKind::Ready => "Checking readiness before execution.",
                JobKind::Dockerfile => "Preparing a Dockerfile proposal for review.",
            };
        }
        if self.failed.is_some() {
            return "Resolve the issue below, then retry.";
        }
        match self.step {
            Step::Runtime if self.choosing_style => "How should Yokai choose models?",
            Step::Runtime if self.expanded => "Adjust limits and other runtime settings.",
            Step::Runtime if self.editing_tier.is_some() => {
                "Choose the agent and model for this tier."
            }
            Step::Runtime if self.runtime.use_tiers => {
                "Select a tier to configure its agent and model."
            }
            Step::Runtime => "Choose an agent, model, and environment.",
            Step::Sandbox if self.environment_ready => {
                "Environment checked. Continue or review its settings."
            }
            Step::Sandbox => "Review the Dockerfile before building and replacing the sandbox.",
            Step::Sensors
                if self.trail.states[Step::Sensors.index()] == timeline::State::Complete =>
            {
                "These checks are approved. Continue or review the commands."
            }
            Step::Sensors
                if self
                    .sensors
                    .as_ref()
                    .is_some_and(|draft| draft.proposal.scripts.is_empty()) =>
            {
                if yokai::gate_review::runs_without_checks(&self.cfg) {
                    "This project runs without checks: only the judge reviews each phase."
                } else {
                    "Checks are optional. Continue without them, ask your agent to propose some, or add scripts and reload."
                }
            }
            Step::Sensors => "Review each check, then approve the commands to test and save them.",
            Step::Assessment
                if self.trail.states[Step::Assessment.index()] == timeline::State::Complete =>
            {
                "These phase choices are approved. Continue or edit a choice."
            }
            Step::Assessment
                if self
                    .assessment
                    .as_ref()
                    .is_some_and(|draft| !flow::proposal_ready(&draft.scope, &draft.choices)) =>
            {
                "Each phase needs a model tier and a reason. Use defaults (Medium where empty), ask your agent to propose, or edit in Details."
            }
            Step::Assessment => "Review each phase's tier and reason, then approve.",
            Step::Ready if self.method_issue.is_some() => {
                "Runtime saved. Prepare the project in your coding agent."
            }
            Step::Ready if self.ready => "Setup is complete. Start the run or save and exit.",
            Step::Ready => "Resolve the readiness issues before starting.",
        }
    }

    pub(super) fn draw_setup(&mut self, frame: &mut Frame) -> Theme {
        let theme = yokai::tui::preparation_theme(self.cfg.theme.unwrap_or(ThemeHour::Terminal));
        frame.render_widget(
            Block::default().style(Style::default().fg(theme.agent).bg(theme.bg)),
            frame.area(),
        );
        self.actions.clear();
        self.rows.clear();
        if self.input.is_none() && self.models.is_none() {
            self.focus = self.focus.min(self.controls().len().saturating_sub(1));
        }

        let review = matches!(self.displayed_step(), Step::Sensors | Step::Assessment);
        let mut area = frame
            .area()
            .centered(Constraint::Percentage(96), Constraint::Percentage(100));
        let top = if area.height >= 30 { 2 } else { 0 };
        area.y += top;
        area.height = area.height.saturating_sub(top);
        let rail_width = if area.width >= 110 {
            25
        } else if area.width >= 64 {
            21
        } else {
            4
        };
        let [rail, _, content] = Layout::horizontal([
            Constraint::Length(rail_width),
            Constraint::Length(2),
            Constraint::Min(1),
        ])
        .areas(area);
        self.draw_timeline(frame, rail, &theme);
        area = content;
        let title = self.step_heading();
        let title_height = wrapped_height(&title, area.width).min(2);
        let instruction = self.instruction();
        let instruction_height = wrapped_height(instruction, area.width).min(3);
        let gap = if area.height >= 18 { 1 } else { 0 };
        let notice_height = if self.trail.preview.is_some()
            || self.status.is_empty()
            || (self.expanded && self.error)
        {
            0
        } else {
            wrapped_height(&self.status, area.width).min(3)
        };
        let action_rows = self.action_rows(area.width);
        let body_height = if self.runtime_form() && self.runtime.use_tiers && area.width >= 70 {
            16
        } else if self.trail.preview.is_some() {
            18
        } else if self.pending.is_some() {
            if self.expanded {
                18
            } else {
                10
            }
        } else {
            self.review_height(area.width, &theme)
        };
        let overhead =
            1 + gap * 3 + title_height + instruction_height + notice_height + action_rows + 1;
        self.output_area = Rect::default();
        self.detail_area = Rect::default();
        if !self.expanded && !review {
            area.height = area.height.min(body_height.saturating_add(overhead));
        }
        let [brand, _, heading, instruction_area, _, notice, body, _, footer, help] =
            Layout::vertical([
                Constraint::Length(1),
                Constraint::Length(gap),
                Constraint::Length(title_height),
                Constraint::Length(instruction_height),
                Constraint::Length(gap),
                Constraint::Length(notice_height),
                Constraint::Min(1),
                Constraint::Length(gap),
                Constraint::Length(action_rows),
                Constraint::Length(1),
            ])
            .areas(area);

        frame.render_widget(
            Paragraph::new("yokai  /  prepare your run").style(Style::default().fg(theme.mute)),
            brand,
        );
        frame.render_widget(
            Paragraph::new(title)
                .wrap(Wrap { trim: false })
                .style(Style::default().fg(theme.turn).add_modifier(Modifier::BOLD)),
            heading,
        );
        frame.render_widget(
            Paragraph::new(instruction).wrap(Wrap { trim: false }),
            instruction_area,
        );
        frame.render_widget(
            Paragraph::new(self.status.as_str())
                .wrap(Wrap { trim: false })
                .style(Style::default().fg(
                    if self.error
                        || (self.step == Step::Assessment
                            && self.assessment.as_ref().is_some_and(|draft| {
                                !flow::proposal_ready(&draft.scope, &draft.choices)
                            }))
                    {
                        theme.fail
                    } else {
                        theme.mute
                    },
                )),
            notice,
        );

        if self.trail.preview.is_some() {
            frame.render_widget(
                Paragraph::new(self.preview_text())
                    .wrap(Wrap { trim: false })
                    .scroll((self.scroll, 0)),
                body,
            );
        } else if self.pending.is_some() {
            if self.expanded {
                let [loading, output] =
                    Layout::vertical([Constraint::Length(4), Constraint::Min(1)]).areas(body);
                self.draw_loading(frame, loading, &theme);
                self.draw_output(frame, output, &theme);
            } else {
                self.draw_loading(frame, body, &theme);
            }
        } else {
            let show_logs = !self.logs.is_empty() && self.expanded;
            let [details, logs] = if show_logs {
                Layout::vertical([Constraint::Percentage(70), Constraint::Percentage(30)])
                    .areas(body)
            } else {
                [body, Rect::default()]
            };
            self.draw_review(frame, details, &theme);
            if show_logs {
                self.draw_output(frame, logs, &theme);
            }
        }

        if self.confirm.is_none() {
            self.draw_actions(frame, footer, &theme);
        }
        let keys = if self.input.is_some() || self.confirm.is_some() {
            ""
        } else if self.trail.preview.is_some() {
            "Number keys steps · Enter select · Esc back"
        } else if self.pending.is_some() {
            "Tab actions · Enter select · Esc cancel"
        } else if self.runtime_form() || self.choosing_style {
            "↑↓ move · ←→ change · Enter select · Esc back"
        } else if area.width < 70 {
            "↑↓ rows · Tab actions · Enter select · Esc back"
        } else if review {
            "↑↓ rows · PgUp/PgDn scroll · F6 pane · Tab actions · Enter select · Esc back"
        } else {
            "↑↓ scroll · Tab actions · Enter select · Esc back"
        };
        frame.render_widget(
            Paragraph::new(keys).style(Style::default().fg(theme.mute)),
            help,
        );
        theme
    }

    pub(super) fn draw_actions(&mut self, frame: &mut Frame, footer: Rect, theme: &Theme) {
        let focused = self.focused_key();
        let mut x = footer.x;
        let mut y = footer.y;
        for (index, (key, label)) in self.actions().into_iter().enumerate() {
            let selected = focused == Some(key);
            let text = format!(" {} {label}  ", if selected { "▶" } else { " " });
            let width = action_cells(label);
            if x > footer.x && x.saturating_add(width) > footer.right() {
                x = footer.x;
                y += 1;
            }
            let hit = Rect::new(x, y, width.min(footer.width), 1).intersection(footer);
            let style = if selected {
                yokai::tui::chip_style(theme, theme.turn)
            } else if index == 0 {
                Style::default().fg(theme.turn).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.mute)
            };
            frame.render_widget(Paragraph::new(text).style(style), hit);
            self.actions.push((hit, key));
            x = x.saturating_add(width);
        }
    }

    fn draw_output(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        self.output_area = area;
        let text = if self.logs.is_empty() {
            "Waiting for output…"
        } else {
            &self.logs
        };
        let paragraph = Paragraph::new(text).wrap(Wrap { trim: false });
        let block = Block::bordered()
            .title(" Output ")
            .border_style(Style::default().fg(if self.output_focused {
                theme.turn
            } else {
                theme.border
            }));
        let inner = block.inner(area);
        let scroll = paragraph
            .line_count(inner.width)
            .saturating_sub(inner.height as usize)
            .min(u16::MAX as usize) as u16;
        self.output_max = scroll;
        self.output_scroll = self.output_scroll.min(scroll);
        let scroll = scroll.saturating_sub(self.output_scroll);
        frame.render_widget(paragraph.scroll((scroll, 0)).block(block), area);
        draw_scrollbar(
            frame,
            area,
            scroll as usize,
            scroll as usize + self.output_scroll as usize,
            theme,
        );
    }
}

pub(super) fn draw_scrollbar(
    frame: &mut Frame,
    area: Rect,
    position: usize,
    maximum: usize,
    theme: &Theme,
) {
    use ratatui::widgets::{Scrollbar, ScrollbarOrientation, ScrollbarState};
    if maximum == 0 || area.height < 3 {
        return;
    }
    let mut state = ScrollbarState::new(maximum + 1).position(position);
    frame.render_stateful_widget(
        Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .thumb_style(Style::default().fg(theme.turn))
            .track_style(Style::default().fg(theme.border)),
        area,
        &mut state,
    );
}

fn wrapped_height(text: &str, width: u16) -> u16 {
    Paragraph::new(text)
        .wrap(Wrap { trim: false })
        .line_count(width)
        .min(u16::MAX as usize) as u16
}

#[cfg(test)]
mod tests {
    use super::super::tests::{fixture, render};
    use super::*;
    use ratatui::crossterm::event::{KeyEvent, KeyModifiers, MouseEvent};

    async fn press(wizard: &mut Wizard, terminal: &mut DefaultTerminal, key: KeyCode) {
        wizard
            .handle(Event::Key(KeyEvent::new(key, KeyModifiers::NONE)), terminal)
            .await
            .unwrap();
    }

    async fn click(wizard: &mut Wizard, terminal: &mut DefaultTerminal, key: char) {
        let hit = wizard
            .actions
            .iter()
            .find(|(_, ch)| *ch == key)
            .expect("visible control")
            .0;
        assert!(hit.width > 0 && hit.height > 0);
        wizard
            .handle(
                Event::Mouse(MouseEvent {
                    kind: MouseEventKind::Down(MouseButton::Left),
                    column: hit.x,
                    row: hit.y,
                    modifiers: KeyModifiers::NONE,
                }),
                terminal,
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn output_focus_and_scrollbar_do_not_move_the_inspector() {
        let (_dir, overrides) = fixture();
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.expanded = true;
        wizard.logs = (0..200).map(|n| format!("output {n}\n")).collect();
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::CrosstermBackend::new(std::io::stdout()))
                .unwrap();
        render(&mut wizard, 120, 40);
        let details = wizard.scroll;
        press(&mut wizard, &mut terminal, KeyCode::F(6)).await;
        press(&mut wizard, &mut terminal, KeyCode::PageUp).await;
        assert_eq!(wizard.output_scroll, 10);
        assert_eq!(wizard.scroll, details);
        render(&mut wizard, 120, 40);
        let area = wizard.output_area;
        wizard
            .handle(
                Event::Mouse(MouseEvent {
                    kind: MouseEventKind::Down(MouseButton::Left),
                    column: area.right() - 1,
                    row: area.bottom() - 1,
                    modifiers: KeyModifiers::NONE,
                }),
                &mut terminal,
            )
            .await
            .unwrap();
        assert_eq!(wizard.output_scroll, 0);
        assert_eq!(wizard.scroll, details);
    }

    #[tokio::test]
    async fn runtime_shortcuts_clicks_and_focused_fields_dispatch_the_same_commands() {
        let (_dir, overrides) = fixture();
        let path = yokai::settings::durable_path(&overrides.working_folder);
        let original = std::fs::read(&path).unwrap();
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::CrosstermBackend::new(std::io::stdout()))
                .unwrap();
        for (width, height) in [(80, 24), (120, 40)] {
            for input in ["lower", "upper", "click", "focus"] {
                let mut wizard = Wizard::new(&overrides, false, true).unwrap();
                press(&mut wizard, &mut terminal, KeyCode::Enter).await;
                assert_eq!(wizard.focused_key(), Some('A'));
                for key in ['A', 'E', 'M'] {
                    // Model discovery stays offline; only its dispatch is under test.
                    if key == 'M' {
                        wizard.runtime.agent = "unavailable-agent".into();
                    }
                    render(&mut wizard, width, height);
                    match input {
                        "lower" => {
                            press(
                                &mut wizard,
                                &mut terminal,
                                KeyCode::Char(key.to_ascii_lowercase()),
                            )
                            .await
                        }
                        "upper" => press(&mut wizard, &mut terminal, KeyCode::Char(key)).await,
                        "click" => click(&mut wizard, &mut terminal, key).await,
                        _ => {
                            for _ in 0..wizard.controls().len() {
                                if wizard.focused_key() == Some(key) {
                                    break;
                                }
                                press(&mut wizard, &mut terminal, KeyCode::Tab).await;
                            }
                            render(&mut wizard, width, height);
                            assert_eq!(wizard.focused_key(), Some(key));
                            press(&mut wizard, &mut terminal, KeyCode::Enter).await;
                        }
                    }
                    match key {
                        'A' => assert_eq!(wizard.runtime.agent, "claude", "{input}"),
                        'E' => assert_eq!(wizard.runtime.environment, 1, "{input}"),
                        _ => {
                            assert!(wizard.models.is_some(), "{input}");
                            render(&mut wizard, width, height);
                            press(&mut wizard, &mut terminal, KeyCode::Esc).await;
                            assert_eq!(wizard.focused_key(), Some('M'));
                        }
                    }
                }
                assert_eq!(std::fs::read(&path).unwrap(), original);
            }
        }
    }

    #[tokio::test]
    async fn text_entry_preserves_case_and_focus_and_ignores_background_clicks() {
        let (_dir, overrides) = fixture();
        let mut wizard = Wizard::new(&overrides, false, true).unwrap();
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::CrosstermBackend::new(std::io::stdout()))
                .unwrap();
        press(&mut wizard, &mut terminal, KeyCode::Enter).await;
        press(&mut wizard, &mut terminal, KeyCode::Char('m')).await;
        // Searching must type letters rather than dispatch runtime commands.
        for ch in "maei".chars() {
            press(&mut wizard, &mut terminal, KeyCode::Char(ch)).await;
        }
        assert!(render(&mut wizard, 80, 24).contains("maei"));
        press(&mut wizard, &mut terminal, KeyCode::Enter).await;
        assert!(matches!(wizard.input, Some(Input::Model(_))));
        for ch in "maeiAMEI".chars() {
            press(&mut wizard, &mut terminal, KeyCode::Char(ch)).await;
        }
        render(&mut wizard, 80, 24);
        click(&mut wizard, &mut terminal, 'A').await;
        press(&mut wizard, &mut terminal, KeyCode::Enter).await;
        assert_eq!(wizard.runtime.model, "maeiAMEI");
        assert_eq!(wizard.runtime.agent, "unavailable");
        assert_eq!(wizard.runtime.environment, 0);
        assert_eq!(wizard.focused_key(), Some('M'));
    }

    #[tokio::test]
    async fn arrows_choose_style_and_edit_tiers_without_saving() {
        let (_dir, overrides) = fixture();
        let path = yokai::settings::durable_path(&overrides.working_folder);
        let original = std::fs::read(&path).unwrap();
        let mut wizard = Wizard::new(&overrides, false, true).unwrap();
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::CrosstermBackend::new(std::io::stdout()))
                .unwrap();
        press(&mut wizard, &mut terminal, KeyCode::Down).await;
        press(&mut wizard, &mut terminal, KeyCode::Enter).await;
        assert!(wizard.runtime.use_tiers);
        assert_eq!(wizard.focused_key(), Some('6'));
        press(&mut wizard, &mut terminal, KeyCode::Enter).await;
        assert_eq!(wizard.editing_tier, Some(ModelTier::Low));
        press(&mut wizard, &mut terminal, KeyCode::Right).await;
        assert_eq!(wizard.runtime.agent_for(Some(ModelTier::Low)), "claude");
        press(&mut wizard, &mut terminal, KeyCode::Left).await;
        // Wraps to the last offered agent: antigravity, or an installed unverified one.
        let offered = yokai::agent_launch::offered();
        assert_eq!(
            wizard.runtime.agent_for(Some(ModelTier::Low)),
            offered.last().unwrap()
        );
        press(&mut wizard, &mut terminal, KeyCode::Esc).await;
        render(&mut wizard, 80, 24);
        click(&mut wizard, &mut terminal, '8').await;
        assert_eq!(wizard.editing_tier, Some(ModelTier::High));
        assert_eq!(std::fs::read(&path).unwrap(), original);
    }

    #[test]
    fn runtime_shows_only_the_draft_and_keeps_its_action_near_the_fields() {
        let (_dir, overrides) = fixture();
        let mut wizard = Wizard::new(&overrides, false, true).unwrap();
        wizard.choosing_style = false;
        wizard.runtime.agent = "codex".into();
        for (width, height) in [(80, 24), (160, 50)] {
            let screen = render(&mut wizard, width, height);
            assert!(
                screen.contains("Configure runtime") && screen.contains("codex"),
                "{screen}"
            );
            assert!(
                !screen.contains("unavailable"),
                "saved config must not contradict the draft\n{screen}"
            );
            let field = screen
                .lines()
                .position(|line| line.contains(" e "))
                .unwrap();
            let action = screen
                .lines()
                .position(|line| line.contains("Save and continue"))
                .unwrap();
            assert!(action > field && action - field <= 3, "{screen}");
        }
    }

    #[tokio::test]
    async fn confirmation_actions_stay_inside_the_dialog_and_back_keeps_the_draft() {
        let (_dir, overrides) = fixture();
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::CrosstermBackend::new(std::io::stdout()))
                .unwrap();
        for (width, height) in [(80, 24), (160, 50)] {
            wizard.confirm = Some(Confirm::SaveFailingGate);
            let screen = render(&mut wizard, width, height);
            assert!(
                screen.contains("Confirm") && screen.contains("Back"),
                "{screen}"
            );
            let dialog_top = screen
                .lines()
                .position(|line| line.contains("Review and confirm"))
                .unwrap();
            assert_eq!(wizard.actions.len(), 2);
            assert!(wizard.actions.iter().all(
                |(area, _)| area.y as usize > dialog_top && (area.y as usize) < dialog_top + 11
            ));
            click(&mut wizard, &mut terminal, 'n').await;
            assert!(wizard.confirm.is_none() && wizard.sensors.is_some());
        }
    }

    #[test]
    fn details_keep_the_full_failure_available_to_scroll() {
        let (_dir, overrides) = fixture();
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.select(Step::Ready).unwrap();
        wizard.failed = Some(JobKind::Ready);
        wizard.error = true;
        wizard.status = format!(
            "Readiness failed\n{}\nMissing project prerequisite",
            "Context line\n".repeat(20)
        );
        wizard.expanded = true;
        wizard.scroll = 12;
        assert!(render(&mut wizard, 80, 24).contains("Missing project prerequisite"));
    }
}
