//! One resumable preparation surface. Approved checkpoints live on disk; drafts do not.
mod assessment;
mod evidence;
mod flow;
mod jobs;
mod runtime;
mod sandbox_proposal;
mod sensors;

use anyhow::{bail, Context, Result};
use ratatui::{
    crossterm::{
        event::{self, Event, KeyCode, KeyEventKind, MouseButton, MouseEventKind},
        event::{
            DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
        },
        execute,
    },
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::Line,
    widgets::{Block, Clear, Paragraph, Wrap},
    DefaultTerminal, Frame,
};
use std::{path::Path, time::Duration};
use tokio::{
    sync::mpsc::{unbounded_channel, UnboundedReceiver},
    task::JoinHandle,
};
use tori::NativeAcpConnector;
use yokai::{
    config::{self, Overrides},
    domain::BuildStrategy,
    ModelTier, RunConfig, SandboxBackend, ThemeHour,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Runtime,
    Sandbox,
    Sensors,
    Assessment,
    Ready,
}
const STEPS: [Step; 5] = [
    Step::Runtime,
    Step::Sandbox,
    Step::Sensors,
    Step::Assessment,
    Step::Ready,
];
impl Step {
    fn label(self) -> &'static str {
        match self {
            Self::Runtime => "Runtime",
            Self::Sandbox => "Environment",
            Self::Sensors => "Sensors",
            Self::Assessment => "Phase assessment",
            Self::Ready => "Readiness",
        }
    }
}
#[derive(Clone, Copy)]
enum Confirm {
    SaveFailingGate,
}
enum Input {
    Revision(String),
    Reason(String),
    Model(String),
    Image(String),
}
enum JobResult {
    Sensors(Box<sensors::Draft>, Result<()>),
    Assessment(assessment::Draft, Result<()>),
    Environment(Result<()>),
    Ready(Result<Option<evidence::Evidence>>),
    Dockerfile(Result<sandbox_proposal::Proposal>),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JobKind {
    Generate,
    Smoke,
    Environment,
    Build,
    Ready,
    Dockerfile,
}

struct Pending {
    kind: JobKind,
    task: JoinHandle<JobResult>,
    logs: UnboundedReceiver<String>,
}
impl Drop for Pending {
    fn drop(&mut self) {
        self.task.abort();
    }
}

struct Wizard {
    cfg: RunConfig,
    overrides: Overrides,
    host: bool,
    step: Step,
    sensors: Option<sensors::Draft>,
    assessment: Option<assessment::Draft>,
    dockerfile: Option<(String, String)>,
    build_review: Option<String>,
    row: usize,
    scroll: u16,
    logs: String,
    status: String,
    error: bool,
    pending: Option<Pending>,
    confirm: Option<Confirm>,
    input: Option<Input>,
    ready: bool,
    start_requested: bool,
    environment_ready: bool,
    actions: Vec<(Rect, char)>,
    focus: usize,
    expanded: bool,
    runtime_edit: bool,
    auto: bool,
    failed: Option<JobKind>,
    runtime: runtime::Draft,
    evidence: Option<evidence::Evidence>,
    ready_evidence: Option<evidence::Evidence>,
    connector: std::sync::Arc<dyn tori::AgentConnector>,
    /// Opt-in review pace. Flow (the default) accepts complete suggestions.
    detail: bool,
    /// Opened from the cockpit Prepare control. Flow does not auto-start.
    menu: bool,
    /// Program used for Dockerfile and script edits. Unset reads `$VISUAL`, then `$EDITOR`.
    editor_program: Option<String>,
}

pub(crate) fn resolve(overrides: &Overrides, host: bool) -> Result<RunConfig> {
    let mut cfg = config::resolve(overrides.clone())?;
    if host {
        cfg.sandbox.enabled = false;
    }
    Ok(cfg)
}

pub(crate) fn needed(cfg: &RunConfig) -> bool {
    !yokai::settings::durable_path(&cfg.working_folder).is_file()
        || yokai::gate_review::check(cfg).is_err()
        || yokai::assessment::check(cfg).is_err()
}

pub(crate) async fn run(
    overrides: &Overrides,
    host: bool,
    menu: bool,
    detail: bool,
) -> Result<bool> {
    let mut wizard = Wizard::new(overrides, host, menu)?;
    wizard.detail = detail;
    if detail {
        wizard.status = "Detail pace. Review each suggestion before it continues.".into();
    }
    let mut terminal = ratatui::init();
    let result = async {
        execute!(std::io::stdout(), EnableMouseCapture, EnableBracketedPaste)?;
        let mut dirty = true;
        'wizard: loop {
            if wizard.poll_job().await {
                dirty = true;
            }
            if wizard.start_requested && wizard.ready {
                break 'wizard Ok(true);
            }
            if wizard.auto {
                if let Err(error) = wizard.advance() {
                    wizard.status = format!("{error:#}");
                    wizard.error = true;
                }
                dirty = true;
            }
            if dirty {
                terminal.draw(|frame| wizard.draw(frame))?;
                dirty = false;
            }
            let events = next_events(wizard.pending.is_some()).await?;
            // An idle timeout is an empty batch. Only a delivered event, including
            // a no-op key, marks the screen dirty and draws again.
            if !redraws_after_wait(events.len()) {
                continue;
            }
            for event in events {
                match wizard.handle(event, &mut terminal).await {
                    Ok(Some(start)) => break 'wizard Ok(start),
                    Ok(None) => dirty = true,
                    Err(error) => {
                        wizard.status = format!("{error:#}");
                        wizard.error = true;
                        dirty = true;
                    }
                }
            }
        }
    }
    .await;
    if let Some(pending) = wizard.pending.take() {
        pending.task.abort();
        // Wait for cancellation to drop subprocess guards and temporary files.
        let mut pending = pending;
        let _ = (&mut pending.task).await;
    }
    let _ = execute!(
        std::io::stdout(),
        DisableMouseCapture,
        DisableBracketedPaste
    );
    ratatui::restore();
    result
}

/// Idle preparation parks. A running job wakes often enough to notice output
/// without redrawing on a timer.
fn input_wait(pending: bool) -> Duration {
    if pending {
        Duration::from_millis(80)
    } else {
        Duration::from_secs(60)
    }
}

/// A delivered event is the only way back to a frame after the screen is clean.
fn redraws_after_wait(event_count: usize) -> bool {
    event_count > 0
}

async fn next_events(pending: bool) -> Result<Vec<Event>> {
    let wait = input_wait(pending);
    let joined = tokio::task::spawn_blocking(move || -> Result<Vec<Event>> {
        if !event::poll(wait)? {
            return Ok(Vec::new());
        }
        let mut events = vec![event::read()?];
        while event::poll(Duration::ZERO)? {
            events.push(event::read()?);
        }
        Ok(events)
    })
    .await;
    match joined {
        Ok(events) => events,
        Err(error) => bail!("input task stopped: {error}"),
    }
}

