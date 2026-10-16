//! One resumable preparation surface. Approved checkpoints live on disk; drafts do not.
mod assessment;
mod chrome;
mod evidence;
mod flow;
mod jobs;
mod loading;
mod models;
mod runtime;
mod sandbox_proposal;
mod sensors;
mod timeline;
mod view;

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
use std::{
    path::Path,
    time::{Duration, Instant},
};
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
impl Step {
    const ALL: [Self; 5] = [
        Self::Runtime,
        Self::Sandbox,
        Self::Sensors,
        Self::Assessment,
        Self::Ready,
    ];
    fn index(self) -> usize {
        Self::ALL.iter().position(|step| *step == self).unwrap_or(0)
    }
    fn key(self) -> char {
        (b'1' + self.index() as u8) as char
    }
    fn label(self) -> &'static str {
        match self {
            Self::Runtime => "Configure runtime",
            Self::Sandbox => "Prepare environment",
            Self::Sensors => "Review checks",
            Self::Assessment => "Review phases",
            Self::Ready => "Review and start",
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
    started: Instant,
    activity: loading::Activity,
    frame: u128,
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
    output_scroll: u16,
    output_area: Rect,
    detail_area: Rect,
    detail_max: u16,
    output_max: u16,
    output_focused: bool,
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
    focus_moved: bool,
    expanded: bool,
    auto: bool,
    failed: Option<JobKind>,
    runtime: runtime::Draft,
    choosing_style: bool,
    editing_tier: Option<ModelTier>,
    trail: timeline::Trail,
    reduced_motion: bool,
    models: Option<models::Picker>,
    method_issue: Option<String>,
    rows: Vec<(Rect, usize)>,
    evidence: Option<evidence::Evidence>,
    ready_evidence: Option<evidence::Evidence>,
    connector: std::sync::Arc<dyn tori::AgentConnector>,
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
    _detail: bool,
) -> Result<bool> {
    let mut wizard = Wizard::new(overrides, host, menu)?;
    let mut terminal = ratatui::init();
    let result = async {
        execute!(std::io::stdout(), EnableMouseCapture, EnableBracketedPaste)?;
        let mut dirty = true;
        'wizard: loop {
            if let Some(picker) = &mut wizard.models {
                if picker.poll().await {
                    dirty = true;
                }
            }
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
                    wizard.trail.states[wizard.step.index()] = timeline::State::Failed;
                    wizard.auto = false;
                }
                dirty = true;
            }
            if dirty {
                terminal.draw(|frame| wizard.draw(frame))?;
                dirty = false;
            }
            let events = next_events(
                wizard.pending.is_some()
                    || wizard.models.as_ref().is_some_and(models::Picker::loading),
            )
            .await?;
            // Jobs also redraw on their bounded animation clock; idle screens park.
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
                        wizard.trail.states[wizard.step.index()] = timeline::State::Failed;
                        wizard.start_requested = false;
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
    if let Some(mut picker) = wizard.models.take() {
        picker.close().await;
    }
    let _ = execute!(
        std::io::stdout(),
        DisableMouseCapture,
        DisableBracketedPaste
    );
    ratatui::restore();
    result
}

/// Idle preparation parks. Active jobs wake for output and a bounded loading animation.
fn input_wait(pending: bool) -> Duration {
    if pending {
        Duration::from_millis(80)
    } else {
        Duration::from_secs(60)
    }
}

