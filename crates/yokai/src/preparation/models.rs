//! A cancellable ACP model menu. Search never changes the saved runtime.
use super::*;
use ratatui::{
    crossterm::event::KeyModifiers,
    widgets::{List, ListItem, ListState},
};

pub(super) enum Selection {
    Model(Option<String>),
    Custom,
    Cancel,
}

pub(super) struct Picker {
    agent: String,
    repo: std::path::PathBuf,
    current: String,
    query: String,
    menu: Vec<tori::ModelInfo>,
    task: Option<JoinHandle<Result<tori::ModelMenu>>>,
    status: String,
    selected: usize,
    state: ListState,
    hits: Vec<(Rect, usize)>,
}

impl Drop for Picker {
    fn drop(&mut self) {
        if let Some(task) = &self.task {
            task.abort();
        }
    }
}

impl Picker {
    pub fn new(agent: &str, repo: &Path, current: &str) -> Self {
        let mut picker = Self {
            agent: agent.into(),
            repo: repo.into(),
            current: current.into(),
            query: String::new(),
            menu: vec![],
            task: None,
            status: String::new(),
            selected: if current.is_empty() { 0 } else { 2 },
            state: ListState::default(),
            hits: vec![],
        };
        picker.fetch();
        picker
    }

    fn fetch(&mut self) {
        if self.task.is_some() {
            return;
        }
        let agent = self.agent.clone();
        let repo = self.repo.clone();
        self.status =
            "Loading the agent's model menu… You can still use its default or a custom ID.".into();
        self.task = Some(tokio::spawn(async move {
            let resolver = yokai::agent_launch::shared();
            tori::list_models(resolver.as_ref(), &agent, &repo).await
        }));
    }

    pub fn loading(&self) -> bool {
        self.task.is_some()
    }