impl Wizard {
    fn new(overrides: &Overrides, host: bool, menu: bool) -> Result<Self> {
        let cfg = resolve(overrides, host)?;
        let step = if menu || !yokai::settings::durable_path(&cfg.working_folder).is_file() {
            Step::Runtime
        } else if cfg.sandbox.enabled && yokai::gate_review::check(&cfg).is_err() {
            Step::Sandbox
        } else if yokai::gate_review::check(&cfg).is_err() {
            Step::Sensors
        } else if yokai::assessment::check(&cfg).is_err() {
            Step::Assessment
        } else {
            Step::Ready
        };
        let environment_ready = !cfg.sandbox.enabled || yokai::gate_review::check(&cfg).is_ok();
        let runtime = runtime::Draft::load(&cfg)?;
        let mut wizard = Self {
            cfg,
            overrides: overrides.clone(),
            host,
            step,
            sensors: None,
            assessment: None,
            dockerfile: None,
            build_review: None,
            row: 0,
            scroll: 0,
            logs: String::new(),
            status: "Flow pace. Enter accepts the suggestion. d switches to detail.".into(),
            error: false,
            pending: None,
            confirm: None,
            input: None,
            ready: false,
            start_requested: false,
            environment_ready,
            actions: vec![],
            focus: 0,
            expanded: false,
            runtime_edit: false,
            auto: true,
            failed: None,
            runtime,
            evidence: None,
            ready_evidence: None,
            connector: std::sync::Arc::new(NativeAcpConnector),
            detail: false,
            menu,
            editor_program: None,
        };
        wizard.load_step()?;
        Ok(wizard)
    }