/// Events redraw idle screens; active jobs also own a bounded animation clock.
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
        let method_issue = crate::onboarding::require_prepared(&cfg.working_folder)
            .err()
            .map(|error| format!("{error:#}"));
        let trail = timeline::Trail::new(&cfg, step, method_issue.is_some());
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
            output_scroll: 0,
            output_area: Rect::default(),
            detail_area: Rect::default(),
            detail_max: 0,
            output_max: 0,
            output_focused: false,
            logs: String::new(),
            status: String::new(),
            error: false,
            pending: None,
            confirm: None,
            input: None,
            ready: false,
            start_requested: false,
            environment_ready,
            actions: vec![],
            focus: 0,
            focus_moved: false,
            expanded: false,
            auto: true,
            failed: None,
            choosing_style: step == Step::Runtime,
            editing_tier: None,
            trail,
            reduced_motion: matches!(
                std::env::var("YOKAI_REDUCED_MOTION").ok().as_deref(),
                Some("1" | "true" | "yes")
            ),
            runtime,
            models: None,
            method_issue,
            rows: vec![],
            evidence: None,
            ready_evidence: None,
            connector: std::sync::Arc::new(NativeAcpConnector),
            editor_program: None,
        };
        wizard.load_step()?;
        wizard.reset_focus();
        Ok(wizard)
    }

    fn reload(&mut self) -> Result<()> {
        self.cfg = resolve(&self.overrides, self.host)?;
        self.method_issue = crate::onboarding::require_prepared(&self.cfg.working_folder)
            .err()
            .map(|error| format!("{error:#}"));
        self.ready = false;
        Ok(())
    }
    fn runtime_saved(&mut self) -> Result<()> {
        let environment = yokai::gate_review::environment_fingerprint(&self.cfg)?;
        let agents: Vec<_> = self
            .cfg
            .tiers
            .all_candidates()
            .map(|candidate| candidate.agent.clone())
            .collect();
        self.reload()?;
        let changed_environment =
            environment != yokai::gate_review::environment_fingerprint(&self.cfg)?;
        let changed_agents = agents.iter().map(String::as_str).ne(self
            .cfg
            .tiers
            .all_candidates()
            .map(|candidate| candidate.agent.as_str()));
        if changed_environment
            || changed_agents
            || self.trail.states[Step::Sandbox.index()] != timeline::State::Complete
        {
            self.environment_ready = false;
            self.trail.states[Step::Sandbox.index()] = timeline::State::Pending;
        }
        if changed_environment {
            self.evidence = None;
            self.changed(Step::Sensors);
            if let Some(draft) = &mut self.sensors {
                draft.environment = yokai::gate_review::environment_fingerprint(&self.cfg)?;
                draft.smoke = None;
            }
        }
        self.runtime = runtime::Draft::load(&self.cfg)?;
        self.complete_step(Step::Runtime);
        Ok(())
    }
    async fn cancel_job(&mut self) {
        if let Some(mut pending) = self.pending.take() {
            pending.task.abort();
            let _ = (&mut pending.task).await;
            self.failed = Some(pending.kind);
        }
        self.auto = false;
        self.changed(self.step);
        self.error = false;
        self.expanded = false;
        self.status = "Cancelled. Your draft and saved checkpoints are preserved.".into();
        self.reset_focus();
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
        if matches!(self.step, Step::Sensors | Step::Assessment)
            && self.trail.states[self.step.index()] == timeline::State::Pending
        {
            self.trail.states[self.step.index()] = timeline::State::Review;
        }
        Ok(())
    }
    fn select(&mut self, step: Step) -> Result<()> {
        self.stash_view();
        if self.step != step {
            self.editing_tier = None;
            self.choosing_style = false;
        }
        self.step = step;
        self.trail.visited[step.index()] = true;
        self.expanded = false;
        self.reset_focus();
        self.status.clear();
        self.auto = true;
        self.failed = None;
        self.error = false;
        self.load_step()
    }
    fn next_needed(&mut self) -> Result<()> {
        self.reload()?;
        let next = if matches!(
            self.trail.states[Step::Runtime.index()],
            timeline::State::Review | timeline::State::Failed
        ) {
            Step::Runtime
        } else if self.method_issue.is_some() {
            Step::Ready
        } else if !self.environment_ready {
            Step::Sandbox
        } else if matches!(
            self.trail.states[Step::Sensors.index()],
            timeline::State::Review | timeline::State::Failed
        ) || yokai::gate_review::check(&self.cfg).is_err()
        {
            Step::Sensors
        } else if matches!(
            self.trail.states[Step::Assessment.index()],
            timeline::State::Review | timeline::State::Failed
        ) || yokai::assessment::check(&self.cfg).is_err()
        {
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
        self.status.clear();
        self.focus = 0;
        self.failed = None;
        self.auto = false;
        self.trail.states[self.step.index()] = timeline::State::Working;
        self.pending = Some(Pending {
            kind,
            task: make(tx),
            logs: rx,
            started: Instant::now(),
            activity: loading::Activity::default(),
            frame: 0,
        });
    }
    fn generate(&mut self, feedback: String) -> Result<()> {
        self.reload()?;
        self.changed(self.step);
        let cfg = self.cfg.clone();
        let connector = self.connector.clone();
        match self.step {
            Step::Sensors => {
                let draft = self.sensors.take().context("no sensor draft")?;
                self.sensors = Some(draft.unsmoked_copy());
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
                self.assessment = Some(draft.clone());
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
        self.sensors = Some(draft.unsmoked_copy());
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
        self.runtime.accept_gate_metadata(&self.cfg)?;
        let cfg = self.cfg.clone();
        if let Some(draft) = &mut self.sensors {
            draft.environment = yokai::gate_review::environment_fingerprint(&self.cfg)?;
            draft.smoke = None;
        }
        self.environment_ready = false;
        self.changed(Step::Sensors);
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
        let draft = if sandbox {
            None
        } else {
            Some(self.runtime.reviewed_value(&self.cfg)?)
        };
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
            crate::init::run_draft(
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
                draft,
            )
            .await
        };
        *terminal = ratatui::init();
        execute!(std::io::stdout(), EnableMouseCapture, EnableBracketedPaste)?;
        if result? {
            self.runtime_saved()?;
            self.status = "Approved settings saved.".into();
            self.next_needed()?;
        }
        Ok(())
    }
    async fn visibility(&mut self, terminal: &mut DefaultTerminal, action: &str) -> Result<()> {
        if !std::io::IsTerminal::is_terminal(&std::io::stdout()) {
            bail!("Jira connection review requires an interactive host terminal");
        }
        yokai::board::read(&self.cfg.board_path())?;
        let _ = execute!(
            std::io::stdout(),
            DisableMouseCapture,
            DisableBracketedPaste
        );
        ratatui::restore();
        let mut command = std::process::Command::new(std::env::current_exe()?);
        command
            .arg("--working-folder")
            .arg(&self.cfg.working_folder)
            .arg("visibility");
        command.arg(action).current_dir(&self.cfg.repo);
        let candidate = self.cfg.preferred_candidate(
            yokai::config::RoleKind::Plan,
            yokai::domain::ModelTier::Medium,
        );
        command
            .arg("--agent")
            .arg(candidate.map_or(self.cfg.agent.as_str(), |c| c.agent.as_str()));
        if let Some(model) = candidate
            .and_then(|c| c.model.as_deref())
            .or(self.cfg.model.as_deref())
        {
            command.arg("--model").arg(model);
        }
        let mut command = tokio::process::Command::from(command);
        command.kill_on_drop(true);
        let result = command.status().await;
        *terminal = ratatui::init();
        execute!(std::io::stdout(), EnableMouseCapture, EnableBracketedPaste)?;
        self.status = if result.is_ok_and(|status| status.success()) {
            format!(
                "{} — local readiness unchanged; choose Start run or Save and exit.",
                yokai::visibility::status(&self.cfg)
            )
        } else {
            "Jira action cancelled or pending. Local execution remains available; review connection details or retry later.".into()
        };
        self.error = false;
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
        self.changed(self.step);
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
        if let Some(picker) = &mut self.models {
            if let Some(selection) = picker.handle(event) {
                picker.close().await;
                self.models = None;
                match selection {
                    models::Selection::Model(model) => {
                        self.runtime
                            .set_model(self.editing_tier, model.unwrap_or_default());
                        self.changed(Step::Runtime);
                    }
                    models::Selection::Custom => {
                        self.input = Some(Input::Model(
                            self.runtime.model_for(self.editing_tier).to_owned(),
                        ))
                    }
                    models::Selection::Cancel => {}
                }
            }
            return Ok(None);
        }
        if self.input.is_none() && self.confirm.is_none() {
            if let Event::Mouse(mouse) = &event {
                let point = (mouse.column, mouse.row).into();
                let output = self.output_area.contains(point);
                let detail = self.detail_area.contains(point);
                if output || detail {
                    self.output_focused = output;
                    let area = if output {
                        self.output_area
                    } else {
                        self.detail_area
                    };
                    if matches!(
                        mouse.kind,
                        MouseEventKind::Down(MouseButton::Left)
                            | MouseEventKind::Drag(MouseButton::Left)
                    ) && mouse.column == area.right().saturating_sub(1)
                    {
                        let maximum = if output {
                            self.output_max
                        } else {
                            self.detail_max
                        };
                        let position = (u32::from(mouse.row.saturating_sub(area.y))
                            * u32::from(maximum)
                            / u32::from(area.height.saturating_sub(1).max(1)))
                            as u16;
                        if output {
                            self.output_scroll = maximum.saturating_sub(position);
                        } else {
                            self.scroll = position;
                        }
                        return Ok(None);
                    }
                }
            }
            if let Event::Key(key) = &event {
                if key.kind == KeyEventKind::Press {
                    if key.code == KeyCode::F(6) && self.output_area.height > 0 {
                        self.output_focused = !self.output_focused;
                        return Ok(None);
                    }
                    if self.output_focused && self.output_area.height > 0 {
                        match key.code {
                            KeyCode::PageUp => {
                                self.output_scroll = self.output_scroll.saturating_add(10)
                            }
                            KeyCode::PageDown => {
                                self.output_scroll = self.output_scroll.saturating_sub(10)
                            }
                            _ => return self.handle_output_passthrough(event, terminal).await,
                        }
                        return Ok(None);
                    }
                }
            }
        }
        self.handle_output_passthrough(event, terminal).await
    }

    async fn handle_output_passthrough(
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
                    if self.input.is_some() {
                        return Ok(None);
                    }
                    if self.confirm.is_none() {
                        if let Some((_, step)) = self
                            .trail
                            .hits
                            .iter()
                            .find(|(area, _)| area.contains((mouse.column, mouse.row).into()))
                            .copied()
                        {
                            self.visit(step)?;
                            return Ok(None);
                        }
                    }
                    if self.pending.is_none() && self.input.is_none() && self.confirm.is_none() {
                        if let Some((_, row)) = self
                            .rows
                            .iter()
                            .find(|(area, _)| area.contains((mouse.column, mouse.row).into()))
                        {
                            self.row = *row;
                            self.scroll = 0;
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
                MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
                    if self.output_area.contains((mouse.column, mouse.row).into()) =>
                {
                    self.output_scroll = if mouse.kind == MouseEventKind::ScrollUp {
                        self.output_scroll.saturating_add(3)
                    } else {
                        self.output_scroll.saturating_sub(3)
                    };
                    return Ok(None);
                }
                MouseEventKind::ScrollUp => KeyCode::PageUp,
                MouseEventKind::ScrollDown => KeyCode::PageDown,
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        if self.input.is_none() && self.confirm.is_none() {
            let target = match key {
                KeyCode::Char(ch @ '1'..='5') => Some(ch as usize - '1' as usize),
                KeyCode::F(n @ 1..=5) => Some(n as usize - 1),
                _ => None,
            };
            if let Some(index) = target {
                self.visit(Step::ALL[index])?;
                return Ok(None);
            }
        }
        if self.pending.is_some() {
            let key = match key {
                KeyCode::Tab | KeyCode::Right | KeyCode::Down => {
                    self.focus = (self.focus + 1) % self.controls().len().max(1);
                    return Ok(None);
                }
                KeyCode::BackTab | KeyCode::Left | KeyCode::Up => {
                    self.focus = (self.focus + self.controls().len().max(1) - 1)
                        % self.controls().len().max(1);
                    return Ok(None);
                }
                KeyCode::Enter => self.focused_key().map(KeyCode::Char).unwrap_or(key),
                key => key,
            };
            match key {
                KeyCode::Char('v') | KeyCode::Esc if self.trail.preview.is_some() => {
                    self.trail.preview = None
                }
                KeyCode::Char('e') if self.trail.preview.is_some() => {
                    let target = self.displayed_step();
                    self.trail.preview = None;
                    self.cancel_job().await;
                    self.visit(target)?;
                }
                KeyCode::Char('h' | 'd') => {
                    self.expanded = !self.expanded;
                    self.scroll = 0;
                }
                KeyCode::PageUp if self.trail.preview.is_some() => {
                    self.scroll = self.scroll.saturating_sub(10)
                }
                KeyCode::PageDown if self.trail.preview.is_some() => {
                    self.scroll = self.scroll.saturating_add(10)
                }
                KeyCode::PageUp => self.output_scroll = self.output_scroll.saturating_add(10),
                KeyCode::PageDown => self.output_scroll = self.output_scroll.saturating_sub(10),
                KeyCode::Esc | KeyCode::Char('c' | 'q') => {
                    self.trail.preview = None;
                    self.cancel_job().await;
                    if key == KeyCode::Char('q') {
                        return Ok(Some(false));
                    }
                }
                _ => {}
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
                        Input::Model(text) => {
                            self.runtime
                                .set_model(self.editing_tier, text.trim().to_owned());
                            self.changed(Step::Runtime);
                        }
                        Input::Image(text) => {
                            self.runtime.image = text.trim().to_owned();
                            self.changed(Step::Runtime);
                        }
                        Input::Reason(text) => {
                            if let Some(draft) = &mut self.assessment {
                                if let Some(choice) = assessment_choice_mut(draft, self.row) {
                                    choice.reason = Some(text);
                                }
                            }
                            self.after_suggestion();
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
        // Normalize only form commands, after text entry and the model picker.
        let key = match key {
            KeyCode::Left | KeyCode::Right
                if self.runtime_form() && matches!(self.focused_key(), Some('A' | 'E')) =>
            {
                let direction = if key == KeyCode::Left { -1 } else { 1 };
                if self.focused_key() == Some('A') {
                    self.runtime.cycle_agent_for(self.editing_tier, direction);
                } else {
                    self.runtime.cycle_environment_by(&self.cfg.repo, direction);
                }
                self.changed(Step::Runtime);
                return Ok(None);
            }
            KeyCode::Up | KeyCode::Down if self.step == Step::Runtime && !self.expanded => {
                let count = self.controls().len().max(1);
                self.focus = (self.focus + if key == KeyCode::Up { count - 1 } else { 1 }) % count;
                self.focus_moved = true;
                return Ok(None);
            }
            KeyCode::Esc if self.editing_tier.is_some() && !self.expanded => {
                self.editing_tier = None;
                self.reset_focus();
                return Ok(None);
            }
            KeyCode::Char(ch @ ('a' | 'm' | 'e' | 'i')) if self.runtime_form() => {
                KeyCode::Char(ch.to_ascii_uppercase())
            }
            key => key,
        };
        let key = match key {
            KeyCode::Esc if self.expanded => {
                self.expanded = false;
                self.reset_focus();
                self.scroll = 0;
                return Ok(None);
            }
            KeyCode::Esc => return Ok(Some(false)),
            KeyCode::Tab | KeyCode::Right => {
                self.focus = (self.focus + 1) % self.controls().len().max(1);
                self.focus_moved = true;
                return Ok(None);
            }
            KeyCode::BackTab | KeyCode::Left => {
                self.focus =
                    (self.focus + self.controls().len().max(1) - 1) % self.controls().len().max(1);
                self.focus_moved = true;
                return Ok(None);
            }
            KeyCode::Enter => match self.controls().get(self.focus) {
                Some((key, _)) => KeyCode::Char(*key),
                None => return Ok(None),
            },
            key => key,
        };
        if let KeyCode::Char(ch) = key {
            if !matches!(ch, 'R' | 't' | 'j' | 'k' | 'd')
                && !self.controls().iter().any(|(key, _)| *key == ch)
            {
                return Ok(None);
            }
            if let Some(index) = self.controls().iter().position(|(key, _)| *key == ch) {
                self.focus = index;
                self.focus_moved = true;
            }
        }
        match key {
            KeyCode::Char('J') if self.step == Step::Ready && self.expanded => {
                self.visibility(terminal, "setup").await?;
            }
            KeyCode::Char('V') if self.step == Step::Ready && self.expanded => {
                self.visibility(terminal, "sync").await?;
            }
            KeyCode::Char('q') => return Ok(Some(false)),
            KeyCode::Char('h') => {
                self.expanded = !self.expanded;
                self.reset_focus();
                self.scroll = 0;
            }
            KeyCode::Char('o' | 'u') if self.choosing_style => {
                self.runtime.use_tiers = key == KeyCode::Char('u');
                self.runtime.mode_selected = true;
                self.choosing_style = false;
                self.changed(Step::Runtime);
                self.reset_focus();
            }
            KeyCode::Char('6'..='9') if self.runtime_form() && self.runtime.use_tiers => {
                if let KeyCode::Char(ch) = key {
                    self.editing_tier = Some(
                        [
                            ModelTier::Low,
                            ModelTier::Medium,
                            ModelTier::High,
                            ModelTier::Ultra,
                        ][ch as usize - '6' as usize],
                    );
                }
                self.reset_focus();
                self.scroll = 0;
            }
            KeyCode::Char('T') => {
                self.runtime.use_tiers = true;
                self.runtime.mode_selected = true;
                self.changed(Step::Runtime);
                self.reset_focus();
            }
            KeyCode::Char('C') => {
                self.choosing_style = true;
                self.reset_focus();
            }
            KeyCode::Char('B') => {
                if let Some(step) = self.previous_step() {
                    self.visit(step)?;
                }
            }
            KeyCode::Char('A') => {
                self.runtime.cycle_agent_for(self.editing_tier, 1);
                self.changed(Step::Runtime);
            }
            KeyCode::Char('M') => {
                self.models = Some(models::Picker::new(
                    self.runtime.agent_for(self.editing_tier),
                    &self.cfg.repo,
                    self.runtime.model_for(self.editing_tier),
                ))
            }
            KeyCode::Char('E') => {
                self.runtime.cycle_environment_by(&self.cfg.repo, 1);
                self.changed(Step::Runtime);
            }
            KeyCode::Char('I') => self.input = Some(Input::Image(self.runtime.image.clone())),
            KeyCode::Char('R') => {
                self.visit(Step::Runtime)?;
            }
            KeyCode::Char('S') => {
                self.visit(Step::Sensors)?;
            }
            KeyCode::Char('P') => {
                self.visit(Step::Assessment)?;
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
                if !matches!(self.step, Step::Sensors | Step::Assessment) {
                    self.scroll = self.scroll.saturating_sub(1);
                    return Ok(None);
                }
                self.row = self.row.saturating_sub(1);
                self.scroll = 0;
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if !matches!(self.step, Step::Sensors | Step::Assessment) {
                    self.scroll = self.scroll.saturating_add(1);
                    return Ok(None);
                }
                let count = match self.step {
                    Step::Sensors => self.sensors.as_ref().map_or(0, |draft| {
                        draft.proposal.scripts.len() + draft.proposal.removals.len() + 1
                    }),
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
                self.runtime = runtime::Draft::load(&self.cfg)?;
                self.trail =
                    timeline::Trail::new(&self.cfg, self.step, self.method_issue.is_some());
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
                if self.step == Step::Runtime && self.editing_tier.take().is_some() {
                    self.reset_focus();
                    self.scroll = 0;
                } else if self.step == Step::Runtime {
                    self.runtime.save(&self.cfg)?;
                    self.runtime_saved()?;
                    self.next_needed()?;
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
            KeyCode::Char('d') if self.step == Step::Sandbox && self.expanded => {
                self.edit(terminal).await?
            }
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
                        self.complete_step(Step::Assessment);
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
                self.after_suggestion();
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
                self.after_suggestion();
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
                if self.trail.states[..4]
                    .iter()
                    .any(|state| *state != timeline::State::Complete)
                {
                    self.next_needed()?;
                    return Ok(None);
                }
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
    fn full_details(&self, theme: &yokai::tui::Theme) -> Vec<Line<'static>> {
        let mut text = vec![];
        match self.step {
            Step::Runtime => {
                text.push(format!("Project: {}", self.cfg.repo.display()).into());
                text.push(
                    format!(
                        "Settings: {}",
                        yokai::settings::durable_path(&self.cfg.working_folder).display()
                    )
                    .into(),
                );
                text.push("".into());
                if !self.runtime.use_tiers {
                    text.push(
                        format!(
                            "One model for all tiers: {} / {}",
                            self.runtime.agent,
                            if self.runtime.model.is_empty() {
                                "(default)"
                            } else {
                                &self.runtime.model
                            }
                        )
                        .into(),
                    );
                } else {
                    text.push("Draft model tiers".into());
                    for (index, band) in self.runtime.bands.iter().enumerate() {
                        for candidate in band {
                            text.push(
                                format!(
                                    "{}  {}",
                                    ["low", "medium", "high", "ultra"][index],
                                    crate::init::format_candidate(candidate)
                                )
                                .into(),
                            );
                        }
                    }
                }
                text.push("".into());
                text.push("More settings opens the full editor with your draft, including fallback candidates, permissions, and limits.".into());
                text.push("Setup ends with a final review and Start run.".into());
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
            Step::Sensors => text = self.sensor_detail(theme),
            Step::Assessment => text = self.phase_detail(theme),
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
                        "✓ Readiness passed. Start the run or save and exit."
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
        let theme = self.draw_setup(frame);
        if let Some(confirm) = self.confirm {
            let message = match confirm {
                Confirm::SaveFailingGate => "Some checks failed. Confirm they are genuine product failures and the intended commands execute correctly. Approve the complete gate while keeping those failures intact? Script or environment defects cannot be approved.",

            };
            let inner = popup(
                frame,
                &theme,
                " Review and confirm ",
                &format!("{message}\n\nTab moves · Enter selects · Esc returns"),
            );
            self.actions.clear();
            self.draw_actions(
                frame,
                Rect::new(inner.x, inner.bottom().saturating_sub(1), inner.width, 1),
                &theme,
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
        if let Some(picker) = &mut self.models {
            picker.draw(frame, &theme);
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

fn popup(frame: &mut Frame, theme: &yokai::tui::Theme, title: &str, text: &str) -> Rect {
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
    Block::bordered().inner(rect)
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
        crate::write_board_fixture(
            working_folder.join("METHOD.md"),
            "# Project method\nVerify and commit each phase.\n",
        )
        .unwrap();
        crate::write_board_fixture(
            working_folder.join("CONTEXT.md"),
            "## Verification bar\nbash check.sh\n",
        )
        .unwrap();
        crate::write_board_fixture(working_folder.join("BACKLOG.md"), "### [todo] P2 - Build interface\nAccessibility and state.\n### [todo] P3 - Apply design\nVisual contract.\n").unwrap();
        crate::write_board_fixture(
            dir.path().join(".koi/yokai.yml"),
            "agent: unavailable\nsandbox: {enabled: false}\n",
        )
        .unwrap();
        crate::write_board_fixture(
            dir.path().join(".koi/sensors/10-check.sh"),
            "bash check.sh\n",
        )
        .unwrap();
        crate::write_board_fixture(working_folder.join("yokai.yml"), "phases:\n  P2: {tier: high, strategy: plain, reason: Shared state and accessibility}\n  P3: {tier: high, strategy: plain, reason: Cross-cutting visual contract}\n").unwrap();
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
    pub(super) fn render(wizard: &mut Wizard, width: u16, height: u16) -> String {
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
        assert!(screen.contains("Review checks"));
        assert!(screen.contains("10-check.sh"));
        assert!(screen.contains("Approve and test"));
        wizard.select(Step::Assessment).unwrap();
        let screen = render(&mut wizard, 120, 38);
        assert!(
            screen
                .lines()
                .any(|line| line.contains("P2") && line.contains("high") && line.contains("plain"))
                && screen.lines().any(|line| line.contains("P3")
                    && line.contains("high")
                    && line.contains("plain")),
            "{screen}"
        );
        assert_eq!(
            std::fs::read(overrides.working_folder.join("yokai.yml")).unwrap(),
            original
        );
    }
    #[tokio::test]
    async fn early_setup_saves_runtime_without_creating_method_state_or_starting_jobs() {
        let (_dir, overrides) = fixture();
        std::fs::remove_dir_all(overrides.repo.join(".koi")).unwrap();
        let mut wizard = Wizard::new(&overrides, false, true).unwrap();
        wizard.choosing_style = false;
        wizard.runtime.mode_selected = true;
        wizard.runtime.agent = "opencode".into();
        wizard.runtime.model = "example/model".into();
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::CrosstermBackend::new(std::io::stdout()))
                .unwrap();
        wizard
            .handle(
                Event::Key(event::KeyEvent::new(
                    KeyCode::Char('n'),
                    event::KeyModifiers::NONE,
                )),
                &mut terminal,
            )
            .await
            .unwrap();
        wizard.advance().unwrap();
        assert!(yokai::settings::durable_path(&overrides.working_folder).is_file());
        assert!(!overrides.working_folder.exists());
        assert!(wizard.pending.is_none() && !wizard.start_requested && !wizard.ready);
        assert!(!wizard
            .actions()
            .iter()
            .any(|(_, label)| *label == "Start run"));
        assert!(render(&mut wizard, 100, 32).contains("/junji begin"));
        wizard.expanded = true;
        assert!(wizard
            .actions()
            .iter()
            .all(|(key, _)| matches!(key, 'h' | 'R')));
        let reopened = Wizard::new(&overrides, false, true).unwrap();
        assert_eq!(reopened.runtime.model, "example/model");
    }

    #[tokio::test]
    async fn review_rows_select_with_keyboard_and_mouse_and_inspector_scroll_is_bounded() {
        let (_dir, overrides) = fixture();
        let mut wizard = Wizard::new(&overrides, false, true).unwrap();
        wizard.select(Step::Assessment).unwrap();
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::CrosstermBackend::new(std::io::stdout()))
                .unwrap();
        wizard
            .handle(
                Event::Key(event::KeyEvent::new(
                    KeyCode::Down,
                    event::KeyModifiers::NONE,
                )),
                &mut terminal,
            )
            .await
            .unwrap();
        assert_eq!(wizard.row, 1);
        for (width, height) in [(80, 24), (120, 40), (160, 50)] {
            wizard.scroll = u16::MAX;
            let screen = render(&mut wizard, width, height);
            assert!(screen.contains("Continue"), "{screen}");
            assert!(wizard.scroll < u16::MAX);
            let hit = wizard.rows.iter().find(|(_, row)| *row == 0).unwrap().0;
            wizard
                .handle(
                    Event::Mouse(event::MouseEvent {
                        kind: MouseEventKind::Down(MouseButton::Left),
                        column: hit.x,
                        row: hit.y,
                        modifiers: event::KeyModifiers::NONE,
                    }),
                    &mut terminal,
                )
                .await
                .unwrap();
            assert_eq!(wizard.row, 0);
            assert!(render(&mut wizard, width, height).contains("P2"));
        }
    }

    #[test]
    fn sensor_notes_and_removal_reasons_remain_reviewable() {
        let (_dir, overrides) = fixture();
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        let draft = wizard.sensors.as_mut().unwrap();
        draft
            .proposal
            .removals
            .insert("old.sh".into(), "Duplicate lint command".into());
        draft
            .proposal
            .gaps
            .push("No integration test command".into());
        draft.proposal.exclusions.push("Human visual review".into());
        wizard.row = 1;
        assert!(render(&mut wizard, 120, 40).contains("Duplicate lint command"));
        wizard.row = 2;
        let notes = render(&mut wizard, 120, 40);
        assert!(
            notes.contains("No integration test command") && notes.contains("Human visual review"),
            "{notes}"
        );
        assert!(!wizard
            .actions()
            .iter()
            .any(|(_, label)| *label == "Approve and test"));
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
    fn idle_preparation_parks_and_keeps_the_current_step_and_action_visible() {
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
        assert!(screen.contains("yokai  /  prepare your run"), "{screen}");
        assert!(screen.contains("3/5  Review checks"), "{screen}");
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
        crate::write_board_fixture(&script, "#!/bin/sh\nprintf 'FROM reviewed\\n' > \"$1\"\n")
            .unwrap();
        std::fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.editor_program = Some(script.display().to_string());
        wizard.select(Step::Sandbox).unwrap();
        wizard.expanded = true;
        wizard.dockerfile = Some(("FROM base\n".into(), "FROM base\n".into()));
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
        assert_eq!(
            wizard.dockerfile.as_ref().map(|(_, body)| body.as_str()),
            Some("FROM reviewed\n")
        );
    }
}
