//! One resumable preparation surface. Approved checkpoints live on disk; drafts do not.
mod assessment;
mod jobs;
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
    Smoke,
    SaveGate,
    SaveFailingGate,
    SaveAssessment,
    Build,
}
enum Input {
    Revision(String),
    Reason(String),
}
enum JobResult {
    Sensors(Box<sensors::Draft>, Result<()>),
    Assessment(assessment::Draft, Result<()>),
    Environment(Result<()>),
    Ready(Result<()>),
}
struct Pending {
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
    environment_ready: bool,
    actions: Vec<(Rect, char)>,
    sidebar: Vec<(Rect, Step)>,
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

pub(crate) async fn run(overrides: &Overrides, host: bool, menu: bool) -> Result<bool> {
    let mut wizard = Wizard::new(overrides, host, menu)?;
    let mut terminal = ratatui::init();
    let result = async {
        execute!(std::io::stdout(), EnableMouseCapture, EnableBracketedPaste)?;
        'wizard: loop {
            wizard.poll_job().await;
            terminal.draw(|frame| wizard.draw(frame))?;
            while event::poll(Duration::ZERO)? {
                let event = event::read()?;
                match wizard.handle(event, &mut terminal).await {
                    Ok(Some(start)) => break 'wizard Ok(start),
                    Ok(None) => {}
                    Err(error) => {
                        wizard.status = format!("{error:#}");
                        wizard.error = true;
                    }
                }
            }
            tokio::time::sleep(Duration::from_millis(40)).await;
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
            status: "Only approved steps are saved. Esc exits; unapproved proposals are discarded."
                .into(),
            error: false,
            pending: None,
            confirm: None,
            input: None,
            ready: false,
            environment_ready,
            actions: vec![],
            sidebar: vec![],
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
        self.load_step()
    }
    fn next_needed(&mut self) -> Result<()> {
        self.reload()?;
        let next = if !self.environment_ready && self.cfg.sandbox.enabled {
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
    fn start(&mut self, make: impl FnOnce(jobs::Logs) -> JoinHandle<JobResult>) {
        let (tx, rx) = unbounded_channel();
        self.logs.clear();
        self.scroll = 0;
        self.error = false;
        self.status = "Working · logs below · [c] Cancel".into();
        self.pending = Some(Pending {
            task: make(tx),
            logs: rx,
        });
    }
    async fn poll_job(&mut self) {
        let Some(pending) = &mut self.pending else {
            return;
        };
        while let Ok(chunk) = pending.logs.try_recv() {
            self.logs.push_str(&chunk);
            if self.logs.len() > 128 * 1024 {
                let mut at = self.logs.len() - 128 * 1024;
                while !self.logs.is_char_boundary(at) {
                    at += 1;
                }
                self.logs.drain(..at);
            }
        }
        if !pending.task.is_finished() {
            return;
        }
        let Some(mut pending) = self.pending.take() else {
            return;
        };
        let outcome = match (&mut pending.task).await {
            Ok(JobResult::Sensors(draft, result)) => {
                self.sensors = Some(*draft);
                result
            }
            Ok(JobResult::Assessment(draft, result)) => {
                self.assessment = Some(draft);
                result
            }
            Ok(JobResult::Environment(result)) => {
                self.environment_ready = result.is_ok();
                result
            }
            Ok(JobResult::Ready(result)) => {
                self.ready = result.is_ok();
                result
            }
            Err(error) => Err(error.into()),
        };
        while let Ok(chunk) = pending.logs.try_recv() {
            self.logs.push_str(&chunk);
        }
        match outcome {
            Ok(()) => {
                self.status = "Finished. Review the result before approval.".into();
                self.error = false;
            }
            Err(error) => {
                self.status =
                    format!("{error:#} · Retry, Request revision, Edit or Fix environment.");
                self.error = true;
            }
        }
    }
    fn generate(&mut self, feedback: String) -> Result<()> {
        self.reload()?;
        let cfg = self.cfg.clone();
        match self.step {
            Step::Sensors => {
                let draft = self.sensors.take().context("no sensor draft")?;
                self.start(move |logs| {
                    tokio::spawn(async move {
                        let mut draft = draft;
                        draft.smoke = None;
                        let result = draft
                            .generate(&cfg, &NativeAcpConnector, &feedback, &logs)
                            .await;
                        let result = result.map(|proposal| draft.proposal = proposal);
                        JobResult::Sensors(Box::new(draft), result)
                    })
                });
            }
            Step::Assessment => {
                let draft = self.assessment.take().context("no assessment draft")?;
                self.start(move |logs| {
                    tokio::spawn(async move {
                        let mut draft = draft;
                        let result = draft
                            .generate(&cfg, &NativeAcpConnector, &feedback, &logs)
                            .await;
                        let result = result.and_then(|choices| {
                            if choices.keys().ne(draft.scope.keys()) {
                                bail!("proposal must cover exactly the unfinished phase IDs");
                            }
                            draft.choices = choices;
                            Ok(())
                        });
                        JobResult::Assessment(draft, result)
                    })
                });
            }
            _ => {}
        }
        Ok(())
    }
    fn smoke(&mut self) -> Result<()> {
        self.reload()?;
        let cfg = self.cfg.clone();
        let draft = self.sensors.take().context("no sensor draft")?;
        self.start(move |logs| {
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
    fn check(&mut self, environment: bool) -> Result<()> {
        self.reload()?;
        let cfg = self.cfg.clone();
        let host = self.host;
        self.start(move |logs| {
            tokio::spawn(async move {
                let result = async {
                    let mut args = child_args(
                        &cfg,
                        host,
                        if environment {
                            "environment"
                        } else {
                            "readiness"
                        },
                    );
                    let lease = tempfile::Builder::new()
                        .prefix(".yokai-preparation-job-")
                        .tempdir_in(&cfg.working_folder)?;
                    args.extend([
                        "--preparation-lease".into(),
                        lease.path().display().to_string(),
                    ]);
                    let (code, _) =
                        jobs::command(&std::env::current_exe()?, &args, &cfg.repo, None, &logs)
                            .await?;
                    if code != Some(0) {
                        bail!(
                            "{} checks failed; inspect the logs and fix the reported issue",
                            if environment {
                                "environment"
                            } else {
                                "readiness"
                            }
                        );
                    }
                    Ok(())
                }
                .await;
                if environment {
                    JobResult::Environment(result)
                } else {
                    JobResult::Ready(result)
                }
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
        self.start(move |logs| tokio::spawn(async move {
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
                std::fs::read_to_string(
                    self.cfg
                        .project_home()
                        .join(config::SANDBOX_DOCKERFILE_NAME),
                )
                .context("Open Environment settings first to scaffold the repository Dockerfile")?,
            ),
            _ => return Ok(()),
        };
        let directory = tempfile::tempdir_in(&self.cfg.working_folder)?;
        let file = directory.path().join(&filename);
        std::fs::write(&file, &text)?;
        let editor = std::env::var("VISUAL")
            .or_else(|_| std::env::var("EDITOR"))
            .ok()
            .filter(|editor| !editor.trim().is_empty())
            .unwrap_or_else(|| "vi".into());
        let _ = execute!(
            std::io::stdout(),
            DisableMouseCapture,
            DisableBracketedPaste
        );
        ratatui::restore();
        let result = tokio::process::Command::new("sh")
            .args(["-c", &format!("exec {editor} \"$1\""), "yokai-editor"])
            .arg(&file)
            .status()
            .await;
        *terminal = ratatui::init();
        execute!(std::io::stdout(), EnableMouseCapture, EnableBracketedPaste)?;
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
            self.dockerfile = Some((text, edited));
            self.status =
                "Review the edited Dockerfile below. [a] Approve and save, [l] discard/reload."
                    .into();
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
                        Input::Revision(value) | Input::Reason(value) => value,
                    };
                    value.push_str(&text.replace(['\n', '\r'], " "));
                }
                return Ok(None);
            }
            Event::Key(key) if key.kind == KeyEventKind::Press => key.code,
            Event::Mouse(mouse) => match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    if self.pending.is_none() && self.confirm.is_none() && self.input.is_none() {
                        if let Some((_, step)) = self
                            .sidebar
                            .iter()
                            .find(|(area, _)| area.contains((mouse.column, mouse.row).into()))
                        {
                            let step = *step;
                            self.select(step)?;
                            return Ok(None);
                        }
                    }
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
            if matches!(key, KeyCode::Esc | KeyCode::Char('c') | KeyCode::Char('q')) {
                if let Some(mut pending) = self.pending.take() {
                    pending.task.abort();
                    let _ = (&mut pending.task).await;
                }
                self.load_step()?;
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
            if matches!(key, KeyCode::Char('y') | KeyCode::Enter) {
                self.reload()?;
                match confirm {
                    Confirm::Smoke => self.smoke()?,
                    Confirm::SaveGate | Confirm::SaveFailingGate => {
                        self.sensors
                            .as_ref()
                            .context("no draft")?
                            .save(&self.cfg, matches!(confirm, Confirm::SaveFailingGate))?;
                        self.sensors = None;
                        self.environment_ready = true;
                        self.status = "Reviewed gate saved as a complete set.".into();
                        self.next_needed()?;
                    }
                    Confirm::SaveAssessment => {
                        self.assessment
                            .as_ref()
                            .context("no draft")?
                            .save(&self.cfg)?;
                        self.assessment = None;
                        self.status = "Phase choices saved.".into();
                        self.next_needed()?;
                    }
                    Confirm::Build => {
                        if self.build_review.as_deref()
                            != Some(
                                yokai::gate_review::environment_fingerprint(&self.cfg)?.as_str(),
                            )
                        {
                            bail!("environment changed during build review; inspect it again before rebuilding");
                        }
                        self.build()?;
                    }
                }
            } else if !matches!(key, KeyCode::Esc | KeyCode::Char('n')) {
                self.confirm = Some(confirm);
            }
            return Ok(None);
        }
        if let Some(mut input) = self.input.take() {
            let value = match &mut input {
                Input::Revision(value) | Input::Reason(value) => value,
            };
            match key {
                KeyCode::Esc => return Ok(None),
                KeyCode::Enter => {
                    match input {
                        Input::Revision(text) => self.generate(text)?,
                        Input::Reason(text) => {
                            if let Some(draft) = &mut self.assessment {
                                if let Some((_, choice)) = draft.choices.iter_mut().nth(self.row) {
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
        match key {
            KeyCode::Char('q') | KeyCode::Esc => return Ok(Some(false)),
            KeyCode::Tab => {
                let next = (STEPS
                    .iter()
                    .position(|step| *step == self.step)
                    .unwrap_or(0)
                    + 1)
                    % STEPS.len();
                self.select(STEPS[next])?;
            }
            KeyCode::BackTab => {
                let next = (STEPS
                    .iter()
                    .position(|step| *step == self.step)
                    .unwrap_or(0)
                    + STEPS.len()
                    - 1)
                    % STEPS.len();
                self.select(STEPS[next])?;
            }
            KeyCode::Char('1') => self.select(Step::Runtime)?,
            KeyCode::Char('2') | KeyCode::Char('f') => self.select(Step::Sandbox)?,
            KeyCode::Char('3') => self.select(Step::Sensors)?,
            KeyCode::Char('4') => self.select(Step::Assessment)?,
            KeyCode::Char('5') => self.select(Step::Ready)?,
            KeyCode::Char('t') => {
                self.cfg.theme = Some(match self.cfg.theme.unwrap_or(ThemeHour::Terminal) {
                    ThemeHour::Terminal => ThemeHour::Yoru,
                    ThemeHour::Yoru => ThemeHour::Hiru,
                    ThemeHour::Hiru => ThemeHour::Terminal,
                });
                self.overrides.theme = self.cfg.theme;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.row = self.row.saturating_sub(1);
                self.scroll = 0;
            }
            KeyCode::Down | KeyCode::Char('j') => {
                let count = match self.step {
                    Step::Sensors => self
                        .sensors
                        .as_ref()
                        .map_or(0, |draft| draft.proposal.scripts.len()),
                    Step::Assessment => self
                        .assessment
                        .as_ref()
                        .map_or(0, |draft| draft.choices.len()),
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
            }
            KeyCode::Char('n') => self.next_needed()?,
            KeyCode::Char('g') => self.generate(String::new())?,
            KeyCode::Char('r') if matches!(self.step, Step::Sensors | Step::Assessment) => {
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
            KeyCode::Char('b') if self.step == Step::Sandbox => {
                if self.dockerfile.is_some() {
                    bail!("approve or discard the edited Dockerfile before building");
                }
                self.build_review = Some(yokai::gate_review::environment_fingerprint(&self.cfg)?);
                self.confirm = Some(Confirm::Build);
            }
            KeyCode::Char('v') if self.step == Step::Sandbox => self.check(true)?,
            KeyCode::Char('v') if self.step == Step::Ready => self.check(false)?,
            KeyCode::Char('s') if self.step == Step::Sensors => self.confirm = Some(Confirm::Smoke),
            KeyCode::Char('a') if self.step == Step::Sensors => {
                let failed = self
                    .sensors
                    .as_ref()
                    .and_then(|draft| draft.smoke.as_ref())
                    .is_some_and(|smoke| smoke.results.iter().any(|result| !result.passed));
                self.confirm = Some(if failed {
                    Confirm::SaveFailingGate
                } else {
                    Confirm::SaveGate
                });
            }
            KeyCode::Char('a') if self.step == Step::Sandbox => {
                let (original, edited) = self
                    .dockerfile
                    .as_ref()
                    .context("no Dockerfile draft to approve")?;
                let path = self
                    .cfg
                    .project_home()
                    .join(config::SANDBOX_DOCKERFILE_NAME);
                if std::fs::read_to_string(&path)? != *original {
                    bail!("Dockerfile changed on disk; reload and review again");
                }
                std::fs::write(path, edited)?;
                self.dockerfile = None;
                self.sensors = None;
                self.environment_ready = false;
                self.status =
                    "Dockerfile approved and saved. Review Build action to rebuild the image."
                        .into();
            }
            KeyCode::Char('a') if self.step == Step::Assessment => {
                self.confirm = Some(Confirm::SaveAssessment)
            }
            KeyCode::Char('w') if self.step == Step::Assessment => {
                if let Some((_, choice)) = self
                    .assessment
                    .as_mut()
                    .and_then(|draft| draft.choices.iter_mut().nth(self.row))
                {
                    choice.tier = Some(match choice.tier {
                        None | Some(ModelTier::Ultra) => ModelTier::Low,
                        Some(ModelTier::Low) => ModelTier::Medium,
                        Some(ModelTier::Medium) => ModelTier::High,
                        Some(ModelTier::High) => ModelTier::Ultra,
                    });
                }
            }
            KeyCode::Char('m') if self.step == Step::Assessment => {
                if let Some((_, choice)) = self
                    .assessment
                    .as_mut()
                    .and_then(|draft| draft.choices.iter_mut().nth(self.row))
                {
                    choice.strategy = Some(if choice.strategy == Some(BuildStrategy::Plain) {
                        BuildStrategy::Swarm
                    } else {
                        BuildStrategy::Plain
                    });
                }
            }
            KeyCode::Char('e') if self.step == Step::Assessment => {
                let reason = self
                    .assessment
                    .as_ref()
                    .and_then(|draft| draft.choices.values().nth(self.row))
                    .and_then(|choice| choice.reason.clone())
                    .unwrap_or_default();
                self.input = Some(Input::Reason(reason));
            }
            KeyCode::Char('s') if self.step == Step::Ready && self.ready => {
                self.reload()?;
                yokai::gate_review::check(&self.cfg)?;
                yokai::assessment::check(&self.cfg)?;
                return Ok(Some(true));
            }
            _ => {}
        }
        Ok(None)
    }
    fn actions(&self) -> Vec<(char, &'static str)> {
        if self.pending.is_some() {
            return vec![('c', "Cancel"), ('q', "Cancel and exit")];
        }
        if self.confirm.is_some() {
            return vec![('y', "Confirm"), ('n', "Back")];
        }
        if self.input.is_some() {
            return vec![];
        }
        let mut actions = match self.step {
            Step::Runtime => vec![('e', "Edit runtime settings"), ('n', "Continue")],
            Step::Sandbox => vec![
                ('e', "Settings"),
                ('d', "Edit Dockerfile"),
                ('b', "Build / rebuild"),
                ('v', "Check environment"),
                ('a', "Save Dockerfile"),
                ('n', "Continue"),
            ],
            Step::Sensors => vec![
                ('g', "Generate"),
                ('r', "Request revision"),
                ('e', "Edit script"),
                ('s', "Review → smoke"),
                ('a', "Approve gate"),
                ('f', "Fix environment"),
            ],
            Step::Assessment => vec![
                ('g', "Generate"),
                ('r', "Request revision"),
                ('w', "Tier"),
                ('m', "Plain / swarm"),
                ('e', "Reason"),
                ('a', "Approve mapping"),
            ],
            Step::Ready => {
                let mut actions = vec![('v', "Check readiness")];
                if self.ready {
                    actions.push(('s', "Start run"));
                }
                actions
            }
        };
        if matches!(self.step, Step::Sensors | Step::Assessment) {
            actions.extend([('k', "Previous row"), ('j', "Next row")]);
        }
        actions.extend([('l', "Reload"), ('q', "Save and exit")]);
        actions
    }
    fn details(&self, theme: &yokai::tui::Theme) -> Vec<Line<'static>> {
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
                    text.push("↑/↓ select a phase · w tier · m strategy · e reason".into());
                    text.push("Plain by default. Swarm needs independently mergeable work.".into());
                    if !self.cfg.swarm.enabled || self.cfg.token_savings {
                        text.push("Swarm currently executes as plain: enable swarm and disable token savings in Runtime.".into());
                    }
                    for (i, (id, choice)) in draft.choices.iter().enumerate() {
                        text.push(Line::styled(
                            format!(
                                "{} {id:<8} {:<8} {:<6} {}",
                                if i == self.row { "▶" } else { " " },
                                choice.tier.map_or("missing", |tier| tier.as_str()),
                                choice.strategy.map_or("missing", |mode| mode.tag()),
                                choice.reason.as_deref().unwrap_or("reason needed")
                            ),
                            Style::default().fg(if i == self.row {
                                theme.turn
                            } else {
                                theme.agent
                            }),
                        ));
                    }
                    if let Some((id, _)) = draft.choices.iter().nth(self.row) {
                        text.push("".into());
                        text.extend(
                            draft.scope[id]
                                .lines()
                                .map(|line| Line::from(line.to_owned())),
                        );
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
                text.push(if self.ready { "✓ Readiness passed in the selected environment. Start run or Save and exit." } else { "Run Check readiness to verify tools, project inputs and the executable gate." }.into());
                text.push("A genuine failing check stays intact and blocks readiness.".into());
                text.push("Approving preparation does not authorize human-gated phases.".into());
            }
        }
        text
    }
    fn draw(&mut self, frame: &mut Frame) {
        let theme = yokai::tui::preparation_theme(self.cfg.theme.unwrap_or(ThemeHour::Terminal));
        let style = Style::default().fg(theme.agent).bg(theme.bg);
        frame.render_widget(Block::default().style(style), frame.area());
        let [header, body, status, footer] = Layout::vertical([
            Constraint::Length(4),
            Constraint::Min(5),
            Constraint::Length(3),
            Constraint::Length(4),
        ])
        .areas(frame.area());
        let candidate = self
            .cfg
            .preferred_candidate(config::RoleKind::Plan, ModelTier::Medium)
            .map(crate::init::format_candidate)
            .unwrap_or_else(|| "No candidate configured".into());
        frame.render_widget(
            Paragraph::new(vec![
                Line::styled(
                    " 妖怪  yokai / preparation",
                    Style::default().fg(theme.turn).add_modifier(Modifier::BOLD),
                ),
                Line::from(format!(" Generate uses {candidate}")),
                Line::styled(
                    format!(" {}", self.cfg.repo.display()),
                    Style::default().fg(theme.mute),
                ),
                Line::styled(
                    " Tab / 1–5 navigate · t theme · ↑↓ select · PgUp/PgDn scroll",
                    Style::default().fg(theme.mute),
                ),
            ]),
            header,
        );
        let [nav, content] =
            Layout::horizontal([Constraint::Length(23), Constraint::Min(10)]).areas(body);
        self.sidebar.clear();
        let nav_inner = Block::bordered().inner(nav);
        frame.render_widget(
            Block::bordered()
                .title(" Preparation ")
                .border_style(Style::default().fg(theme.border)),
            nav,
        );
        for (i, step) in STEPS.iter().enumerate() {
            let area = Rect::new(nav_inner.x, nav_inner.y + i as u16 * 2, nav_inner.width, 1)
                .intersection(nav_inner);
            frame.render_widget(
                Paragraph::new(format!(" {} {}", i + 1, step.label())).style(
                    if *step == self.step {
                        Style::default()
                            .fg(theme.turn)
                            .bg(theme.select)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(theme.mute)
                    },
                ),
                area,
            );
            self.sidebar.push((area, *step));
        }
        let [details, logs] = if self.logs.is_empty() {
            [content, Rect::default()]
        } else {
            Layout::vertical([Constraint::Percentage(65), Constraint::Percentage(35)])
                .areas(content)
        };
        frame.render_widget(
            Paragraph::new(self.details(&theme))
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
        for (key, label) in self.actions() {
            let text = format!(" [{key}] {label}  ");
            let width = text.chars().count() as u16;
            if x + width > footer.right() {
                x = footer.x;
                y += 1;
            }
            let area = Rect::new(x, y, width.min(footer.width), 1).intersection(footer);
            frame.render_widget(
                Paragraph::new(text).style(Style::default().fg(theme.turn)),
                area,
            );
            self.actions.push((area, key));
            x += width;
        }
        if let Some(confirm) = self.confirm {
            let message = match confirm {
                Confirm::Smoke => "Approve executing the displayed commands as temporary smoke checks? Confirm their real command sources, coverage and prerequisites. No gate changes are saved yet.",
                Confirm::SaveGate => "Approve saving the complete displayed gate, including every replacement/removal and smoke-tested environment? No individual sensor is saved separately.",
                Confirm::SaveFailingGate => "Some checks failed. Confirm they are genuine product failures and the intended commands execute correctly. Approve the complete gate while keeping those failures intact? Script or environment defects cannot be approved.",
                Confirm::SaveAssessment => "Approve every displayed phase tier, strategy and reason for the current scope? Save the mapping in effort YAML. Human-gated phases stay gated.",
                Confirm::Build => "Build the reviewed repository Dockerfile and replace the named sandbox with the new image? The old sandbox instance will be removed. Sensor smoke approval will be invalidated. Repository files remain.",
            };
            popup(
                frame,
                &theme,
                " Review and confirm ",
                &format!("{message}\n\n[y] Confirm   [n / Esc] Back"),
            );
        }
        if let Some(input) = &self.input {
            let (title, value) = match input {
                Input::Revision(value) => (" Request agent revision ", value),
                Input::Reason(value) => (" Phase reason ", value),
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
    fn fixture() -> (tempfile::TempDir, Overrides) {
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
        assert!(screen.contains("Generate uses unavailable"));
        assert!(screen.contains("10-check.sh"));
        assert!(screen.contains("Review → smoke"));
        wizard.select(Step::Assessment).unwrap();
        let screen = render(&mut wizard, 120, 38);
        assert!(
            screen.contains("P2       high") && screen.contains("P3       high"),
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
}