    fn reload(&mut self) -> Result<()> {
        self.cfg = resolve(&self.overrides, self.host)?;
        self.ready = false;
        Ok(())
    }
    fn load_step(&mut self) -> Result<()> {
        self.row = 0;
        self.scroll = 0;
        self.logs.clear();
        if self.step == Step::Sensors && self.sensors.is_none() {
            self.sensors = Some(sensors::Draft::load(&self.cfg)?);
        }
        if self.step == Step::Assessment && self.assessment.is_none() {
            self.assessment = Some(assessment::Draft::load(&self.cfg)?);
        }
        Ok(())
    }
    fn select(&mut self, step: Step) -> Result<()> {
        self.step = step;
        self.focus = 0;
        self.expanded = false;
        self.runtime_edit = false;
        self.auto = true;
        self.failed = None;
        self.error = false;
        self.load_step()
    }
    fn next_needed(&mut self) -> Result<()> {
        self.reload()?;
        let next = if !self.environment_ready {
            Step::Sandbox
        } else if yokai::gate_review::check(&self.cfg).is_err() {
            Step::Sensors
        } else if yokai::assessment::check(&self.cfg).is_err() {
            Step::Assessment
        } else {
            Step::Ready
        };
        self.select(next)
    }
    fn start(&mut self, kind: JobKind, make: impl FnOnce(jobs::Logs) -> JoinHandle<JobResult>) {
        let (tx, rx) = unbounded_channel();
        self.logs.clear();
        self.scroll = 0;
        self.error = false;
        self.status = "Working… Esc cancels. d holds detail and keeps this job.".into();
        self.focus = 0;
        self.failed = None;
        self.auto = false;
        self.pending = Some(Pending {
            kind,
            task: make(tx),
            logs: rx,
        });
    }
    fn generate(&mut self, feedback: String) -> Result<()> {
        self.reload()?;
        let cfg = self.cfg.clone();
        let connector = self.connector.clone();
        match self.step {
            Step::Sensors => {
                let draft = self.sensors.take().context("no sensor draft")?;
                self.start(JobKind::Generate, move |logs| {
                    tokio::spawn(async move {
                        let mut draft = draft;
                        draft.smoke = None;
                        let result = draft
                            .generate(&cfg, connector.as_ref(), &feedback, &logs)
                            .await;
                        let result = result.map(|proposal| draft.proposal = proposal);
                        JobResult::Sensors(Box::new(draft), result)
                    })
                });
            }
            Step::Assessment => {
                let draft = self.assessment.take().context("no assessment draft")?;
                self.start(JobKind::Generate, move |logs| {
                    tokio::spawn(async move {
                        let mut draft = draft;
                        let result = async {
                            let mut choices = draft
                                .generate(&cfg, connector.as_ref(), &feedback, &logs)
                                .await?;
                            if !flow::proposal_ready(&draft.scope, &choices) {
                                let gap = flow::assessment_gap(&draft.scope, &choices);
                                let rejected = serde_json::to_string(&choices).unwrap_or_default();
                                let _ = logs.send(format!(
                                    "\n{gap}\nRetrying once with the same read-only permissions…\n"
                                ));
                                let retry_feedback = format!(
                                    "{feedback}\nThe previous proposal was rejected: {gap}\nRejected JSON:\n{rejected}\nReturn ONLY the corrected JSON. Read-only: no edits, checks, delegation, or commits."
                                );
                                choices = draft
                                    .generate(&cfg, connector.as_ref(), &retry_feedback, &logs)
                                    .await?;
                            }
                            // An incomplete parse is still the draft under review. Approve
                            // records it once the operator fills the gap; it is not a failed job.
                            draft.choices = choices;
                            Ok(())
                        }
                        .await;
                        JobResult::Assessment(draft, result)
                    })
                });
            }
            Step::Sandbox => self.propose_environment(feedback)?,
            _ => {}
        }
        Ok(())
    }
    fn smoke(&mut self) -> Result<()> {
        self.reload()?;
        let cfg = self.cfg.clone();
        self.sensors.as_ref().context("no sensor draft")?.review()?;
        let draft = self.sensors.take().context("no sensor draft")?;
        self.evidence = None;
        self.start(JobKind::Smoke, move |logs| {
            tokio::spawn(async move {
                let mut draft = draft;
                draft.smoke = None;
                let result = draft
                    .run_smoke(&cfg, &logs)
                    .await
                    .map(|smoke| draft.smoke = Some(smoke));
                JobResult::Sensors(Box::new(draft), result)
            })
        });
        Ok(())
    }
    fn build(&mut self) -> Result<()> {
        self.reload()?;
        if !self.cfg.sandbox.enabled {
            bail!("select sandbox mode in Environment settings first");
        }
        invalidate_environment(&self.cfg)?;
        let cfg = self.cfg.clone();
        self.sensors = None;
        self.environment_ready = false;
        self.start(JobKind::Build, move |logs| tokio::spawn(async move {
            let result = async {
                let backend = match cfg.sandbox.backend { SandboxBackend::Docker => "docker", SandboxBackend::Apple => "container" };
                let args = vec!["build".into(), "-f".into(), cfg.project_home().join(config::SANDBOX_DOCKERFILE_NAME).display().to_string(), "-t".into(), cfg.sandbox.resolved_image().into(), ".".into()];
                let (code, _) = jobs::command(Path::new(backend), &args, &cfg.repo, None, &logs).await?;
                if code != Some(0) { bail!("image build failed; edit Dockerfile or fix the environment and retry"); }
                // The explicit Build confirmation includes replacing the named sandbox.
                let name = yokai::sandbox::resolved_sandbox_name(&cfg);
                let program = if cfg.sandbox.backend == SandboxBackend::Docker { "sbx" } else { "container" };
                let args = if cfg.sandbox.backend == SandboxBackend::Docker { vec!["rm".into(), "--force".into(), name] } else { vec!["delete".into(), "--force".into(), name] };
                let backend = cfg.sandbox.backend;
                let name = yokai::sandbox::resolved_sandbox_name(&cfg);
                let exists = tokio::task::spawn_blocking(move || yokai::sandbox::sandbox_is_present(backend, &name)).await??;
                if exists {
                    let (code, _) = jobs::command(Path::new(program), &args, &cfg.repo, Some(Duration::from_secs(60)), &logs).await?;
                    if code != Some(0) { bail!("image built, but old sandbox could not be removed; do not reuse it with the new image"); }
                }
                let mut args = child_args(&cfg, false, "environment");
                let lease = tempfile::Builder::new().prefix(".yokai-preparation-job-").tempdir_in(&cfg.working_folder)?;
                args.extend(["--preparation-lease".into(), lease.path().display().to_string()]);
                let (code, _) = jobs::command(&std::env::current_exe()?, &args, &cfg.repo, None, &logs).await?;
                if code != Some(0) { bail!("image built, but sandbox readiness failed"); }
                Ok(())
            }.await;
            JobResult::Environment(result)
        }));
        Ok(())
    }
    async fn settings(&mut self, terminal: &mut DefaultTerminal, sandbox: bool) -> Result<()> {
        let _ = execute!(
            std::io::stdout(),
            DisableMouseCapture,
            DisableBracketedPaste
        );
        ratatui::restore();
        let result = if sandbox {
            crate::setup::run_themed(
                crate::setup::SetupOptions {
                    project_home: self.cfg.project_home(),
                    repo: self.cfg.repo.clone(),
                    yes: false,
                    sandbox: None,
                    backend: None,
                    image: None,
                    agents: vec![],
                },
                self.cfg.theme.unwrap_or(ThemeHour::Terminal),
            )
            .await
        } else {
            crate::init::run_themed(
                crate::init::InitOptions {
                    repo: self.cfg.repo.clone(),
                    working_folder: self.cfg.working_folder.clone(),
                    yes: false,
                    agent: None,
                    model: None,
                    effort: None,
                    permission: None,
                    max_iters: None,
                },
                self.cfg.theme.unwrap_or(ThemeHour::Terminal),
            )
            .await
        };
        *terminal = ratatui::init();
        execute!(std::io::stdout(), EnableMouseCapture, EnableBracketedPaste)?;
        if result? {
            self.reload()?;
            self.sensors = None;
            self.environment_ready = false;
            self.status = "Approved settings saved.".into();
            self.select(Step::Sandbox)?;
        }
        Ok(())
    }
    async fn edit(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        let (filename, text) = match self.step {
            Step::Sensors => {
                let draft = self.sensors.as_ref().context("no sensor proposal")?;
                let (name, script) = draft
                    .proposal
                    .scripts
                    .iter()
                    .nth(self.row)
                    .context("Generate a proposal first")?;
                (name.clone(), script.content.clone())
            }
            Step::Sandbox => (
                config::SANDBOX_DOCKERFILE_NAME.into(),
                self.dockerfile
                    .as_ref()
                    .map(|(_, body)| body.clone())
                    .unwrap_or(
                        std::fs::read_to_string(self.cfg.sandbox_dockerfile()).unwrap_or_default(),
                    ),
            ),
            _ => return Ok(()),
        };
        let directory = tempfile::tempdir_in(&self.cfg.working_folder)?;
        let file = directory.path().join(&filename);
        std::fs::write(&file, &text)?;
        let editor = self
            .editor_program
            .clone()
            .filter(|editor| !editor.trim().is_empty())
            .or_else(|| std::env::var("VISUAL").ok())
            .or_else(|| std::env::var("EDITOR").ok())
            .filter(|editor| !editor.trim().is_empty())
            .unwrap_or_else(|| "vi".into());
        // The wizard only owns the terminal when stdout is one. Tests drive a
        // headless backend and still need the editor process to run.
        let interactive = std::io::IsTerminal::is_terminal(&std::io::stdout());
        if interactive {
            let _ = execute!(
                std::io::stdout(),
                DisableMouseCapture,
                DisableBracketedPaste
            );
            ratatui::restore();
        }
        let result = tokio::process::Command::new("sh")
            .args(["-c", &format!("exec {editor} \"$1\""), "yokai-editor"])
            .arg(&file)
            .status()
            .await;
        if interactive {
            *terminal = ratatui::init();
            execute!(std::io::stdout(), EnableMouseCapture, EnableBracketedPaste)?;
        }
        if !result?.success() {
            bail!("editor exited unsuccessfully; proposal unchanged");
        }
        let edited = std::fs::read_to_string(file)?;
        if self.step == Step::Sensors {
            let draft = self.sensors.as_mut().context("no sensor proposal")?;
            if let Some(script) = draft.proposal.scripts.get_mut(&filename) {
                script.content = edited;
            }
            draft.smoke = None;
            self.status = "Draft edited. Review commands and smoke again before saving.".into();
        } else {
            let original = self
                .dockerfile
                .as_ref()
                .map(|(original, _)| original.clone())
                .unwrap_or(text);
            self.dockerfile = Some((original, edited));
            self.build_review = Some(yokai::gate_review::environment_fingerprint(&self.cfg)?);
            self.status = "Review the Dockerfile before approving the build.".into();
        }
        Ok(())
    }
    async fn handle(
        &mut self,
        event: Event,
        terminal: &mut DefaultTerminal,
    ) -> Result<Option<bool>> {
        let key = match event {
            Event::Paste(text) => {
                if let Some(input) = &mut self.input {
                    let value = match input {
                        Input::Revision(value)
                        | Input::Reason(value)
                        | Input::Model(value)
                        | Input::Image(value) => value,
                    };
                    value.push_str(&text.replace(['\n', '\r'], " "));
                }
                return Ok(None);
            }
            Event::Key(key) if key.kind == KeyEventKind::Press => key.code,
            Event::Mouse(mouse) => match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    match self
                        .actions
                        .iter()
                        .find(|(area, _)| area.contains((mouse.column, mouse.row).into()))
                    {
                        Some((_, key)) => KeyCode::Char(*key),
                        None => return Ok(None),
                    }
                }
                MouseEventKind::ScrollUp => KeyCode::PageUp,
                MouseEventKind::ScrollDown => KeyCode::PageDown,
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        if self.pending.is_some() {
            if key == KeyCode::Char('d') {
                self.detail = true;
                self.status =
                    "Detail pace. This job continues; the suggestion waits for review. Esc cancels."
                        .into();
                return Ok(None);
            }
            if matches!(
                key,
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('c') | KeyCode::Char('q')
            ) {
                let pending_kind = self
                    .pending
                    .as_ref()
                    .map(|p| p.kind)
                    .unwrap_or(JobKind::Generate);
                if let Some(mut pending) = self.pending.take() {
                    pending.task.abort();
                    let _ = (&mut pending.task).await;
                }
                self.auto = false;
                self.start_requested = false;
                self.failed = Some(pending_kind);
                self.load_step()?;
                if self.step == Step::Sensors {
                    self.failed = if self
                        .sensors
                        .as_ref()
                        .is_some_and(|d| d.proposal.scripts.is_empty())
                    {
                        Some(JobKind::Generate)
                    } else {
                        None
                    };
                }
                if self.step == Step::Assessment {
                    self.failed = Some(JobKind::Generate);
                }
                self.status =
                    "Cancelled. Saved checkpoints are intact; unsaved job drafts were discarded."
                        .into();
                if key == KeyCode::Char('q') {
                    return Ok(Some(false));
                }
            }
            return Ok(None);
        }
        if let Some(confirm) = self.confirm.take() {
            if matches!(
                key,
                KeyCode::Tab | KeyCode::BackTab | KeyCode::Left | KeyCode::Right
            ) {
                self.focus = (self.focus + 1) % 2;
                self.confirm = Some(confirm);
                return Ok(None);
            }
            if key == KeyCode::Enter && self.focus == 1 {
                self.focus = 0;
                return Ok(None);
            }
            if matches!(key, KeyCode::Char('y') | KeyCode::Enter) {
                self.reload()?;
                match confirm {
                    Confirm::SaveFailingGate => {
                        self.save_gate(true).await?;
                    }
                }
            } else if !matches!(key, KeyCode::Esc | KeyCode::Char('n')) {
                self.confirm = Some(confirm);
            }
            return Ok(None);
        }
        if let Some(mut input) = self.input.take() {
            let value = match &mut input {
                Input::Revision(value)
                | Input::Reason(value)
                | Input::Model(value)
                | Input::Image(value) => value,
            };
            match key {
                KeyCode::Esc => return Ok(None),
                KeyCode::Enter => {
                    match input {
                        Input::Revision(text) => self.generate(text)?,
                        Input::Model(text) => self.runtime.model = text.trim().to_owned(),
                        Input::Image(text) => self.runtime.image = text.trim().to_owned(),
                        Input::Reason(text) => {
                            if let Some(draft) = &mut self.assessment {
                                if let Some(choice) = assessment_choice_mut(draft, self.row) {
                                    choice.reason = Some(text);
                                }
                            }
                        }
                    }
                    return Ok(None);
                }
                KeyCode::Backspace => {
                    value.pop();
                }
                KeyCode::Char(ch) => value.push(ch),
                _ => {}
            }
            self.input = Some(input);
            return Ok(None);
        }
        let key = match key {
            KeyCode::Esc if self.runtime_edit => {
                self.runtime_edit = false;
                self.focus = 0;
                return Ok(None);
            }
            KeyCode::Esc if self.expanded => {
                self.expanded = false;
                self.focus = 0;
                return Ok(None);
            }
            KeyCode::Esc => return Ok(Some(false)),
            KeyCode::Char('d') if !self.actions().iter().any(|(key, _)| *key == 'd') => {
                self.detail = !self.detail;
                self.status = if self.detail {
                    "Detail pace. Each suggestion waits for review.".into()
                } else {
                    "Flow pace. Suggestions continue. Smoke, sandbox builds, and failing gates still ask.".into()
                };
                return Ok(None);
            }
            KeyCode::Tab | KeyCode::Right => {
                self.focus = (self.focus + 1) % self.actions().len().max(1);
                return Ok(None);
            }
            KeyCode::BackTab | KeyCode::Left => {
                self.focus =
                    (self.focus + self.actions().len().max(1) - 1) % self.actions().len().max(1);
                return Ok(None);
            }
            KeyCode::Enter => match self.actions().get(self.focus) {
                Some((key, _)) => KeyCode::Char(*key),
                None => return Ok(None),
            },
            key => key,
        };
        if let KeyCode::Char(ch) = key {
            if !self.actions().iter().any(|(key, _)| *key == ch) {
                return Ok(None);
            }
        }
        match key {
            KeyCode::Char('q') => return Ok(Some(false)),
            KeyCode::Char('h') => {
                self.expanded = !self.expanded;
                self.focus = 0;
                self.scroll = 0;
            }
            KeyCode::Char('o') => {
                self.runtime_edit = !self.runtime_edit;
                self.focus = 0;
            }
            KeyCode::Char('A') => self.runtime.cycle_agent(),
            KeyCode::Char('M') => self.input = Some(Input::Model(self.runtime.model.clone())),
            KeyCode::Char('E') => self.runtime.cycle_environment(&self.cfg.repo),
            KeyCode::Char('I') => self.input = Some(Input::Image(self.runtime.image.clone())),
            KeyCode::Char('R') => {
                self.runtime = runtime::Draft::load(&self.cfg)?;
                self.select(Step::Runtime)?;
            }
            KeyCode::Char('S') => {
                self.sensors = None;
                self.select(Step::Sensors)?;
            }
            KeyCode::Char('P') => {
                self.assessment = None;
                self.select(Step::Assessment)?;
            }
            KeyCode::Char('x') => self.retry()?,
            KeyCode::Char('t') => {
                self.cfg.theme = Some(match self.cfg.theme.unwrap_or(ThemeHour::Terminal) {
                    ThemeHour::Terminal => ThemeHour::Yoru,
                    ThemeHour::Yoru => ThemeHour::Hiru,
                    ThemeHour::Hiru => ThemeHour::Terminal,
                });
                self.overrides.theme = self.cfg.theme;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if !self.expanded {
                    self.scroll = self.scroll.saturating_sub(1);
                    return Ok(None);
                }
                self.row = self.row.saturating_sub(1);
                self.scroll = 0;
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if !self.expanded {
                    self.scroll = self.scroll.saturating_add(1);
                    return Ok(None);
                }
                let count = match self.step {
                    Step::Sensors => self
                        .sensors
                        .as_ref()
                        .map_or(0, |draft| draft.proposal.scripts.len()),
                    Step::Assessment => self
                        .assessment
                        .as_ref()
                        .map_or(0, |draft| draft.scope.len()),
                    _ => 0,
                };
                self.row = (self.row + 1).min(count.saturating_sub(1));
                self.scroll = 0;
            }
            KeyCode::PageUp => self.scroll = self.scroll.saturating_sub(10),
            KeyCode::PageDown => self.scroll = self.scroll.saturating_add(10),
            KeyCode::Char('l') => {
                self.reload()?;
                self.sensors = None;
                self.assessment = None;
                self.dockerfile = None;
                self.load_step()?;
                self.status = "Reloaded saved state; unapproved drafts discarded.".into();
                self.auto = true;
                self.failed = None;
                self.error = false;
                self.expanded = false;
                self.focus = 0;
            }
            KeyCode::Char('n') => {
                if self.step == Step::Runtime {
                    self.runtime.save(&self.cfg)?;
                    self.reload()?;
                    self.environment_ready = false;
                    self.sensors = None;
                    self.evidence = None;
                    self.select(Step::Sandbox)?;
                } else {
                    self.next_needed()?;
                }
            }
            KeyCode::Char('r')
                if matches!(self.step, Step::Sensors | Step::Assessment | Step::Sandbox) =>
            {
                self.input = Some(Input::Revision(String::new()))
            }
            KeyCode::Char('e') | KeyCode::Enter if self.step == Step::Runtime => {
                self.settings(terminal, false).await?
            }
            KeyCode::Char('e') if self.step == Step::Sandbox => {
                self.settings(terminal, true).await?
            }
            KeyCode::Char('e') if self.step == Step::Sensors => self.edit(terminal).await?,
            KeyCode::Char('d') if self.step == Step::Sandbox => self.edit(terminal).await?,
            KeyCode::Char('b') if self.step == Step::Sandbox => self.approve_build()?,
            KeyCode::Char('s') if self.step == Step::Sensors => self.smoke()?,
            KeyCode::Char('a') if self.step == Step::Sensors => {
                self.focus = 0;
                self.confirm = Some(Confirm::SaveFailingGate);
            }
            KeyCode::Char('a') if self.step == Step::Assessment => {
                self.reload()?;
                let gap = self.assessment.as_ref().map(|draft| {
                    if flow::proposal_ready(&draft.scope, &draft.choices) {
                        None
                    } else {
                        Some(flow::assessment_gap(&draft.scope, &draft.choices))
                    }
                });
                match gap {
                    None => bail!("no assessment"),
                    Some(Some(gap)) => {
                        self.status = gap;
                        return Ok(None);
                    }
                    Some(None) => {
                        self.assessment
                            .as_ref()
                            .context("no assessment")?
                            .save(&self.cfg)?;
                        self.assessment = None;
                        self.next_needed()?;
                    }
                }
            }
            KeyCode::Char('w') if self.step == Step::Assessment => {
                if let Some(draft) = &mut self.assessment {
                    if let Some(choice) = assessment_choice_mut(draft, self.row) {
                        choice.tier = Some(match choice.tier {
                            None | Some(ModelTier::Ultra) => ModelTier::Low,
                            Some(ModelTier::Low) => ModelTier::Medium,
                            Some(ModelTier::Medium) => ModelTier::High,
                            Some(ModelTier::High) => ModelTier::Ultra,
                        });
                    }
                }
            }
            KeyCode::Char('m') if self.step == Step::Assessment => {
                if let Some(draft) = &mut self.assessment {
                    if let Some(choice) = assessment_choice_mut(draft, self.row) {
                        choice.strategy = Some(if choice.strategy == Some(BuildStrategy::Plain) {
                            BuildStrategy::Swarm
                        } else {
                            BuildStrategy::Plain
                        });
                    }
                }
            }
            KeyCode::Char('e') if self.step == Step::Assessment => {
                let reason = self
                    .assessment
                    .as_ref()
                    .map(|draft| assessment_reason(draft, self.row))
                    .unwrap_or_default();
                self.input = Some(Input::Reason(reason));
            }
            KeyCode::Char('s') if self.step == Step::Ready && self.ready => {
                self.reload()?;
                yokai::gate_review::check(&self.cfg)?;
                yokai::assessment::check(&self.cfg)?;
                if self.ready_evidence.as_ref().is_none()
                    || evidence::Evidence::capture(&self.cfg).await.as_ref()
                        != self.ready_evidence.as_ref()
                {
                    self.ready = false;
                    self.start_requested = true;
                    self.check(false)?;
                    return Ok(None);
                }
                return Ok(Some(true));
            }
            _ => {}
        }
        Ok(None)
    }
    /// Tall chrome keeps a short token while an assessment is incomplete. The
    /// status row has the full gap sentence, so the pace hint and Esc stay visible.
    /// Enter accepts only a suggestion that can actually be recorded.
    fn accept_chrome(&self) -> &'static str {
        if self.step == Step::Assessment
            && self
                .assessment
                .as_ref()
                .is_some_and(|draft| !flow::proposal_ready(&draft.scope, &draft.choices))
        {
            return "incomplete";
        }
        "Enter accepts"
    }
    fn full_details(&self, theme: &yokai::tui::Theme) -> Vec<Line<'static>> {
        let mut text = vec![];
        match self.step {
            Step::Runtime => {
                text.push(
                    "Choose the agents, model tiers, permissions and execution limits.".into(),
                );
                text.push("Approve the settings screen to save this checkpoint.".into());
                text.push("".into());
                for tier in [
                    ModelTier::Low,
                    ModelTier::Medium,
                    ModelTier::High,
                    ModelTier::Ultra,
                ] {
                    if let Some(candidate) =
                        self.cfg.preferred_candidate(config::RoleKind::Plan, tier)
                    {
                        text.push(
                            format!(
                                "{}  {}",
                                tier.as_str(),
                                crate::init::format_candidate(candidate)
                            )
                            .into(),
                        );
                    }
                }
            }
            Step::Sandbox => {
                text.push(
                    format!(
                        "Selected: {}",
                        if self.cfg.sandbox.enabled {
                            format!(
                                "{:?} · {}",
                                self.cfg.sandbox.backend,
                                self.cfg.sandbox.resolved_image()
                            )
                        } else {
                            "host".into()
                        }
                    )
                    .into(),
                );
                text.push(
                    "Review the repo Dockerfile, then explicitly Build / rebuild if needed.".into(),
                );
                text.push("Build replaces the named sandbox; repository files and approved settings remain.".into());
                text.push(
                    "Environment changes require fresh sensor smoke checks, without regeneration."
                        .into(),
                );
                text.push("".into());
                let dockerfile = self.dockerfile.as_ref().map(|(_, edited)| edited.clone()).or_else(|| std::fs::read_to_string(self.cfg.sandbox_dockerfile()).ok()).unwrap_or_else(|| "No Dockerfile yet. Open Environment settings to scaffold one if sandbox is selected.".into());
                text.extend(dockerfile.lines().map(|line| Line::from(line.to_owned())));
            }
            Step::Sensors => {
                if let Some(draft) = &self.sensors {
                    text.push(draft.proposal.rationale.clone().into());
                    text.extend(draft.bar.lines().map(|line| Line::from(line.to_owned())));
                    for gap in &draft.proposal.gaps {
                        text.push(Line::styled(
                            format!("Missing check: {gap}"),
                            Style::default().fg(theme.fail),
                        ));
                    }
                    for item in &draft.proposal.exclusions {
                        text.push(format!("Outside executable gate: {item}").into());
                    }
                    for (name, reason) in &draft.proposal.removals {
                        text.push(Line::styled(
                            format!("REMOVE {name}: {reason}"),
                            Style::default().fg(theme.fail),
                        ));
                    }
                    text.push("".into());
                    for (i, (name, script)) in draft.proposal.scripts.iter().enumerate() {
                        let action = if !draft.original.contains_key(name) {
                            "ADD"
                        } else if draft.original.get(name) == Some(&script.content) {
                            "KEEP"
                        } else {
                            "REPLACE"
                        };
                        text.push(Line::styled(
                            format!("{} {action} {name}", if i == self.row { "▶" } else { " " }),
                            Style::default().fg(if i == self.row {
                                theme.turn
                            } else {
                                theme.mute
                            }),
                        ));
                    }
                    if let Some((name, script)) = draft.proposal.scripts.iter().nth(self.row) {
                        text.push(format!("Source: {}", script.source).into());
                        text.push(format!("Coverage: {}", script.covers).into());
                        text.push(
                            format!("Prerequisites: {}", script.prerequisites.join(", ")).into(),
                        );
                        let old = draft.original.get(name).map(String::as_str).unwrap_or("");
                        let diff = if old == script.content {
                            script
                                .content
                                .lines()
                                .map(|line| format!(" {line}\n"))
                                .collect::<String>()
                        } else {
                            format!(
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
                            )
                        };
                        text.extend(yokai::highlight::highlight_diff(
                            name,
                            &diff,
                            &yokai::tui::highlight_palette(theme),
                        ));
                    }
                    if let Some(smoke) = &draft.smoke {
                        text.push("".into());
                        for result in &smoke.results {
                            text.push(Line::styled(
                                format!(
                                    "{} {} · exit {:?}{}",
                                    if result.passed { "PASS" } else { "FAIL" },
                                    result.name,
                                    result.code,
                                    if crate::sensor_setup::script_defect(result) {
                                        " · script/environment defect: repair before saving"
                                    } else {
                                        ""
                                    }
                                ),
                                Style::default().fg(if result.passed {
                                    theme.pass
                                } else {
                                    theme.fail
                                }),
                            ));
                        }
                    }
                }
            }
            Step::Assessment => {
                if let Some(draft) = &self.assessment {
                    text.push("Select a phase to edit its choices.".into());
                    text.push("Plain by default. Swarm needs independently mergeable work.".into());
                    if !self.cfg.swarm.enabled || self.cfg.token_savings {
                        text.push("Swarm currently executes as plain: enable swarm and disable token savings in Runtime.".into());
                    }
                    for (i, id) in draft.scope.keys().enumerate() {
                        let choice = draft.choices.get(id);
                        text.push(Line::styled(
                            format!(
                                "{} {id:<8} {:<8} {:<6} {}",
                                if i == self.row { "▶" } else { " " },
                                choice
                                    .and_then(|choice| choice.tier)
                                    .map_or("missing", |tier| tier.as_str()),
                                choice
                                    .and_then(|choice| choice.strategy)
                                    .map_or("missing", |mode| mode.tag()),
                                choice
                                    .and_then(|choice| choice.reason.as_deref())
                                    .unwrap_or("reason needed")
                            ),
                            Style::default().fg(if i == self.row {
                                theme.turn
                            } else {
                                theme.agent
                            }),
                        ));
                    }
                    if let Some(body) = draft.scope.keys().nth(self.row).map(|id| &draft.scope[id])
                    {
                        text.push("".into());
                        text.extend(body.lines().map(|line| Line::from(line.to_owned())));
                    }
                }
            }
            Step::Ready => {
                for (label, result) in [
                    (
                        "Sensor review",
                        yokai::gate_review::check(&self.cfg).map_err(|e| e.to_string()),
                    ),
                    (
                        "Phase mapping",
                        yokai::assessment::check(&self.cfg).map_err(|e| e.to_string()),
                    ),
                ] {
                    text.push(match result {
                        Ok(()) => {
                            Line::styled(format!("✓ {label}"), Style::default().fg(theme.pass))
                        }
                        Err(reason) => Line::styled(
                            format!("! {label}: {reason}"),
                            Style::default().fg(theme.fail),
                        ),
                    });
                }
                text.push("".into());
                text.push(
                    if self.ready {
                        if self.detail || self.menu {
                            "✓ Readiness passed. Start the run or save and exit."
                        } else {
                            "✓ Readiness passed. Starting the run."
                        }
                    } else {
                        "Checking tools, project inputs and the executable gate…"
                    }
                    .into(),
                );
                text.push("A genuine failing check stays intact and blocks readiness.".into());
                text.push("Approving preparation does not authorize human-gated phases.".into());
            }
        }
        text
    }
    /// How many footer rows the live actions need. Compact screens stay on one
    /// row until the measured buttons overflow, then they take another.
    fn action_rows(&self, width: u16) -> u16 {
        let width = width.max(1);
        let mut x = 0u16;
        let mut rows = 1u16;
        for (_, label) in self.actions() {
            let cells = action_cells(label);
            if x > 0 && x.saturating_add(cells) > width {
                rows = rows.saturating_add(1);
                x = 0;
            }
            x = x.saturating_add(cells);
        }
        rows
    }
    fn draw(&mut self, frame: &mut Frame) {
        let theme = yokai::tui::preparation_theme(self.cfg.theme.unwrap_or(ThemeHour::Terminal));
        let style = Style::default().fg(theme.agent).bg(theme.bg);
        frame.render_widget(Block::default().style(style), frame.area());
        let compact = frame.area().height < 36;
        let action_rows = if compact {
            self.action_rows(frame.area().width)
        } else {
            4
        };
        let [header, body, status, footer] = Layout::vertical(if compact {
            [
                Constraint::Length(1),
                Constraint::Min(1),
                Constraint::Length(1),
                Constraint::Length(action_rows),
            ]
        } else {
            [
                Constraint::Length(4),
                Constraint::Min(5),
                Constraint::Length(3),
                Constraint::Length(4),
            ]
        })
        .areas(frame.area());
        let candidate = self
            .cfg
            .preferred_candidate(config::RoleKind::Plan, ModelTier::Medium)
            .map(crate::init::format_candidate)
            .unwrap_or_else(|| "No candidate configured".into());
        let [role_row, rest] =
            Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(header);
        let [driver, method] =
            Layout::horizontal([Constraint::Percentage(55), Constraint::Percentage(45)])
                .areas(role_row);
        let pace = if self.detail { "detail" } else { "flow" };
        frame.render_widget(
            Paragraph::new(Line::styled(
                format!(" yokai driver · {pace}"),
                Style::default().fg(theme.turn).add_modifier(Modifier::BOLD),
            )),
            driver,
        );
        let method_label = if compact {
            " Esc · junji method"
        } else {
            " junji method"
        };
        frame.render_widget(
            Paragraph::new(Line::styled(
                method_label,
                Style::default()
                    .fg(theme.agent)
                    .add_modifier(Modifier::BOLD),
            )),
            method,
        );
        if !compact {
            let pace_hint = if self.actions().iter().any(|(key, _)| *key == 'd') {
                "Esc exits"
            } else {
                "d detail · Esc exits"
            };
            frame.render_widget(
                Paragraph::new(vec![
                    Line::from(format!(" Agent: {candidate}")),
                    Line::styled(
                        format!(" {}", self.cfg.repo.display()),
                        Style::default().fg(theme.mute),
                    ),
                    Line::styled(
                        format!(
                            " {} / 5 · {} · {} · {pace_hint}",
                            STEPS.iter().position(|s| *s == self.step).unwrap_or(0) + 1,
                            self.step.label(),
                            self.accept_chrome()
                        ),
                        Style::default().fg(theme.mute),
                    ),
                ]),
                rest,
            );
        }
        let content = body;
        let [details, logs] =
            if self.logs.is_empty() || (self.pending.is_none() && !self.expanded && !self.error) {
                [content, Rect::default()]
            } else {
                Layout::vertical([Constraint::Percentage(65), Constraint::Percentage(35)])
                    .areas(content)
            };
        frame.render_widget(
            Paragraph::new(self.review_text(&theme))
                .block(
                    Block::bordered()
                        .title(format!(" {} ", self.step.label()))
                        .border_style(Style::default().fg(theme.border)),
                )
                .wrap(Wrap { trim: false })
                .scroll((self.scroll, 0)),
            details,
        );
        if logs.height > 0 {
            let lines = self.logs.lines().count();
            frame.render_widget(
                Paragraph::new(self.logs.as_str())
                    .block(
                        Block::bordered()
                            .title(" Live output ")
                            .border_style(Style::default().fg(theme.border)),
                    )
                    .scroll((
                        lines
                            .saturating_sub(logs.height.saturating_sub(2) as usize)
                            .min(u16::MAX as usize) as u16,
                        0,
                    )),
                logs,
            );
        }
        frame.render_widget(
            Paragraph::new(self.status.as_str())
                .style(Style::default().fg(if self.error { theme.fail } else { theme.mute }))
                .wrap(Wrap { trim: false }),
            status,
        );
        self.actions.clear();
        let mut x = footer.x;
        let mut y = footer.y;
        for (index, (key, label)) in self.actions().into_iter().enumerate() {
            let text = format!(" {} {label}  ", if index == self.focus { "▶" } else { " " });
            let width = action_cells(label);
            if x + width > footer.right() {
                x = footer.x;
                y += 1;
            }
            let area = Rect::new(x, y, width.min(footer.width), 1).intersection(footer);
            frame.render_widget(
                Paragraph::new(text).style(if index == self.focus {
                    Style::default()
                        .fg(theme.turn)
                        .bg(theme.select)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(theme.mute)
                }),
                area,
            );
            self.actions.push((area, key));
            x += width;
        }
        if let Some(confirm) = self.confirm {
            let message = match confirm {
                Confirm::SaveFailingGate => "Some checks failed. Confirm they are genuine product failures and the intended commands execute correctly. Approve the complete gate while keeping those failures intact? Script or environment defects cannot be approved.",

            };
            popup(
                frame,
                &theme,
                " Review and confirm ",
                &format!("{message}\n\nEnter selects · Tab moves · Esc returns"),
            );
        }
        if let Some(input) = &self.input {
            let (title, value) = match input {
                Input::Revision(value) => (" Request agent revision ", value),
                Input::Reason(value) => (" Phase reason ", value),
                Input::Model(value) => (" Model ID (empty uses agent default) ", value),
                Input::Image(value) => (" Sandbox image ", value),
            };
            popup(
                frame,
                &theme,
                title,
                &format!("{value}▏\n\nEnter submits · Esc cancels"),
            );
        }
    }
}