    pub async fn close(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
            let _ = task.await;
        }
    }

    pub async fn poll(&mut self) -> bool {
        if !self.task.as_ref().is_some_and(|task| task.is_finished()) {
            return false;
        }
        let Some(task) = self.task.take() else {
            return false;
        };
        let selected_id = self
            .choices()
            .get(self.selected)
            .and_then(|(_, id)| id.clone());
        match task
            .await
            .map_err(anyhow::Error::from)
            .and_then(|result| result)
        {
            Ok(menu) => {
                self.menu = menu.models;
                self.status = if self.menu.is_empty() {
                    "This agent exposes no model menu. Use its default or enter a custom ID.".into()
                } else {
                    format!(
                        "{} models from {}. Type to filter by name or ID.",
                        self.menu.len(),
                        self.agent
                    )
                };
            }
            Err(error) => {
                self.status = format!(
                    "Model discovery failed: {error:#}. Check agent login, then F5 to retry."
                )
            }
        }
        self.selected = selected_id
            .and_then(|id| {
                self.choices()
                    .iter()
                    .position(|(_, candidate)| candidate.as_ref() == Some(&id))
            })
            .unwrap_or_else(|| self.selected.min(self.choices().len().saturating_sub(1)));
        true
    }

    fn choices(&self) -> Vec<(String, Option<String>)> {
        let mut choices = vec![
            ("Agent default".into(), None),
            ("Enter a custom model ID…".into(), None),
        ];
        if !self.current.is_empty() && !self.menu.iter().any(|m| m.id == self.current) {
            choices.push((
                format!("{} · current", self.current),
                Some(self.current.clone()),
            ));
        }
        let query = self.query.to_lowercase();
        choices.extend(
            self.menu
                .iter()
                .filter(|model| {
                    format!("{} {}", model.name, model.id)
                        .to_lowercase()
                        .contains(&query)
                })
                .map(|model| {
                    (
                        format!("{} · {}", model.name, model.id),
                        Some(model.id.clone()),
                    )
                }),
        );
        choices
    }

    fn choose(&self) -> Option<Selection> {
        if self.selected == 1 {
            return Some(Selection::Custom);
        }
        self.choices()
            .get(self.selected)
            .map(|(_, id)| Selection::Model(id.clone()))
    }

    fn select_match(&mut self) {
        let query = self.query.to_lowercase();
        self.selected = self
            .choices()
            .iter()
            .enumerate()
            .skip(2)
            .find(|(_, (label, _))| label.to_lowercase().contains(&query))
            .map_or(1, |(index, _)| index);
    }

    pub fn handle(&mut self, event: Event) -> Option<Selection> {
        match event {
            Event::Key(key) if key.kind == KeyEventKind::Press => match key.code {
                KeyCode::Esc => return Some(Selection::Cancel),
                KeyCode::Enter => return self.choose(),
                KeyCode::Up | KeyCode::BackTab => self.selected = self.selected.saturating_sub(1),
                KeyCode::Down | KeyCode::Tab => {
                    self.selected = (self.selected + 1).min(self.choices().len().saturating_sub(1))
                }
                KeyCode::F(5) => self.fetch(),
                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.query.clear();
                    self.selected = 0;
                }
                KeyCode::Char(ch) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.query.push(ch);
                    self.select_match();
                }
                KeyCode::Backspace => {
                    self.query.pop();
                    self.select_match();
                }
                _ => {}
            },
            Event::Paste(text) => {
                self.query.push_str(&text.replace(['\r', '\n'], " "));
                self.select_match();
            }
            Event::Mouse(mouse) => match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    if let Some((_, index)) = self
                        .hits
                        .iter()
                        .find(|(area, _)| area.contains((mouse.column, mouse.row).into()))
                    {
                        self.selected = *index;
                        return self.choose();
                    }
                }
                MouseEventKind::ScrollUp => self.selected = self.selected.saturating_sub(1),
                MouseEventKind::ScrollDown => {
                    self.selected = (self.selected + 1).min(self.choices().len().saturating_sub(1))
                }
                _ => {}
            },
            _ => {}
        }
        None
    }

    pub fn draw(&mut self, frame: &mut Frame, theme: &yokai::tui::Theme) {
        let area = frame
            .area()
            .centered(Constraint::Max(94), Constraint::Max(24));
        frame.render_widget(Clear, area);
        let block = Block::bordered()
            .title(format!(" Choose model / {} ", self.agent))
            .border_style(Style::default().fg(theme.turn))
            .style(Style::default().fg(theme.agent).bg(theme.bg));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let [search, list, status, help] = Layout::vertical([
            Constraint::Length(2),
            Constraint::Min(1),
            Constraint::Length(3),
            Constraint::Length(1),
        ])
        .areas(inner);
        frame.render_widget(
            Paragraph::new(format!(" Search: {}▏", self.query))
                .style(Style::default().fg(theme.turn)),
            search,
        );
        let choices = self.choices();
        let rows: Vec<_> = choices
            .iter()
            .map(|(label, _)| ListItem::new(label.as_str()))
            .collect();
        self.state.select(Some(self.selected));
        frame.render_stateful_widget(
            List::new(rows)
                .highlight_symbol("▸ ")
                .highlight_style(yokai::tui::selected_row_style(theme, theme.agent)),
            list,
            &mut self.state,
        );
        self.hits = (self.state.offset()..choices.len())
            .take(list.height as usize)
            .enumerate()
            .map(|(y, index)| (Rect::new(list.x, list.y + y as u16, list.width, 1), index))
            .collect();
        frame.render_widget(
            Paragraph::new(self.status.as_str())
                .wrap(Wrap { trim: false })
                .style(Style::default().fg(theme.mute)),
            status,
        );
        frame.render_widget(
            Paragraph::new(" ↑↓ select · Enter choose · F5 retry · Esc back")
                .style(Style::default().fg(theme.mute)),
            help,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filtering_keeps_default_custom_and_unknown_current_model() {
        let mut picker = Picker {
            agent: "test".into(),
            repo: ".".into(),
            current: "private-id".into(),
            query: "FAST".into(),
            menu: vec![
                tori::ModelInfo {
                    id: "provider/fast".into(),
                    name: "Fast model".into(),
                    description: None,
                    context_window: None,
                },
                tori::ModelInfo {
                    id: "provider/deep".into(),
                    name: "Deep model".into(),
                    description: None,
                    context_window: None,
                },
            ],
            task: None,
            status: String::new(),
            selected: 3,
            state: ListState::default(),
            hits: vec![],
        };
        assert_eq!(
            picker
                .choices()
                .iter()
                .map(|(_, id)| id.as_deref())
                .collect::<Vec<_>>(),
            vec![None, None, Some("private-id"), Some("provider/fast")]
        );
        assert!(
            matches!(picker.choose(), Some(Selection::Model(Some(id))) if id == "provider/fast")
        );
        picker.query.clear();
        picker.handle(Event::Paste("fast".into()));
        assert!(
            matches!(picker.choose(), Some(Selection::Model(Some(id))) if id == "provider/fast")
        );
    }

    #[tokio::test]
    async fn discovery_keeps_selection_and_cancellation_drops_the_job() {
        let mut picker = Picker::new("unavailable-agent", Path::new("."), "chosen");
        picker.close().await;
        picker.task = Some(tokio::spawn(async {
            Ok(tori::ModelMenu {
                current: None,
                models: vec![
                    tori::ModelInfo {
                        id: "other".into(),
                        name: "Other".into(),
                        description: None,
                        context_window: None,
                    },
                    tori::ModelInfo {
                        id: "chosen".into(),
                        name: "Chosen".into(),
                        description: None,
                        context_window: None,
                    },
                ],
            })
        }));
        tokio::task::yield_now().await;
        assert!(picker.poll().await);
        assert!(matches!(picker.choose(), Some(Selection::Model(Some(id))) if id == "chosen"));
        let task = tokio::spawn(std::future::pending());
        let abort = task.abort_handle();
        picker.task = Some(task);
        picker.close().await;
        assert!(abort.is_finished() && !picker.loading());
    }
}
