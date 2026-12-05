//! Compact review lists with an inspector; long evidence never widens a row.
use super::*;
use ratatui::{
    text::Span,
    widgets::{Cell, Row, Table, TableState},
};
use yokai::tui::Theme;

impl Wizard {
    fn summary_text(&self, theme: &Theme) -> Vec<Line<'static>> {
        let text = if self.step == Step::Runtime && self.choosing_style {
            vec![
                "One model".into(),
                "Use the same agent and model for every phase.".into(),
                "".into(),
                "Use tiers".into(),
                "Choose models for Low, Medium, High, and Ultra.".into(),
            ]
        } else if self.runtime_form() {
            self.runtime_text(theme)
        } else if self.step == Step::Ready && self.method_issue.is_some() {
            self.method_text(theme)
        } else if self.step == Step::Ready && !self.expanded {
            let mut lines = Vec::new();
            for step in self.steps().into_iter().filter(|s| *s != Step::Ready) {
                lines.push(heading(
                    &format!("{}  {}", self.number(step), step.label()),
                    theme,
                ));
                if matches!(
                    self.trail.states[step.index()],
                    timeline::State::Review | timeline::State::Failed
                ) {
                    lines.push(Line::styled(
                        "Needs review before starting",
                        Style::default().fg(theme.fail),
                    ));
                }
                lines.extend(self.review_summary(step));
                lines.push("".into());
            }
            lines.push(
                if self.ready {
                    "✓ Readiness passed. Choose Start run when ready."
                } else {
                    "Readiness needs attention. Review the incomplete steps."
                }
                .into(),
            );
            lines.push("".into());
            lines.push(
                if self.cfg.token_savings {
                    "Token savings is on: each phase reuses two agent sessions (one to plan, code and seal, one to review) and spends fewer tokens. Agents may not delegate to subagents."
                } else {
                    "Token savings is off: every agent turn opens a fresh session. Turn it on to reuse two sessions per phase and spend fewer tokens."
                }
                .into(),
            );
            lines.push("".into());
            lines.push(yokai::config::AUTONOMY_NOTICE.into());
            lines
        } else {
            self.review_text(theme)
        };
        self.issue_details(text, theme)
    }

    fn issue_details(&self, text: Vec<Line<'static>>, theme: &Theme) -> Vec<Line<'static>> {
        if !self.expanded || !self.error {
            return text;
        }
        let mut details = vec![heading("Issue", theme)];
        details.extend(
            self.status
                .lines()
                .map(|line| Line::styled(line.to_owned(), Style::default().fg(theme.fail))),
        );
        details.push("".into());
        details.extend(text);
        details
    }

    fn text_block(&self, title: &str, theme: &Theme) -> Block<'static> {
        if self.runtime_form()
            || self.choosing_style
            || (self.step == Step::Ready && !self.expanded)
        {
            Block::default().padding(ratatui::widgets::Padding::horizontal(1))
        } else {
            panel(title, theme)
        }
    }

    pub(super) fn review_height(&self, width: u16, theme: &Theme) -> u16 {
        let height = if matches!(self.step, Step::Sensors | Step::Assessment) {
            let (count, text) = if self.step == Step::Sensors {
                (self.sensor_rows(theme).len(), self.sensor_detail(theme))
            } else {
                (self.phase_rows(theme).len(), self.phase_detail(theme))
            };
            let detail_width = if width >= 112 {
                width * 57 / 100
            } else {
                width
            };
            let lines = Paragraph::new(self.issue_details(text, theme))
                .wrap(Wrap { trim: false })
                .line_count(detail_width.saturating_sub(4));
            if width >= 112 {
                (lines + 2).max(count + 4).clamp(12, 28)
            } else {
                (count + 4).min(9) + (lines + 2).clamp(6, 18)
            }
        } else {
            let block = self.text_block("", theme);
            let inner = block.inner(Rect::new(0, 0, width, 100));
            Paragraph::new(self.summary_text(theme))
                .wrap(Wrap { trim: false })
                .line_count(inner.width)
                + (100 - inner.height) as usize
        };
        let output = if self.expanded && !self.logs.is_empty() {
            6
        } else {
            0
        };
        (height + output).min(34) as u16
    }

    pub(super) fn draw_review(&mut self, frame: &mut Frame, area: Rect, theme: &Theme) {
        self.rows.clear();
        if self.runtime_form()
            && self.runtime.use_tiers
            && self.editing_tier.is_none()
            && area.width >= 70
            && area.height >= 14
        {
            let [top, bottom, environment] = Layout::vertical([
                Constraint::Length(6),
                Constraint::Length(6),
                Constraint::Min(2),
            ])
            .areas(area);
            for (index, band) in self.runtime.bands.iter().enumerate() {
                let pair =
                    Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
                        .split(if index < 2 { top } else { bottom });
                let slot = pair[index % 2];
                let key = ['6', '7', '8', '9'][index];
                let selected = self.focused_key() == Some(key);
                let title = format!(" {}  {} ", key, ["Low", "Medium", "High", "Ultra"][index]);
                let text = band
                    .iter()
                    .map(crate::init::format_candidate)
                    .collect::<Vec<_>>()
                    .join("\n");
                frame.render_widget(
                    Paragraph::new(text).wrap(Wrap { trim: false }).block(
                        Block::bordered()
                            .title(title)
                            .padding(ratatui::widgets::Padding::horizontal(1))
                            .border_style(Style::default().fg(if selected {
                                theme.turn
                            } else {
                                theme.border
                            })),
                    ),
                    slot,
                );
                self.actions.push((slot, key));
            }
            let label = if self.runtime.environment == 0 {
                "Host"
            } else {
                "Sandbox"
            };
            frame.render_widget(
                Paragraph::new(format!(
                    " e  Environment  {label}     Enter a tier to choose its agent and model"
                ))
                .style(Style::default().fg(if self.focused_key() == Some('E') {
                    theme.turn
                } else {
                    theme.mute
                }))
                .wrap(Wrap { trim: false }),
                environment,
            );
            self.actions.push((
                Rect::new(environment.x, environment.y, environment.width, 1),
                'E',
            ));
            if self.runtime.environment != 0 && environment.height > 1 {
                let image = Rect::new(
                    environment.x,
                    environment.y + 1,
                    environment.width,
                    environment.height - 1,
                );
                frame.render_widget(
                    Paragraph::new(format!(" i  Image  {}", self.runtime.image)).style(
                        Style::default().fg(if self.focused_key() == Some('I') {
                            theme.turn
                        } else {
                            theme.mute
                        }),
                    ),
                    image,
                );
                self.actions.push((image, 'I'));
            }
            return;
        }
        if !matches!(self.step, Step::Sensors | Step::Assessment) {
            let text = self.summary_text(theme);
            let inner = self.text_block(self.step.label(), theme).inner(area);
            let mut fields = vec![];
            let mut line_offset = 0u16;
            if self.runtime_form()
                || (self.step == Step::Ready && self.method_issue.is_none() && !self.expanded)
            {
                for line in &text {
                    let height = Paragraph::new(line.clone())
                        .wrap(Wrap { trim: false })
                        .line_count(inner.width)
                        .min(u16::MAX as usize) as u16;
                    let key = line
                        .spans
                        .first()
                        .and_then(|span| match span.content.as_ref() {
                            " a " => Some('A'),
                            " m " => Some('M'),
                            " e " => Some('E'),
                            " i " => Some('I'),
                            " 6 " => Some('6'),
                            " 7 " => Some('7'),
                            " 8 " => Some('8'),
                            " 9 " => Some('9'),
                            _ => None,
                        })
                        .or_else(|| {
                            if self.step != Step::Ready {
                                return None;
                            }
                            self.steps()
                                .into_iter()
                                .filter(|step| *step != Step::Ready)
                                .find(|step| {
                                    line.to_string()
                                        .starts_with(&format!("{}  ", self.number(*step)))
                                })
                                .map(|step| (b'0' + self.number(step) as u8) as char)
                        });
                    if let Some(key) = key {
                        fields.push((line_offset, height, key));
                    }
                    line_offset = line_offset.saturating_add(height);
                }
                if self.focus_moved {
                    if let Some((start, height, _)) = fields
                        .iter()
                        .find(|(_, _, key)| Some(*key) == self.focused_key())
                    {
                        if *start < self.scroll {
                            self.scroll = *start;
                        } else if start.saturating_add(*height)
                            > self.scroll.saturating_add(inner.height)
                        {
                            self.scroll =
                                start.saturating_add(*height).saturating_sub(inner.height);
                        }
                    }
                    self.focus_moved = false;
                }
            }
            self.inspector(frame, area, self.step.label(), text, theme);
            for (start, height, key) in fields {
                let visible_start = start.max(self.scroll);
                let visible_end = start
                    .saturating_add(height)
                    .min(self.scroll.saturating_add(inner.height));
                if visible_end > visible_start {
                    self.actions.push((
                        Rect::new(
                            inner.x,
                            inner.y + visible_start - self.scroll,
                            inner.width,
                            visible_end - visible_start,
                        ),
                        key,
                    ));
                }
            }
            return;
        }

        let sensor = self.step == Step::Sensors;
        let rows = if sensor {
            self.sensor_rows(theme)
        } else {
            self.phase_rows(theme)
        };
        let count = rows.len();
        self.row = self.row.min(count.saturating_sub(1));
        let [list, detail] = if area.width >= 84 && area.height >= 12 {
            Layout::horizontal([Constraint::Percentage(38), Constraint::Percentage(62)]).areas(area)
        } else {
            let list_height = (count as u16 + 4).min(9).min(area.height / 2);
            Layout::vertical([Constraint::Length(list_height), Constraint::Min(0)]).areas(area)
        };
        let summary = if sensor {
            self.sensors
                .as_ref()
                .map(|draft| {
                    format!(
                        "{} {} · {} gaps",
                        draft.proposal.scripts.len(),
                        if draft.proposal.scripts.len() == 1 {
                            "check"
                        } else {
                            "checks"
                        },
                        draft.proposal.gaps.len()
                    )
                })
                .unwrap_or_else(|| "Checks".into())
        } else {
            format!("{count} {}", if count == 1 { "phase" } else { "phases" })
        };
        let block = panel(&summary, theme);
        let inner = block.inner(list);
        frame.render_widget(block, list);
        let widths = if sensor {
            vec![
                Constraint::Min(8),
                Constraint::Length(8),
                Constraint::Length(8),
            ]
        } else {
            vec![
                Constraint::Length(5),
                Constraint::Min(8),
                Constraint::Length(7),
            ]
        };
        let headers = if sensor {
            vec!["Script", "Change", "Check"]
        } else {
            vec!["Phase", "Title", "Tier"]
        };
        let table = Table::new(rows, widths)
            .header(
                Row::new(headers)
                    .style(Style::default().fg(theme.mute))
                    .bottom_margin(1),
            )
            .row_highlight_style(yokai::tui::selected_row_style(theme, theme.agent))
            .highlight_symbol("▸ ")
            .column_spacing(1);
        let mut state = TableState::default().with_selected(self.row);
        frame.render_stateful_widget(table, inner, &mut state);
        self.rows = (state.offset()..count)
            .take(inner.height.saturating_sub(2) as usize)
            .enumerate()
            .map(|(y, index)| {
                (
                    Rect::new(inner.x, inner.y + 2 + y as u16, inner.width, 1),
                    index,
                )
            })
            .collect();
        let text = if sensor {
            self.sensor_detail(theme)
        } else {
            self.phase_detail(theme)
        };
        let title = if self.expanded {
            "Details"
        } else if sensor {
            "Selected check"
        } else {
            "Selected phase"
        };
        self.inspector(frame, detail, title, self.issue_details(text, theme), theme);
    }

    fn inspector(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        title: &str,
        text: Vec<Line<'static>>,
        theme: &Theme,
    ) {
        let block = self
            .text_block(title, theme)
            .border_style(Style::default().fg(if !self.output_focused {
                theme.turn
            } else {
                theme.border
            }));
        let inner = block.inner(area);
        let paragraph = Paragraph::new(text).wrap(Wrap { trim: false });
        let max_scroll = paragraph
            .line_count(inner.width)
            .saturating_sub(inner.height as usize);
        self.scroll = self.scroll.min(max_scroll.min(u16::MAX as usize) as u16);
        self.detail_area = area;
        self.detail_max = max_scroll.min(u16::MAX as usize) as u16;
        frame.render_widget(paragraph.scroll((self.scroll, 0)).block(block), area);
        super::chrome::draw_scrollbar(frame, area, self.scroll as usize, max_scroll, theme);
    }

    fn runtime_text(&self, theme: &Theme) -> Vec<Line<'static>> {
        let model = if self.runtime.model_for(self.editing_tier).is_empty() {
            "Agent default"
        } else {
            self.runtime.model_for(self.editing_tier)
        };
        let mut text = vec![
            field(
                "Agent",
                self.runtime.agent_for(self.editing_tier),
                'A',
                self.focused_key(),
                theme,
            ),
            "".into(),
            field("Model", model, 'M', self.focused_key(), theme),
        ];
        if self.editing_tier.is_some() {
            return text;
        }
        if self.runtime.use_tiers {
            text.clear();
            for (index, band) in self.runtime.bands.iter().enumerate() {
                if index > 0 {
                    text.push("".into());
                }
                text.push(field(
                    ["Low", "Medium", "High", "Ultra"][index],
                    &band
                        .iter()
                        .map(crate::init::format_candidate)
                        .collect::<Vec<_>>()
                        .join(" → "),
                    (b'6' + index as u8) as char,
                    self.focused_key(),
                    theme,
                ));
            }
        }
        text.extend([
            "".into(),
            field(
                "Environment",
                self.runtime.environment_label(),
                'E',
                self.focused_key(),
                theme,
            ),
        ]);
        if self.runtime.environment != 0 {
            text.extend([
                "".into(),
                field("Image", &self.runtime.image, 'I', self.focused_key(), theme),
            ]);
        }
        if !self.runtime.use_tiers && self.runtime.has_custom_tiers(&self.cfg) {
            text.push("".into());
            text.push(Line::styled(
                "Saving uses this model for all four tiers.",
                Style::default().fg(theme.mute),
            ));
        }
        text
    }

    fn review_summary(&self, step: Step) -> Vec<Line<'static>> {
        match step {
            Step::Runtime if self.runtime.use_tiers => self
                .runtime
                .bands
                .iter()
                .enumerate()
                .map(|(index, band)| {
                    format!(
                        "{}: {}",
                        ["Low", "Medium", "High", "Ultra"][index],
                        band.iter()
                            .map(crate::init::format_candidate)
                            .collect::<Vec<_>>()
                            .join(" → ")
                    )
                    .into()
                })
                .collect(),
            Step::Sandbox if self.runtime.environment != 0 => vec![format!(
                "{} · {}",
                self.runtime.environment_label(),
                self.runtime.image
            )
            .into()],
            Step::Sensors if self.trail.states[step.index()] == timeline::State::Complete => {
                vec![format!(
                    "{} · {}",
                    self.step_summary(step),
                    if self.ready { "passed" } else { "approved" }
                )
                .into()]
            }
            Step::Assessment => {
                let scope = yokai::assessment::capture(&self.cfg).unwrap_or_default();
                self.assessment
                    .as_ref()
                    .map_or(&self.cfg.phases, |draft| &draft.choices)
                    .iter()
                    .filter(|(id, _)| scope.contains_key(*id))
                    .map(|(id, choice)| {
                        format!(
                            "{id}: {}",
                            choice.tier.map_or("missing", |tier| tier.as_str())
                        )
                        .into()
                    })
                    .collect()
            }
            _ => vec![self.step_summary(step).into()],
        }
    }

    fn method_text(&self, theme: &Theme) -> Vec<Line<'static>> {
        let mut text = vec![
            "  /junji begin".into(),
            "  /junji plan".into(),
            "  /junji refine".into(),
            "".into(),
            "New project? Use /junji next for a bootstrap phase that creates and verifies real project checks.".into(),
            "Then return here with yokai setup.".into(),
            "".into(),
        ];
        if self.expanded {
            text.push(heading("Project handoff", theme));
            if let Some(issue) = &self.method_issue {
                text.extend(issue.lines().map(|line| Line::from(line.to_owned())));
            }
        }
        text
    }

    fn sensor_rows(&self, theme: &Theme) -> Vec<Row<'static>> {
        let Some(draft) = &self.sensors else {
            return vec![];
        };
        let mut rows: Vec<_> = draft
            .proposal
            .scripts
            .iter()
            .map(|(name, script)| {
                let change = match draft.original.get(name) {
                    None => "Add",
                    Some(old) if old == &script.content => "Keep",
                    Some(_) => "Replace",
                };
                let result = draft
                    .smoke
                    .as_ref()
                    .and_then(|smoke| smoke.results.iter().find(|r| r.name == *name));
                let (status, color) = result.map_or(("Pending", theme.mute), |r| {
                    if r.passed {
                        ("Pass", theme.pass)
                    } else {
                        ("Fail", theme.fail)
                    }
                });
                Row::new(vec![
                    Cell::from(name.clone()),
                    Cell::from(change),
                    Cell::from(status).style(Style::default().fg(color)),
                ])
            })
            .collect();
        rows.extend(draft.proposal.removals.keys().map(|name| {
            Row::new(vec![name.clone(), "Remove".into(), "Review".into()])
                .style(Style::default().fg(theme.fail))
        }));
        rows.push(Row::new(vec![
            "Review notes",
            "",
            if draft.proposal.gaps.is_empty() {
                "Coverage"
            } else {
                "Gaps"
            },
        ]));
        rows
    }

    pub(super) fn sensor_detail(&self, theme: &Theme) -> Vec<Line<'static>> {
        let Some(draft) = &self.sensors else {
            return vec!["Preparing repository-backed checks…".into()];
        };
        let mut text = vec![];
        if draft.proposal.scripts.is_empty() {
            return vec![
                heading("No checks yet", theme),
                "".into(),
                "Checks are the scripts Yokai runs after every phase to decide whether it passed.".into(),
                "".into(),
                "Continue without checks runs with none: each phase is reviewed by the judge only, and nothing runs your tests. The choice is saved in .koi/yokai.yml until you add scripts.".into(),
                "".into(),
                "Propose with the agent asks your agent to draft them from the verification bar, CI and package scripts. You can give it instructions first. It is one read-only agent turn, and nothing is saved until you approve.".into(),
                "".into(),
                format!(
                    "Or write them yourself: add executable scripts to {} and choose Reload.",
                    {
                        let dir = self.cfg.sensors_dir();
                        dir.strip_prefix(&self.cfg.repo)
                            .unwrap_or(&dir)
                            .display()
                            .to_string()
                    }
                )
                .into(),
            ];
        }
        if let Some((name, script)) = draft.proposal.scripts.iter().nth(self.row) {
            text.push(heading(name, theme));
            text.push("".into());
            text.extend(
                script
                    .content
                    .lines()
                    .map(|line| Line::styled(format!("  {line}"), Style::default().fg(theme.tool))),
            );
            text.extend([
                "".into(),
                heading("Source", theme),
                script.source.clone().into(),
                "".into(),
                heading("Coverage", theme),
                script.covers.clone().into(),
            ]);
            if !script.prerequisites.is_empty() {
                text.extend(["".into(), heading("Requires", theme)]);
                text.extend(
                    script
                        .prerequisites
                        .iter()
                        .map(|line| Line::from(format!("• {line}"))),
                );
            }
            if let Some(result) = draft
                .smoke
                .as_ref()
                .and_then(|smoke| smoke.results.iter().find(|r| r.name == *name))
            {
                text.extend([
                    "".into(),
                    heading(
                        &format!(
                            "{} · exit {:?}",
                            if result.passed { "Passed" } else { "Failed" },
                            result.code
                        ),
                        theme,
                    ),
                ]);
                text.extend(
                    result
                        .output
                        .lines()
                        .map(|line| Line::from(line.to_owned())),
                );
            }
            if self.expanded {
                let old = draft.original.get(name).map(String::as_str).unwrap_or("");
                if old != script.content {
                    text.extend(["".into(), heading("Changes", theme)]);
                    let diff = format!(
                        "@@ -1,{} +1,{} @@\n{}{}",
                        old.lines().count(),
                        script.content.lines().count(),
                        old.lines()
                            .map(|line| format!("-{line}\n"))
                            .collect::<String>(),
                        script
                            .content
                            .lines()
                            .map(|line| format!("+{line}\n"))
                            .collect::<String>()
                    );
                    text.extend(yokai::highlight::highlight_diff(
                        name,
                        &diff,
                        &yokai::tui::highlight_palette(theme),
                    ));
                }
            }
        } else if let Some((name, reason)) = self
            .row
            .checked_sub(draft.proposal.scripts.len())
            .and_then(|index| draft.proposal.removals.iter().nth(index))
        {
            text.extend([
                heading(&format!("Remove {name}"), theme),
                reason.clone().into(),
            ]);
            if let Some(original) = draft.original.get(name) {
                text.extend(["".into(), heading("Existing script", theme)]);
                text.extend(original.lines().map(|line| Line::from(line.to_owned())));
            }
        } else {
            text.extend([heading("Verification bar", theme)]);
            text.extend(draft.bar.lines().map(|line| Line::from(line.to_owned())));
            text.extend([
                "".into(),
                heading("Proposal", theme),
                draft.proposal.rationale.clone().into(),
            ]);
            for gap in &draft.proposal.gaps {
                text.extend([
                    "".into(),
                    Line::styled(
                        format!("Missing check: {gap}"),
                        Style::default().fg(theme.fail),
                    ),
                ]);
            }
            for exclusion in &draft.proposal.exclusions {
                text.extend([
                    "".into(),
                    Line::from(format!("Outside executable gate: {exclusion}")),
                ]);
            }
        }
        text
    }

    fn phase_rows(&self, theme: &Theme) -> Vec<Row<'static>> {
        let Some(draft) = &self.assessment else {
            return vec![];
        };
        draft
            .scope
            .iter()
            .map(|(id, scope)| {
                let choice = draft.choices.get(id);
                let tier = choice
                    .and_then(|c| c.tier)
                    .map_or("missing", |tier| tier.as_str());
                Row::new(vec![
                    Cell::from(id.clone()),
                    Cell::from(scope.lines().next().unwrap_or("").to_owned()),
                    Cell::from(tier).style(Style::default().fg(if tier == "missing" {
                        theme.fail
                    } else {
                        theme.turn
                    })),
                ])
            })
            .collect()
    }

    pub(super) fn phase_detail(&self, theme: &Theme) -> Vec<Line<'static>> {
        let Some(draft) = &self.assessment else {
            return vec!["Assessing unfinished phases…".into()];
        };
        let Some((id, scope)) = draft.scope.iter().nth(self.row) else {
            return vec!["No unfinished phases.".into()];
        };
        let choice = draft.choices.get(id);
        let mut text = vec![
            heading(
                &format!("{id} · {}", scope.lines().next().unwrap_or("")),
                theme,
            ),
            "".into(),
        ];
        if let Some(tier) = choice.and_then(|c| c.tier) {
            text.push(heading(&format!("Tier: {}", tier.as_str()), theme));
            if let Some(candidate) = self.cfg.preferred_candidate(config::RoleKind::Coder, tier) {
                text.push(format!("Coder: {}", crate::init::format_candidate(candidate)).into());
            }
        } else {
            text.push("Tier needed".into());
        }
        text.extend([
            "".into(),
            heading("Why this choice", theme),
            choice
                .and_then(|c| c.reason.clone())
                .unwrap_or_else(|| "Reason needed".into())
                .into(),
        ]);
        if self.expanded {
            text.extend(["".into(), heading("Phase scope and verification", theme)]);
            text.extend(scope.lines().map(|line| Line::from(line.to_owned())));
        }
        text
    }
}

fn heading(text: &str, theme: &Theme) -> Line<'static> {
    Line::styled(
        text.to_owned(),
        Style::default()
            .fg(theme.agent)
            .add_modifier(Modifier::BOLD),
    )
}

fn field(
    label: &str,
    value: &str,
    key: char,
    focused: Option<char>,
    theme: &Theme,
) -> Line<'static> {
    let selected = focused == Some(key);
    Line::from(vec![
        Span::styled(
            format!(" {} ", key.to_ascii_lowercase()),
            if selected {
                Style::default()
            } else {
                Style::default().fg(theme.mute)
            },
        ),
        Span::raw(format!("  {label:<12}")),
        Span::styled(
            value.to_owned(),
            Style::default()
                .fg(theme.agent)
                .add_modifier(Modifier::BOLD),
        ),
    ])
    .style(if selected {
        yokai::tui::selected_row_style(theme, theme.agent)
    } else {
        Style::default()
    })
}

fn panel<'a>(title: &str, theme: &Theme) -> Block<'a> {
    Block::bordered()
        .title(format!(" {title} "))
        .padding(ratatui::widgets::Padding::horizontal(1))
        .border_style(Style::default().fg(theme.border))
}