/// Insert a choice for a scope row that the suggestion dropped, then edit it in place.
fn assessment_choice_mut(
    draft: &mut assessment::Draft,
    row: usize,
) -> Option<&mut yokai::config::PhaseOverride> {
    let id = draft.scope.keys().nth(row)?.clone();
    Some(draft.choices.entry(id).or_default())
}

fn assessment_reason(draft: &assessment::Draft, row: usize) -> String {
    draft
        .scope
        .keys()
        .nth(row)
        .and_then(|id| draft.choices.get(id))
        .and_then(|choice| choice.reason.clone())
        .unwrap_or_default()
}

/// `" {} {label}  "` — the focus mark is one cell either way.
fn action_cells(label: &str) -> u16 {
    let label_cells = u16::try_from(label.chars().count()).unwrap_or(u16::MAX);
    label_cells.saturating_add(5)
}

fn popup(frame: &mut Frame, theme: &yokai::tui::Theme, title: &str, text: &str) {
    let area = frame.area();
    let width = area.width.saturating_sub(4).min(80);
    let height = area.height.saturating_sub(2).min(12);
    let rect = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(text)
            .block(
                Block::bordered()
                    .title(title)
                    .border_style(Style::default().fg(theme.turn)),
            )
            .style(Style::default().fg(theme.agent).bg(theme.bg))
            .wrap(Wrap { trim: false }),
        rect,
    );
}

fn child_args(cfg: &RunConfig, host: bool, operation: &str) -> Vec<String> {
    let mut args = vec![
        "--repo".into(),
        cfg.repo.display().to_string(),
        "--working-folder".into(),
        cfg.working_folder.display().to_string(),
        "--preparation-job".into(),
        operation.into(),
    ];
    if host {
        args.push("--host".into());
    }
    if let Some(pin) = &cfg.pin {
        args.extend(["--agent".into(), pin.agent.clone()]);
        if let Some(model) = &pin.model {
            args.extend(["--model".into(), model.clone()]);
        }
        if let Some(effort) = &pin.effort {
            args.extend(["--effort".into(), effort.clone()]);
        }
    }
    args.push(
        if cfg.token_savings {
            "--token-savings"
        } else {
            "--no-token-savings"
        }
        .into(),
    );
    args
}

/// Private captured-child entry. It never opens a terminal UI or records approval.
async fn child(
    cfg: &RunConfig,
    operation: &str,
    directory: Option<&Path>,
    lease: Option<&Path>,
) -> Result<()> {
    if cfg.sandbox.enabled && !yokai::sandbox::is_inner() {
        let mut args = child_args(cfg, false, operation);
        if let Some(directory) = directory {
            args.extend(["--smoke-sensors".into(), directory.display().to_string()]);
        }
        if let Some(lease) = lease {
            args.extend(["--preparation-lease".into(), lease.display().to_string()]);
        }
        args.insert(0, "yokai".into());
        return yokai::sandbox::launch(cfg, &args);
    }
    match operation {
        "smoke" => {
            crate::sensor_setup::smoke_inner(
                cfg,
                directory.context("missing temporary sensor directory")?,
            )
            .await
        }
        "readiness" => {
            let failures = yokai::preflight::fail_fast(cfg).await;
            for check in &failures {
                eprintln!("FAIL {}: {}", check.label, check.detail);
            }
            if !failures.is_empty() {
                bail!("readiness prerequisites failed");
            }
            let results = smoke_inner(cfg, &cfg.sensors_dir()).await?;
            if results.iter().any(|result| !result.passed) {
                bail!("verification failed; sensors kept intact");
            }
            println!("Readiness passed");
            Ok(())
        }
        "environment" => {
            let checks = yokai::preflight::structural(cfg).await;
            let mut failed = false;
            for check in checks.into_iter().filter(|check| {
                !matches!(
                    check.label.as_str(),
                    "gate review" | "sensors" | "phase assessment"
                )
            }) {
                println!(
                    "{} {}: {}",
                    if check.level == yokai::preflight::Level::Fail {
                        "FAIL"
                    } else {
                        "OK"
                    },
                    check.label,
                    check.detail
                );
                failed |= check.level == yokai::preflight::Level::Fail;
            }
            if failed {
                bail!("environment is not ready");
            }
            Ok(())
        }
        _ => bail!("unknown internal preparation operation"),
    }
}

fn invalidate_environment(cfg: &RunConfig) -> Result<()> {
    let path = yokai::gate_review::path(cfg);
    if let Some(mut value) = yokai::settings::read(&path)? {
        if let Some(mapping) = value
            .get_mut("gate_review")
            .and_then(|v| v.as_mapping_mut())
        {
            mapping.remove(serde_yaml::Value::from("environment_sha256"));
            yokai::settings::write(&path, &value)?;
        }
    }
    Ok(())
}

/// Stream smoke output in the captured sandbox process. Removing the shared staging
/// folder cancels a detached remote check as well as the host launcher.
pub(crate) async fn smoke_inner(
    cfg: &RunConfig,
    directory: &Path,
) -> Result<Vec<crate::sensor_setup::SmokeResult>> {
    let (tx, mut rx) = unbounded_channel();
    let work = sensors::smoke_host(cfg, directory, &tx);
    tokio::pin!(work);
    let mut tick = tokio::time::interval(Duration::from_millis(200));
    loop {
        tokio::select! {
            result = &mut work => {
                while let Ok(chunk) = rx.try_recv() { print!("{chunk}"); }
                return result;
            }
            Some(chunk) = rx.recv() => { use std::io::Write; print!("{chunk}"); std::io::stdout().flush()?; }
            _ = tick.tick() => if !directory.try_exists()? { bail!("smoke cancelled by host; temporary scripts removed"); }
        }
    }
}

/// A shared-folder lease lets the inner async job notice host cancellation even
/// when a sandbox transport disconnect does not terminate its remote process.
pub(crate) async fn child_with_lease(
    cfg: &RunConfig,
    operation: &str,
    directory: Option<&Path>,
    lease: Option<&Path>,
) -> Result<()> {
    let work = child(cfg, operation, directory, lease);
    tokio::pin!(work);
    let mut tick = tokio::time::interval(Duration::from_millis(200));
    loop {
        tokio::select! {
            result = &mut work => return result,
            _ = tick.tick(), if lease.is_some() => {
                if let Some(lease) = lease { if !lease.try_exists()? { bail!("preparation cancelled by host"); } }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn fixture() -> (tempfile::TempDir, Overrides) {
        let dir = tempfile::tempdir().unwrap();
        let working_folder = dir.path().join(".koi/run");
        std::fs::create_dir_all(&working_folder).unwrap();
        std::fs::create_dir_all(dir.path().join(".koi/sensors")).unwrap();
        std::fs::write(
            working_folder.join("CONTEXT.md"),
            "## Verification bar\nbash check.sh\n",
        )
        .unwrap();
        std::fs::write(working_folder.join("BACKLOG.md"), "### [todo] P2 - Build interface\nAccessibility and state.\n### [todo] P3 - Apply design\nVisual contract.\n").unwrap();
        std::fs::write(
            dir.path().join(".koi/yokai.yml"),
            "agent: unavailable\nsandbox: {enabled: false}\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join(".koi/sensors/10-check.sh"),
            "bash check.sh\n",
        )
        .unwrap();
        std::fs::write(working_folder.join("yokai.yml"), "phases:\n  P2: {tier: high, strategy: plain, reason: Shared state and accessibility}\n  P3: {tier: high, strategy: plain, reason: Cross-cutting visual contract}\n").unwrap();
        let overrides = Overrides {
            repo: dir.path().into(),
            working_folder,
            token_savings: None,
            agent: None,
            model: None,
            effort: None,
            permission: None,
            max_iters: None,
            allow_gated: false,
            run_once: false,
            max_cost: None,
            max_tokens: None,
            theme: None,
        };
        (dir, overrides)
    }
    fn render(wizard: &mut Wizard, width: u16, height: u16) -> String {
        let backend = ratatui::backend::TestBackend::new(width, height);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|frame| wizard.draw(frame)).unwrap();
        terminal
            .backend()
            .buffer()
            .content
            .chunks(width as usize)
            .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }
    #[test]
    fn existing_sensors_open_without_generation_or_writing_and_rows_use_yaml_tiers() {
        let (_dir, overrides) = fixture();
        let original = std::fs::read(overrides.working_folder.join("yokai.yml")).unwrap();
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        assert_eq!(wizard.step, Step::Sensors);
        assert!(wizard.pending.is_none());
        let screen = render(&mut wizard, 120, 38);
        assert!(screen.contains("Agent: unavailable"));
        assert!(screen.contains("10-check.sh"));
        assert!(screen.contains("Approve and test"));
        wizard.select(Step::Assessment).unwrap();
        let screen = render(&mut wizard, 120, 38);
        assert!(
            screen.contains("P2        high") && screen.contains("P3        high"),
            "{screen}"
        );
        assert_eq!(
            std::fs::read(overrides.working_folder.join("yokai.yml")).unwrap(),
            original
        );
    }
    #[test]
    fn approved_skill_metadata_skips_preparation_and_all_themes_render_at_small_sizes() {
        let (_dir, overrides) = fixture();
        let cfg = resolve(&overrides, false).unwrap();
        yokai::gate_review::record(&cfg, &yokai::gate_review::capture(&cfg).unwrap()).unwrap();
        assert!(!needed(&cfg));
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        assert_eq!(wizard.step, Step::Ready);
        for theme in [ThemeHour::Terminal, ThemeHour::Yoru, ThemeHour::Hiru] {
            wizard.cfg.theme = Some(theme);
            assert!(render(&mut wizard, 80, 24).contains("Readiness"));
            render(&mut wizard, 32, 12);
        }
    }
    #[test]
    fn unreviewed_gate_never_exposes_start_and_rebuild_invalidates_approval_first() {
        let (_dir, overrides) = fixture();
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.select(Step::Ready).unwrap();
        assert!(!wizard
            .actions()
            .iter()
            .any(|(_, label)| *label == "Start run"));
        yokai::gate_review::record(
            &wizard.cfg,
            &yokai::gate_review::capture(&wizard.cfg).unwrap(),
        )
        .unwrap();
        invalidate_environment(&wizard.cfg).unwrap();
        assert!(yokai::gate_review::check(&wizard.cfg).is_err());
        assert!(yokai::gate_review::check_folder(&wizard.cfg.working_folder).is_ok());
    }

    #[test]
    fn idle_preparation_parks_and_the_header_names_both_roles() {
        assert_eq!(input_wait(false), Duration::from_secs(60));
        assert_eq!(input_wait(true), Duration::from_millis(80));
        assert!(
            !redraws_after_wait(0),
            "an idle timeout must not draw another frame"
        );
        assert!(
            redraws_after_wait(1),
            "a delivered event, including a no-op key, is what draws again"
        );
        let (_dir, overrides) = fixture();
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        let screen = render(&mut wizard, 100, 30);
        assert!(screen.contains("yokai driver"), "{screen}");
        assert!(screen.contains("junji method"), "{screen}");
        assert!(screen.contains("flow"), "{screen}");
        render(&mut wizard, 40, 12);
        let ordinary = render(&mut wizard, 80, 24);
        assert!(
            ordinary.contains(wizard.step.label()),
            "80x24 keeps the step title\n{ordinary}"
        );
        assert!(
            ordinary.contains(wizard.actions()[wizard.focus].1),
            "80x24 keeps the focused action\n{ordinary}"
        );
        assert!(ordinary.contains("Esc"), "80x24 keeps Esc\n{ordinary}");
    }

    #[test]
    fn assessment_details_keep_the_last_action_at_ordinary_width() {
        let (_dir, overrides) = fixture();
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.select(Step::Assessment).unwrap();
        wizard.expanded = true;
        let last = wizard
            .actions()
            .last()
            .map(|(_, label)| *label)
            .expect("details actions");
        let screen = render(&mut wizard, 80, 24);
        assert!(
            screen.contains(last),
            "80x24 must show the last details action {last}\n{screen}"
        );
    }

    #[tokio::test]
    async fn sandbox_details_d_edits_the_dockerfile_from_the_key_and_the_click() {
        let (dir, overrides) = fixture();
        let script = dir.path().join("mark-editor.sh");
        std::fs::write(&script, "#!/bin/sh\nprintf 'FROM reviewed\\n' > \"$1\"\n").unwrap();
        std::fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.editor_program = Some(script.display().to_string());
        wizard.select(Step::Sandbox).unwrap();
        wizard.expanded = true;
        wizard.dockerfile = Some(("FROM base\n".into(), "FROM base\n".into()));
        wizard.detail = false;
        render(&mut wizard, 120, 32);
        let hit = wizard
            .actions
            .iter()
            .find(|(_, key)| *key == 'd')
            .copied()
            .expect("Edit Dockerfile hit rect");
        assert!(hit.0.width > 0, "the edit control must be on screen");
        let backend = ratatui::backend::CrosstermBackend::new(std::io::stdout());
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        use ratatui::crossterm::event::{KeyEvent, KeyModifiers, MouseEvent};
        wizard
            .handle(
                Event::Key(KeyEvent::new(KeyCode::Char('d'), KeyModifiers::empty())),
                &mut terminal,
            )
            .await
            .unwrap();
        assert!(
            !wizard.detail,
            "d edits the Dockerfile and does not switch pace"
        );
        assert_eq!(
            wizard.dockerfile.as_ref().map(|(_, body)| body.as_str()),
            Some("FROM reviewed\n")
        );
        wizard.dockerfile = Some(("FROM base\n".into(), "FROM base\n".into()));
        render(&mut wizard, 120, 32);
        let hit = wizard
            .actions
            .iter()
            .find(|(_, key)| *key == 'd')
            .copied()
            .expect("Edit Dockerfile hit rect");
        wizard
            .handle(
                Event::Mouse(MouseEvent {
                    kind: MouseEventKind::Down(MouseButton::Left),
                    column: hit.0.x,
                    row: hit.0.y,
                    modifiers: KeyModifiers::empty(),
                }),
                &mut terminal,
            )
            .await
            .unwrap();
        assert!(
            !wizard.detail,
            "clicking Edit Dockerfile does not switch pace"
        );
        assert_eq!(
            wizard.dockerfile.as_ref().map(|(_, body)| body.as_str()),
            Some("FROM reviewed\n")
        );
    }
}
