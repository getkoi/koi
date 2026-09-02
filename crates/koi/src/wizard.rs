//! OpenCode-style ratatui step strip for interactive `koi init` and `koi setup`
//! (ADR-0030 / ADR-0032) — one strip, two flows.
//!
//! Full-terminal panel: banner, horizontal step tabs, select / custom-text body,
//! Confirm review. Defaults are pre-filled; Esc cancels with nothing written.
//! The `Init` flow configures the volatile run prefs; the `Setup` flow scaffolds
//! the durable project home (sandbox steps) and never spawns a model fetch.

use crate::init::{build_model_choices, perm_kebab, roles_any_set, ModelChoice, Resolved};
use crate::setup::{is_agentless_stock_image, sandbox_build_command, suggested_sandbox_image_tag};
use anyhow::Result;
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
    MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::{DefaultTerminal, Frame};
use std::path::{Path, PathBuf};
use std::process::{Command as StdCommand, Stdio};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use yokai::config::{PermissionChoice, RoleOverride, RolesFileConfig, SandboxBackend};

/// Sakura mauve — DESIGN.md `--accent` (dark hours).
const ACCENT: Color = Color::Rgb(0xcb, 0xa6, 0xf7);
const BONE: Color = Color::Rgb(0xc0, 0xca, 0xf5);
const MUTED: Color = Color::Rgb(0x56, 0x5f, 0x89);
const STEEL: Color = Color::Rgb(0x41, 0x48, 0x68);
const CANVAS: Color = Color::Rgb(0x1a, 0x1b, 0x26);

const TYPE_YOUR_OWN: &str = "Type your own…";

/// Shown when `list_models` cannot reach the selected agent (missing binary,
/// spawn fail, auth fail, timeout). Keep fallback rows so init can still write.
const AGENT_NOT_FOUND: &str = "the agent was not found, install and log-in first.";

/// Cap for an in-flight model fetch. If ACP/`npx` hangs past this, the Model
/// step must still leave Loading (Claude and Codex share the Node adapter path).
const MODEL_FETCH_DEADLINE: Duration = Duration::from_secs(12);

/// Animate the loading row without blocking input. Frames cycle every 300ms.
fn loading_models_label(started: Option<Instant>, now: Instant) -> String {
    let ms = started
        .map(|s| now.saturating_duration_since(s).as_millis())
        .unwrap_or(0);
    let dots = match (ms / 300) % 4 {
        0 => "",
        1 => ".",
        2 => "..",
        _ => "...",
    };
    format!("loading models{dots}")
}

fn is_loading_models_row(label: &str) -> bool {
    label.starts_with("loading models")
}

/// Agents the init wizard offers. Keep in lockstep with `agent_command` in tori
/// (claude, cursor, opencode, codex — ADR-0003).
const WIZARD_AGENTS: &[&str] = &["claude", "cursor", "opencode", "codex"];

fn is_type_your_own(label: &str) -> bool {
    label.starts_with("Type your own")
}

fn shows_model_fetch_error(step: StepId) -> bool {
    matches!(step, StepId::Model | StepId::RoleModel(_))
}

fn empty_model_menu_message(agent: &str) -> String {
    format!("{agent} exposes no model menu over ACP — pick Custom… or leave agent default")
}

/// Map a failed model fetch to TUI copy. `Ok(())` is an empty ACP menu (agent
/// answered); `Err` is any harness/auth/timeout failure.
fn model_fetch_failure(agent: &str, result: Result<(), &str>) -> String {
    match result {
        Ok(()) => empty_model_menu_message(agent),
        Err(_) => AGENT_NOT_FOUND.to_string(),
    }
}

fn which_bin(name: &str) -> Option<PathBuf> {
    let Ok(output) = StdCommand::new("which")
        .arg(name)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
    else {
        return None;
    };
    if !output.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if path.is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    }
}

/// True when the agent's launch tool is known and missing from PATH — skip the
/// ACP wait.
fn agent_adapter_unavailable(agent: &str) -> bool {
    tori::preflight::adapter_tool(agent).is_some_and(|t| which_bin(t.program).is_none())
}

fn fetch_deadline_expired(started: Instant, now: Instant) -> bool {
    now.saturating_duration_since(started) >= MODEL_FETCH_DEADLINE
}

/// Apply an Effort-step choice: bare values → `effort` (ThoughtLevel); `key=value` →
/// `session_options` (and ThoughtLevel keys also set `effort` for back-compat).
fn apply_session_option_choice(draft: &mut Resolved, choice: &str) {
    if let Some((k, v)) = choice.split_once('=') {
        let k = k.trim();
        let v = v.trim();
        if k.eq_ignore_ascii_case("ThoughtLevel") || k.eq_ignore_ascii_case("effort") {
            draft.effort = Some(v.to_string());
            draft.session_options.remove("ThoughtLevel");
        } else {
            draft.session_options.insert(k.to_string(), v.to_string());
        }
    } else {
        draft.effort = Some(choice.to_string());
    }
}

/// Which command the strip is driving — decides the step list, banner, and
/// whether a model fetch is spawned (never for `Setup`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum WizardFlow {
    Init,
    Setup,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RoleSlot {
    Plan,
    Coder,
    Judge,
    Seal,
    Triage,
}

impl RoleSlot {
    fn all() -> [Self; 5] {
        [
            Self::Plan,
            Self::Coder,
            Self::Judge,
            Self::Seal,
            Self::Triage,
        ]
    }

    #[allow(dead_code)]
    fn as_str(self) -> &'static str {
        match self {
            Self::Plan => "plan",
            Self::Coder => "coder",
            Self::Judge => "judge",
            Self::Seal => "seal",
            Self::Triage => "triage",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StepId {
    Agent,
    Model,
    Effort,
    Permission,
    Sandbox,
    Backend,
    Image,
    BuildIters,
    BuildJudge,
    Recovery,
    Swarm,
    SwarmWorkers,
    RoleOverrides,
    RoleAgent(RoleSlot),
    RoleModel(RoleSlot),
    RoleEffort(RoleSlot),
    Confirm,
}

impl StepId {
    fn title(self) -> &'static str {
        match self {
            Self::Agent => "Agent",
            Self::Model => "Model",
            Self::Effort => "Effort",
            Self::Permission => "Permission",
            Self::Sandbox => "Sandbox",
            Self::Backend => "Backend",
            Self::Image => "Image",
            Self::BuildIters => "Build iters",
            Self::BuildJudge => "Build judge",
            Self::Recovery => "Recovery",
            Self::Swarm => "Swarm",
            Self::SwarmWorkers => "Swarm workers",
            Self::RoleOverrides => "Role overrides",
            Self::RoleAgent(RoleSlot::Plan) => "Plan agent",
            Self::RoleAgent(RoleSlot::Coder) => "Coder agent",
            Self::RoleAgent(RoleSlot::Judge) => "Judge agent",
            Self::RoleAgent(RoleSlot::Seal) => "Seal agent",
            Self::RoleAgent(RoleSlot::Triage) => "Triage agent",
            Self::RoleModel(RoleSlot::Plan) => "Plan model",
            Self::RoleModel(RoleSlot::Coder) => "Coder model",
            Self::RoleModel(RoleSlot::Judge) => "Judge model",
            Self::RoleModel(RoleSlot::Seal) => "Seal model",
            Self::RoleModel(RoleSlot::Triage) => "Triage model",
            Self::RoleEffort(RoleSlot::Plan) => "Plan effort",
            Self::RoleEffort(RoleSlot::Coder) => "Coder effort",
            Self::RoleEffort(RoleSlot::Judge) => "Judge effort",
            Self::RoleEffort(RoleSlot::Seal) => "Seal effort",
            Self::RoleEffort(RoleSlot::Triage) => "Triage effort",
            Self::Confirm => "Confirm",
        }
    }
}

enum ModelFetch {
    Loading,
    Ready(Vec<ModelChoice>),
    /// Agent unreachable or empty menu — select-first + Custom… only.
    Failed(String),
}

struct OptionRow {
    label: String,
    detail: Option<String>,
}

enum BodyMode {
    Select,
    /// Inline free-text edit; `Esc` cancels back to select.
    TextEdit {
        buffer: String,
        for_step: StepId,
    },
}

struct Wizard {
    flow: WizardFlow,
    draft: Resolved,
    repo: PathBuf,
    steps: Vec<StepId>,
    step_idx: usize,
    option_idx: usize,
    /// Vertical scroll for the Confirm review (and tall status panes).
    body_scroll: u16,
    mode: BodyMode,
    model_fetch: ModelFetch,
    /// Agent the current [`Self::model_fetch`] / session-options menu targets.
    model_fetch_agent: String,
    /// Non-Model ACP session options discovered with the model menu (ADR-0033).
    session_options_menu: Vec<tori::SessionOptionInfo>,
    model_gen: u64,
    model_tx: mpsc::UnboundedSender<ModelMsg>,
    model_rx: mpsc::UnboundedReceiver<ModelMsg>,
    /// In-flight ACP model/session-options fetch — aborted on exit so init cannot hang.
    fetch_task: Option<tokio::task::JoinHandle<()>>,
    /// When the current Loading fetch started; `None` when not Loading.
    fetch_started: Option<Instant>,
    status: Option<String>,
    /// Last known list viewport height (rows) — used for PageUp/PageDown.
    list_viewport_rows: u16,
    /// Persisted so scroll offset survives frames (needed for click hit-testing).
    list_state: ListState,
    /// Hit targets from the last draw — mouse routing.
    hits: HitMap,
}

#[derive(Default, Clone)]
struct HitMap {
    tabs: Rect,
    /// Absolute terminal columns: [x0, x1) → step index.
    tab_hits: Vec<(u16, u16, usize)>,
    /// Option list viewport (absolute).
    list: Rect,
    /// Body content area (list / confirm / text edit).
    body: Rect,
    /// Row height per option (1 or 2) for mapping click Y → option index.
    option_heights: Vec<u16>,
}

fn rect_contains(r: Rect, col: u16, row: u16) -> bool {
    col >= r.x
        && col < r.x.saturating_add(r.width)
        && row >= r.y
        && row < r.y.saturating_add(r.height)
}

struct ModelMsg {
    gen: u64,
    result: Result<tori::ModelMenu, String>,
    session_options: Result<tori::SessionOptionsMenu, String>,
}

/// Run the interactive stepper for `koi init`. `None` = user cancelled (Esc).
pub async fn run_init(defaults: &Resolved, repo: &Path) -> Result<Option<Resolved>> {
    run_flow(WizardFlow::Init, defaults, repo).await
}

/// Run the interactive stepper for `koi setup`. `None` = user cancelled (Esc).
pub async fn run_setup(defaults: &Resolved, repo: &Path) -> Result<Option<Resolved>> {
    run_flow(WizardFlow::Setup, defaults, repo).await
}

async fn run_flow(flow: WizardFlow, defaults: &Resolved, repo: &Path) -> Result<Option<Resolved>> {
    let mut draft = defaults.clone();
    if draft.sandbox_enabled && draft.sandbox_image.trim().is_empty() {
        draft.sandbox_image = suggested_sandbox_image_tag(repo);
    }

    let (model_tx, model_rx) = mpsc::unbounded_channel();
    let model_fetch_agent = draft.agent.clone();
    let mut w = Wizard {
        flow,
        draft,
        repo: repo.to_path_buf(),
        steps: Vec::new(),
        step_idx: 0,
        option_idx: 0,
        body_scroll: 0,
        mode: BodyMode::Select,
        // Setup has no Model step; park fetch so the first paint is a no-op.
        model_fetch: match flow {
            WizardFlow::Init => ModelFetch::Loading,
            WizardFlow::Setup => ModelFetch::Failed("not used".into()),
        },
        model_fetch_agent,
        session_options_menu: Vec::new(),
        model_gen: 0,
        model_tx,
        model_rx,
        fetch_task: None,
        fetch_started: None,
        status: None,
        list_viewport_rows: 8,
        list_state: ListState::default(),
        hits: HitMap::default(),
    };
    w.rebuild_steps(None);
    if flow == WizardFlow::Init {
        // Setup must never open an agent session — the fetch is init-only.
        w.start_model_fetch();
    }

    let mut terminal = ratatui::init();
    execute!(std::io::stdout(), EnableMouseCapture)?;
    let outcome = w.event_loop(&mut terminal).await;
    // Kill any still-running ACP list_models / list_session_options so #[tokio::main]
    // does not wait on the agent child after we print success / cancel.
    w.abort_model_fetch().await;
    let _ = execute!(std::io::stdout(), DisableMouseCapture);
    ratatui::restore();
    outcome
}

impl Wizard {
    fn rebuild_steps(&mut self, prefer: Option<StepId>) {
        let mut steps = match self.flow {
            WizardFlow::Init => {
                let mut s = vec![
                    StepId::Agent,
                    StepId::Model,
                    StepId::Effort,
                    StepId::Permission,
                    StepId::BuildIters,
                    StepId::BuildJudge,
                    StepId::Recovery,
                    StepId::Swarm,
                ];
                if self.draft.swarm_enabled {
                    s.push(StepId::SwarmWorkers);
                }
                s.push(StepId::RoleOverrides);
                if self.draft.role_overrides_enabled {
                    for slot in RoleSlot::all() {
                        s.push(StepId::RoleAgent(slot));
                        s.push(StepId::RoleModel(slot));
                        s.push(StepId::RoleEffort(slot));
                    }
                }
                s
            }
            WizardFlow::Setup => {
                let mut s = vec![StepId::Sandbox];
                if self.draft.sandbox_enabled {
                    s.push(StepId::Backend);
                    s.push(StepId::Image);
                }
                s
            }
        };
        steps.push(StepId::Confirm);

        let want = prefer.or_else(|| self.steps.get(self.step_idx).copied());
        self.steps = steps;
        self.step_idx = want
            .and_then(|id| self.steps.iter().position(|&s| s == id))
            .unwrap_or_else(|| self.steps.len().saturating_sub(1).min(self.step_idx));
        self.clamp_option_idx();
    }

    fn current_step(&self) -> StepId {
        self.steps[self.step_idx]
    }

    fn role_override(&self, slot: RoleSlot) -> Option<&RoleOverride> {
        match slot {
            RoleSlot::Plan => self.draft.roles.plan.as_ref(),
            RoleSlot::Coder => self.draft.roles.coder.as_ref(),
            RoleSlot::Judge => self.draft.roles.judge.as_ref(),
            RoleSlot::Seal => self.draft.roles.seal.as_ref(),
            RoleSlot::Triage => self.draft.roles.triage.as_ref(),
        }
    }

    fn role_override_mut(&mut self, slot: RoleSlot) -> &mut Option<RoleOverride> {
        match slot {
            RoleSlot::Plan => &mut self.draft.roles.plan,
            RoleSlot::Coder => &mut self.draft.roles.coder,
            RoleSlot::Judge => &mut self.draft.roles.judge,
            RoleSlot::Seal => &mut self.draft.roles.seal,
            RoleSlot::Triage => &mut self.draft.roles.triage,
        }
    }

    fn ensure_role_override(&mut self, slot: RoleSlot) -> &mut RoleOverride {
        self.role_override_mut(slot)
            .get_or_insert_with(RoleOverride::default)
    }

    fn effective_role_agent(&self, slot: RoleSlot) -> &str {
        self.role_override(slot)
            .and_then(|o| o.agent.as_deref())
            .unwrap_or(self.draft.agent.as_str())
    }

    fn start_model_fetch(&mut self) {
        self.start_model_fetch_for(self.draft.agent.clone());
    }

    fn start_model_fetch_for(&mut self, agent: String) {
        if self.model_fetch_agent == agent
            && !matches!(
                self.model_fetch,
                ModelFetch::Loading | ModelFetch::Failed(_)
            )
        {
            // Already have a Ready menu for this agent.
            if matches!(self.model_fetch, ModelFetch::Ready(_)) {
                return;
            }
        }
        if let Some(prev) = self.fetch_task.take() {
            prev.abort();
        }
        self.model_gen += 1;
        let gen = self.model_gen;
        self.model_fetch_agent = agent.clone();
        self.session_options_menu.clear();
        if agent_adapter_unavailable(&agent) {
            self.fetch_started = None;
            self.model_fetch = ModelFetch::Failed(AGENT_NOT_FOUND.to_string());
            if shows_model_fetch_error(self.current_step()) {
                self.option_idx = 0;
            }
            return;
        }
        self.model_fetch = ModelFetch::Loading;
        self.fetch_started = Some(Instant::now());
        let repo = self.repo.clone();
        let tx = self.model_tx.clone();
        self.fetch_task = Some(tokio::spawn(async move {
            let timed = tokio::time::timeout(MODEL_FETCH_DEADLINE, async {
                let result = tori::list_models(&agent, &repo)
                    .await
                    .map_err(|e| e.to_string());
                let session_options = if result.is_ok() {
                    tori::list_session_options(&agent, &repo)
                        .await
                        .map_err(|e| e.to_string())
                } else {
                    Err("skipped".into())
                };
                (result, session_options)
            })
            .await;
            let (result, session_options) = match timed {
                Ok(pair) => pair,
                Err(_) => (
                    Err("listing models timed out".into()),
                    Err("skipped".into()),
                ),
            };
            let _ = tx.send(ModelMsg {
                gen,
                result,
                session_options,
            });
        }));
    }

    fn expire_stale_model_fetch(&mut self) {
        if !matches!(self.model_fetch, ModelFetch::Loading) {
            return;
        }
        let Some(started) = self.fetch_started else {
            return;
        };
        if !fetch_deadline_expired(started, Instant::now()) {
            return;
        }
        self.fail_model_fetch_unavailable();
    }

    /// Leave Loading without waiting on a hung adapter child.
    fn fail_model_fetch_unavailable(&mut self) {
        self.model_gen = self.model_gen.saturating_add(1);
        if let Some(handle) = self.fetch_task.take() {
            handle.abort();
        }
        self.fetch_started = None;
        self.model_fetch = ModelFetch::Failed(AGENT_NOT_FOUND.to_string());
        if shows_model_fetch_error(self.current_step()) {
            self.option_idx = 0;
        }
    }

    /// Abort any in-flight ACP model fetch and wait briefly for ChildGuard drop/kill.
    async fn abort_model_fetch(&mut self) {
        self.model_gen = self.model_gen.saturating_add(1);
        self.fetch_started = None;
        if let Some(handle) = self.fetch_task.take() {
            handle.abort();
            let _ = tokio::time::timeout(Duration::from_millis(500), handle).await;
        }
    }

    fn ensure_role_model_fetch(&mut self, slot: RoleSlot) {
        let agent = self.effective_role_agent(slot).to_string();
        if self.model_fetch_agent != agent || matches!(self.model_fetch, ModelFetch::Failed(_)) {
            self.start_model_fetch_for(agent);
        } else if matches!(self.model_fetch, ModelFetch::Loading) {
            // in flight
        } else if !matches!(self.model_fetch, ModelFetch::Ready(_)) {
            self.start_model_fetch_for(agent);
        }
    }

    fn prune_empty_role(&mut self, slot: RoleSlot) {
        let empty = self
            .role_override(slot)
            .is_none_or(|o| o.agent.is_none() && o.model.is_none() && o.effort.is_none());
        if empty {
            *self.role_override_mut(slot) = None;
        }
    }

    fn apply_model_msg(&mut self, msg: ModelMsg) {
        if msg.gen != self.model_gen {
            return;
        }
        self.fetch_started = None;
        self.fetch_task = None;
        match msg.session_options {
            Ok(menu) => self.session_options_menu = menu.options,
            Err(_) => self.session_options_menu.clear(),
        }
        match msg.result {
            Ok(menu) if !menu.models.is_empty() => {
                let (choices, start) = build_model_choices(&menu, self.draft.model.as_deref());
                self.model_fetch = ModelFetch::Ready(choices);
                if self.current_step() == StepId::Model {
                    self.option_idx = start;
                }
            }
            Ok(_) => {
                self.model_fetch =
                    ModelFetch::Failed(model_fetch_failure(&self.draft.agent, Ok(())));
                if shows_model_fetch_error(self.current_step()) {
                    self.option_idx = 0;
                }
            }
            Err(_) => {
                self.model_fetch =
                    ModelFetch::Failed(model_fetch_failure(&self.draft.agent, Err("unavailable")));
                if shows_model_fetch_error(self.current_step()) {
                    self.option_idx = 0;
                }
            }
        }
    }

    fn options_for(&self, step: StepId) -> Vec<OptionRow> {
        match step {
            StepId::Agent => WIZARD_AGENTS
                .iter()
                .copied()
                .map(|a| OptionRow {
                    label: a.to_string(),
                    detail: None,
                })
                .collect(),
            StepId::Model => match &self.model_fetch {
                ModelFetch::Loading => {
                    let mut rows = vec![
                        OptionRow {
                            label: loading_models_label(self.fetch_started, Instant::now()),
                            detail: Some("tabs stay live · pick default below to continue".into()),
                        },
                        OptionRow {
                            label: "(agent default)".into(),
                            detail: Some("skip the wait; leave model unset".into()),
                        },
                    ];
                    if let Some(ref m) = self.draft.model {
                        rows.push(OptionRow {
                            label: m.clone(),
                            detail: Some("current".into()),
                        });
                    }
                    rows.push(OptionRow {
                        label: TYPE_YOUR_OWN.into(),
                        detail: Some("opaque model id".into()),
                    });
                    rows
                }
                ModelFetch::Ready(choices) => {
                    let mut rows: Vec<OptionRow> = choices
                        .iter()
                        .map(|c| OptionRow {
                            label: c.label.clone(),
                            detail: None,
                        })
                        .collect();
                    // Keep a typed-in id visible when it isn't on the agent menu.
                    if let Some(ref m) = self.draft.model {
                        let on_menu = choices.iter().any(|c| c.id.as_deref() == Some(m.as_str()));
                        if !on_menu {
                            rows.push(OptionRow {
                                label: m.clone(),
                                detail: Some("custom".into()),
                            });
                        }
                    }
                    rows.push(OptionRow {
                        label: TYPE_YOUR_OWN.into(),
                        detail: Some("opaque model id".into()),
                    });
                    rows
                }
                ModelFetch::Failed(_) => {
                    let mut rows = vec![OptionRow {
                        label: "(agent default)".into(),
                        detail: Some("leave model unset".into()),
                    }];
                    if let Some(ref m) = self.draft.model {
                        rows.push(OptionRow {
                            label: m.clone(),
                            detail: Some("current".into()),
                        });
                    }
                    rows.push(OptionRow {
                        label: TYPE_YOUR_OWN.into(),
                        detail: Some("opaque model id".into()),
                    });
                    rows
                }
            },
            StepId::Effort => {
                let mut rows = vec![OptionRow {
                    label: "(agent default)".into(),
                    detail: Some("leave session options unset".into()),
                }];
                // Prefer ThoughtLevel values when the agent offers them; otherwise
                // surface other discovered selects/booleans (Cursor reasoning/fast).
                let thought = self.session_options_menu.iter().find(|o| {
                    o.category
                        .as_deref()
                        .is_some_and(|c| c.eq_ignore_ascii_case("ThoughtLevel"))
                        || o.name.to_ascii_lowercase().contains("thought")
                        || o.name.to_ascii_lowercase().contains("effort")
                });
                if let Some(opt) = thought {
                    for v in &opt.values {
                        rows.push(OptionRow {
                            label: v.clone(),
                            detail: Some(format!("ThoughtLevel · {}", opt.name)),
                        });
                    }
                } else {
                    for opt in &self.session_options_menu {
                        let key = opt.category.clone().unwrap_or_else(|| opt.id.clone());
                        for v in &opt.values {
                            rows.push(OptionRow {
                                label: format!("{key}={v}"),
                                detail: Some(opt.name.clone()),
                            });
                        }
                    }
                }
                if let Some(ref e) = self.draft.effort {
                    if !rows.iter().any(|r| r.label == *e) {
                        rows.push(OptionRow {
                            label: e.clone(),
                            detail: Some("current effort".into()),
                        });
                    }
                }
                for (k, v) in &self.draft.session_options {
                    let label = format!("{k}={v}");
                    if !rows.iter().any(|r| r.label == label) {
                        rows.push(OptionRow {
                            label,
                            detail: Some("current session option".into()),
                        });
                    }
                }
                rows.push(OptionRow {
                    label: TYPE_YOUR_OWN.into(),
                    detail: Some("ThoughtLevel value, or key=value (e.g. fast=true)".into()),
                });
                rows
            }
            StepId::Permission => vec![
                OptionRow {
                    label: "approve-all".into(),
                    detail: Some("auto-approve everything (unattended default)".into()),
                },
                OptionRow {
                    label: "approve-reads".into(),
                    detail: Some("approve reads, deny writes".into()),
                },
                OptionRow {
                    label: "deny-all".into(),
                    detail: Some("a dry run".into()),
                },
            ],
            StepId::Sandbox => vec![
                OptionRow {
                    label: "No".into(),
                    detail: Some("run on the host (default)".into()),
                },
                OptionRow {
                    label: "Yes".into(),
                    detail: Some("isolate agent + supervisor in a Linux VM".into()),
                },
            ],
            StepId::Backend => vec![
                OptionRow {
                    label: "docker".into(),
                    detail: Some("Docker Sandboxes (`sbx`)".into()),
                },
                OptionRow {
                    label: "apple".into(),
                    detail: Some("Apple Container (macOS 26 + Apple silicon)".into()),
                },
            ],
            StepId::Image => {
                let suggested = suggested_sandbox_image_tag(&self.repo);
                let mut rows = vec![OptionRow {
                    label: suggested.clone(),
                    detail: Some("recommended".into()),
                }];
                if !self.draft.sandbox_image.is_empty() && self.draft.sandbox_image != suggested {
                    rows.push(OptionRow {
                        label: self.draft.sandbox_image.clone(),
                        detail: Some("current".into()),
                    });
                }
                rows.push(OptionRow {
                    label: TYPE_YOUR_OWN.into(),
                    detail: Some(sandbox_build_command(
                        self.draft.sandbox_backend,
                        &suggested,
                    )),
                });
                rows
            }
            StepId::BuildIters => {
                let mut rows = vec![OptionRow {
                    label: "∞".into(),
                    detail: Some("unlimited until sensors converge".into()),
                }];
                for n in [1u32, 2, 3, 5] {
                    rows.push(OptionRow {
                        label: n.to_string(),
                        detail: None,
                    });
                }
                if let Some(n) = self.draft.max_iters {
                    if ![1, 2, 3, 5].contains(&n) {
                        rows.push(OptionRow {
                            label: n.to_string(),
                            detail: Some("current".into()),
                        });
                    }
                }
                rows.push(OptionRow {
                    label: TYPE_YOUR_OWN.into(),
                    detail: Some("positive integer".into()),
                });
                rows
            }
            StepId::BuildJudge => vec![
                OptionRow {
                    label: "Yes".into(),
                    detail: Some("advisory review judge each iteration".into()),
                },
                OptionRow {
                    label: "No".into(),
                    detail: Some("skip the judge".into()),
                },
            ],
            StepId::Recovery => vec![
                OptionRow {
                    label: "Yes".into(),
                    detail: Some(
                        "repair + saves; sensors + git still declare done. No halts immediately."
                            .into(),
                    ),
                },
                OptionRow {
                    label: "No".into(),
                    detail: Some("halt immediately on a contract or Build miss".into()),
                },
            ],
            StepId::Swarm => vec![
                OptionRow {
                    label: "No".into(),
                    detail: Some(
                        "every phase stays a single coder, even if tagged [swarm] (default)".into(),
                    ),
                },
                OptionRow {
                    label: "Yes".into(),
                    detail: Some("honor [swarm] phases: split → parallel workers → merge".into()),
                },
            ],
            StepId::SwarmWorkers => {
                let mut rows = Vec::new();
                for n in [2u32, 4, 8] {
                    rows.push(OptionRow {
                        label: n.to_string(),
                        detail: Some(if n == yokai::config::DEFAULT_MAX_WORKERS {
                            "item cap and concurrency (default)".into()
                        } else {
                            "item cap and concurrency".into()
                        }),
                    });
                }
                let n = self.draft.swarm_max_workers;
                if ![2, 4, 8].contains(&n) {
                    rows.push(OptionRow {
                        label: n.to_string(),
                        detail: Some("current".into()),
                    });
                }
                rows.push(OptionRow {
                    label: TYPE_YOUR_OWN.into(),
                    detail: Some("positive integer; over-cap is a Build miss".into()),
                });
                rows
            }
            StepId::RoleOverrides => vec![
                OptionRow {
                    label: "No".into(),
                    detail: Some("one agent + model for every turn (default)".into()),
                },
                OptionRow {
                    label: "Yes".into(),
                    detail: Some("advanced: per-role agent / model / effort".into()),
                },
            ],
            StepId::RoleAgent(slot) => {
                let mut rows = vec![OptionRow {
                    label: "Inherit".into(),
                    detail: Some(format!("use run default ({})", self.draft.agent)),
                }];
                for a in WIZARD_AGENTS {
                    rows.push(OptionRow {
                        label: (*a).to_string(),
                        detail: None,
                    });
                }
                let _ = slot;
                rows
            }
            StepId::RoleModel(slot) => {
                let want = self.role_override(slot).and_then(|o| o.model.as_deref());
                match &self.model_fetch {
                    ModelFetch::Loading => vec![
                        OptionRow {
                            label: "Inherit".into(),
                            detail: Some("omit model for this role · available now".into()),
                        },
                        OptionRow {
                            label: loading_models_label(self.fetch_started, Instant::now()),
                            detail: Some(format!("for {}", self.effective_role_agent(slot))),
                        },
                        OptionRow {
                            label: TYPE_YOUR_OWN.into(),
                            detail: Some("opaque model id".into()),
                        },
                    ],
                    ModelFetch::Ready(choices) => {
                        let mut rows = vec![OptionRow {
                            label: "Inherit".into(),
                            detail: Some("omit model for this role".into()),
                        }];
                        for c in choices {
                            if c.id.is_none() {
                                continue; // skip top-level "(agent default)" — Inherit covers omit
                            }
                            rows.push(OptionRow {
                                label: c.label.clone(),
                                detail: None,
                            });
                        }
                        if let Some(m) = want {
                            let on_menu = choices.iter().any(|c| c.id.as_deref() == Some(m));
                            if !on_menu {
                                rows.push(OptionRow {
                                    label: m.to_string(),
                                    detail: Some("custom".into()),
                                });
                            }
                        }
                        rows.push(OptionRow {
                            label: TYPE_YOUR_OWN.into(),
                            detail: Some("opaque model id".into()),
                        });
                        rows
                    }
                    ModelFetch::Failed(_) => {
                        let mut rows = vec![OptionRow {
                            label: "Inherit".into(),
                            detail: Some("omit model for this role".into()),
                        }];
                        if let Some(m) = want {
                            rows.push(OptionRow {
                                label: m.to_string(),
                                detail: Some("current".into()),
                            });
                        }
                        rows.push(OptionRow {
                            label: TYPE_YOUR_OWN.into(),
                            detail: Some("opaque model id".into()),
                        });
                        rows
                    }
                }
            }
            StepId::RoleEffort(slot) => {
                let mut rows = vec![OptionRow {
                    label: "Inherit".into(),
                    detail: Some("omit effort for this role".into()),
                }];
                let thought = self.session_options_menu.iter().find(|o| {
                    o.category
                        .as_deref()
                        .is_some_and(|c| c.eq_ignore_ascii_case("ThoughtLevel"))
                        || o.name.to_ascii_lowercase().contains("thought")
                        || o.name.to_ascii_lowercase().contains("effort")
                });
                if let Some(opt) = thought {
                    for v in &opt.values {
                        rows.push(OptionRow {
                            label: v.clone(),
                            detail: Some(format!("ThoughtLevel · {}", opt.name)),
                        });
                    }
                }
                if let Some(e) = self.role_override(slot).and_then(|o| o.effort.as_deref()) {
                    if !rows.iter().any(|r| r.label == e) {
                        rows.push(OptionRow {
                            label: e.to_string(),
                            detail: Some("current".into()),
                        });
                    }
                }
                rows.push(OptionRow {
                    label: TYPE_YOUR_OWN.into(),
                    detail: Some("ThoughtLevel value".into()),
                });
                rows
            }
            StepId::Confirm => Vec::new(),
        }
    }

    fn selected_option_idx(&self, step: StepId) -> usize {
        let opts = self.options_for(step);
        match step {
            StepId::Agent => opts
                .iter()
                .position(|o| o.label == self.draft.agent)
                .unwrap_or(0),
            StepId::Model => match &self.model_fetch {
                // Land on "(agent default)" (or the current id) so Enter
                // continues while the fetch is still in flight.
                ModelFetch::Loading => {
                    if self.draft.model.is_some() {
                        2
                    } else {
                        1
                    }
                }
                ModelFetch::Ready(choices) => {
                    if let Some(ref m) = self.draft.model {
                        if let Some(i) = choices
                            .iter()
                            .position(|c| c.id.as_deref() == Some(m.as_str()))
                        {
                            return i;
                        }
                        // Orphan custom sits right after the menu entries.
                        return choices.len();
                    }
                    0
                }
                ModelFetch::Failed(_) => {
                    if self.draft.model.is_none() {
                        0
                    } else {
                        1
                    }
                }
            },
            StepId::Effort => {
                if self.draft.effort.is_none() {
                    0
                } else {
                    1
                }
            }
            StepId::Permission => match self.draft.permission {
                PermissionChoice::ApproveAll => 0,
                PermissionChoice::ApproveReads => 1,
                PermissionChoice::DenyAll => 2,
            },
            StepId::Sandbox => {
                if self.draft.sandbox_enabled {
                    1
                } else {
                    0
                }
            }
            StepId::Backend => match self.draft.sandbox_backend {
                SandboxBackend::Docker => 0,
                SandboxBackend::Apple => 1,
            },
            StepId::Image => {
                let suggested = suggested_sandbox_image_tag(&self.repo);
                if self.draft.sandbox_image == suggested || self.draft.sandbox_image.is_empty() {
                    0
                } else {
                    1
                }
            }
            StepId::BuildIters => {
                let opts = self.options_for(StepId::BuildIters);
                match self.draft.max_iters {
                    None => 0,
                    Some(n) => opts
                        .iter()
                        .position(|r| r.label == n.to_string())
                        .unwrap_or(0),
                }
            }
            StepId::BuildJudge => {
                if self.draft.build_judge {
                    0
                } else {
                    1
                }
            }
            StepId::Recovery => {
                if self.draft.recovery {
                    0
                } else {
                    1
                }
            }
            StepId::Swarm => {
                if self.draft.swarm_enabled {
                    1
                } else {
                    0
                }
            }
            StepId::SwarmWorkers => {
                let opts = self.options_for(StepId::SwarmWorkers);
                opts.iter()
                    .position(|r| r.label == self.draft.swarm_max_workers.to_string())
                    .unwrap_or(0)
            }
            StepId::RoleOverrides => {
                if self.draft.role_overrides_enabled {
                    1
                } else {
                    0
                }
            }
            StepId::RoleAgent(slot) => {
                match self.role_override(slot).and_then(|o| o.agent.as_deref()) {
                    None => 0,
                    Some(a) => WIZARD_AGENTS
                        .iter()
                        .position(|&x| x == a)
                        .map(|i| i + 1)
                        .unwrap_or(0),
                }
            }
            StepId::RoleModel(slot) => {
                let want = self.role_override(slot).and_then(|o| o.model.as_deref());
                match (&self.model_fetch, want) {
                    (_, None) => 0,
                    (ModelFetch::Ready(choices), Some(m)) => {
                        let mut idx = 1usize; // after Inherit
                        for c in choices {
                            if c.id.is_none() {
                                continue;
                            }
                            if c.id.as_deref() == Some(m) {
                                return idx;
                            }
                            idx += 1;
                        }
                        0
                    }
                    _ => 0,
                }
            }
            StepId::RoleEffort(slot) => {
                match self.role_override(slot).and_then(|o| o.effort.as_deref()) {
                    None => 0,
                    Some(_) => 1,
                }
            }
            StepId::Confirm => 0,
        }
    }

    fn clamp_option_idx(&mut self) {
        let step = self.current_step();
        if step == StepId::Confirm {
            self.option_idx = 0;
            return;
        }
        let n = self.options_for(step).len().max(1);
        if self.option_idx >= n {
            self.option_idx = n - 1;
        }
    }

    fn sync_option_cursor_to_draft(&mut self) {
        let step = self.current_step();
        if let StepId::RoleModel(slot) | StepId::RoleEffort(slot) = step {
            self.ensure_role_model_fetch(slot);
        }
        if step != StepId::Confirm {
            self.option_idx = self.selected_option_idx(step);
        }
        self.clamp_option_idx();
    }

    fn question_for(&self, step: StepId) -> (&'static str, &'static str) {
        match step {
            StepId::Agent => (
                "Agent — which coding tool should the driver drive?",
                "it does the actual work; configure authentication before running",
            ),
            StepId::Model => (
                "Model — pick from what the agent offers",
                "context window shown when available; (agent default) leaves it unset",
            ),
            StepId::Effort => (
                "Session options",
                "ThoughtLevel / reasoning / fast — discovered from the agent over ACP",
            ),
            StepId::Permission => (
                "Permission — how much may the agent do unattended?",
                "the safety net is sensors + git, not per-action prompts",
            ),
            StepId::Sandbox => (
                "Run yokai inside a sandbox?",
                "isolates the agent + supervisor in a Linux VM; default is host",
            ),
            StepId::Backend => (
                "Sandbox backend — which engine?",
                "docker is the default; apple uses repo-owned OCI images",
            ),
            StepId::Image => (
                "Sandbox OCI image — tag built from .koi/Dockerfile.sandbox?",
                "repo-owned template; stock bases without an agent CLI will fail preflight",
            ),
            StepId::BuildIters => (
                "Build: how many coder iterations before the loop stops?",
                "∞ is unlimited; a number caps the Budget. 0 is not unlimited.",
            ),
            StepId::BuildJudge => (
                "Build: run the advisory review judge each iteration?",
                "read-only reviewer; never bypasses sensors",
            ),
            StepId::Recovery => (
                "Recovery — when a phase would halt, diagnose, fix the run, and continue?",
                "repair + saves; sensors + git still declare done. No halts immediately.",
            ),
            StepId::Swarm => (
                "Swarm — allow fan-out on phases tagged [swarm]?",
                "off by default; refine picks [plain] or [swarm] per phase",
            ),
            StepId::SwarmWorkers => (
                "Swarm — how many work items / concurrent workers?",
                "cap is both the item list and concurrency; over the cap is a Build miss",
            ),
            StepId::RoleOverrides => (
                "Advanced: per-role agent / model / effort overrides?",
                "default path stays one agent · one model; Yes walks plan/coder/judge/seal/triage",
            ),
            StepId::RoleAgent(slot) => (
                match slot {
                    RoleSlot::Plan => "Plan role — which agent?",
                    RoleSlot::Coder => "Coder role — which agent?",
                    RoleSlot::Judge => "Judge role — which agent?",
                    RoleSlot::Seal => "Seal role — which agent?",
                    RoleSlot::Triage => "Triage role — which agent?",
                },
                "Inherit keeps the run default; a different agent does not carry the previous model",
            ),
            StepId::RoleModel(slot) => (
                match slot {
                    RoleSlot::Plan => "Plan role — which model?",
                    RoleSlot::Coder => "Coder role — which model?",
                    RoleSlot::Judge => "Judge role — which model?",
                    RoleSlot::Seal => "Seal role — which model?",
                    RoleSlot::Triage => "Triage role — which model?",
                },
                "Inherit omits the field; menu is fetched for this role's agent",
            ),
            StepId::RoleEffort(slot) => (
                match slot {
                    RoleSlot::Plan => "Plan role — effort / ThoughtLevel?",
                    RoleSlot::Coder => "Coder role — effort / ThoughtLevel?",
                    RoleSlot::Judge => "Judge role — effort / ThoughtLevel?",
                    RoleSlot::Seal => "Seal role — effort / ThoughtLevel?",
                    RoleSlot::Triage => "Triage role — effort / ThoughtLevel?",
                },
                "Inherit omits the field; skipped when the agent has no ThoughtLevel",
            ),
            StepId::Confirm => (
                "Review",
                "Enter writes config; Esc dismisses without writing",
            ),
        }
    }

    fn apply_selection(&mut self) -> ApplyResult {
        let step = self.current_step();
        if step == StepId::Confirm {
            if let Err(msg) = self.validate_draft() {
                self.status = Some(msg);
                return ApplyResult::Stay;
            }
            return ApplyResult::Done;
        }

        let opts = self.options_for(step);
        let Some(row) = opts.get(self.option_idx) else {
            return ApplyResult::Stay;
        };

        if is_type_your_own(&row.label) {
            // Start empty so it's obvious we're editing; prior value stays in the draft until commit.
            self.mode = BodyMode::TextEdit {
                buffer: String::new(),
                for_step: step,
            };
            self.status = None;
            return ApplyResult::Stay;
        }

        if is_loading_models_row(&row.label) {
            return ApplyResult::Stay;
        }

        match step {
            StepId::Agent => {
                let prev = self.draft.agent.clone();
                self.draft.agent = row.label.clone();
                if self.draft.agent != prev {
                    self.draft.model = None;
                    self.start_model_fetch();
                }
            }
            StepId::Model => match &self.model_fetch {
                ModelFetch::Ready(choices) => {
                    if let Some(c) = choices.get(self.option_idx) {
                        self.draft.model = c.id.clone();
                    } else if row.label == "(agent default)" {
                        self.draft.model = None;
                    } else if !is_type_your_own(&row.label) {
                        // Orphan / custom id row (not on the agent menu).
                        self.draft.model = Some(row.label.clone());
                    }
                }
                ModelFetch::Failed(_) | ModelFetch::Loading => {
                    if row.label == "(agent default)" {
                        self.draft.model = None;
                    } else if !is_type_your_own(&row.label) {
                        self.draft.model = Some(row.label.clone());
                    }
                }
            },
            StepId::Effort => {
                if row.label == "(agent default)" {
                    self.draft.effort = None;
                    self.draft.session_options.clear();
                } else if !is_type_your_own(&row.label) {
                    apply_session_option_choice(&mut self.draft, &row.label);
                }
            }
            StepId::Permission => {
                self.draft.permission = match row.label.as_str() {
                    "approve-reads" => PermissionChoice::ApproveReads,
                    "deny-all" => PermissionChoice::DenyAll,
                    _ => PermissionChoice::ApproveAll,
                };
            }
            StepId::Sandbox => {
                let enabled = row.label == "Yes";
                let prev = self.draft.sandbox_enabled;
                self.draft.sandbox_enabled = enabled;
                if enabled && self.draft.sandbox_image.trim().is_empty() {
                    self.draft.sandbox_image = suggested_sandbox_image_tag(&self.repo);
                }
                if enabled != prev {
                    self.rebuild_steps(Some(StepId::Sandbox));
                }
            }
            StepId::Backend => {
                self.draft.sandbox_backend = if row.label == "apple" {
                    SandboxBackend::Apple
                } else {
                    SandboxBackend::Docker
                };
            }
            StepId::Image => {
                self.draft.sandbox_image = row.label.clone();
                if is_agentless_stock_image(&self.draft.sandbox_image) {
                    self.status = Some(format!(
                        "warning: `{}` looks like a stock base without a coding agent",
                        self.draft.sandbox_image
                    ));
                } else {
                    self.status = None;
                }
            }
            StepId::BuildIters => {
                if row.label == "∞" {
                    self.draft.max_iters = None;
                } else if let Ok(n) = row.label.parse::<u32>() {
                    self.draft.max_iters = Some(n.max(1));
                }
            }
            StepId::BuildJudge => {
                self.draft.build_judge = row.label == "Yes";
            }
            StepId::Recovery => {
                self.draft.recovery = row.label == "Yes";
            }
            StepId::Swarm => {
                let enabled = row.label == "Yes";
                let prev = self.draft.swarm_enabled;
                self.draft.swarm_enabled = enabled;
                if enabled && self.draft.swarm_max_workers == 0 {
                    self.draft.swarm_max_workers = yokai::config::DEFAULT_MAX_WORKERS;
                }
                if enabled != prev {
                    self.rebuild_steps(Some(StepId::Swarm));
                }
            }
            StepId::SwarmWorkers => {
                if let Ok(n) = row.label.parse::<u32>() {
                    self.draft.swarm_max_workers = n.max(1);
                }
            }
            StepId::RoleOverrides => {
                let enabled = row.label == "Yes";
                let prev = self.draft.role_overrides_enabled;
                self.draft.role_overrides_enabled = enabled;
                if !enabled {
                    self.draft.roles = RolesFileConfig::default();
                }
                if enabled != prev {
                    self.rebuild_steps(Some(StepId::RoleOverrides));
                }
            }
            StepId::RoleAgent(slot) => {
                if row.label == "Inherit" {
                    if let Some(o) = self.role_override_mut(slot).as_mut() {
                        o.agent = None;
                    }
                    self.prune_empty_role(slot);
                } else {
                    let prev = self.effective_role_agent(slot).to_string();
                    let agent = row.label.clone();
                    let o = self.ensure_role_override(slot);
                    o.agent = Some(agent.clone());
                    if agent != prev {
                        // Cross-agent: clear model/effort so they do not carry over.
                        o.model = None;
                        o.effort = None;
                        self.start_model_fetch_for(agent);
                    }
                }
            }
            StepId::RoleModel(slot) => {
                if row.label == "Inherit" {
                    if let Some(o) = self.role_override_mut(slot).as_mut() {
                        o.model = None;
                    }
                    self.prune_empty_role(slot);
                } else if let ModelFetch::Ready(choices) = &self.model_fetch {
                    let with_id: Vec<Option<String>> = choices
                        .iter()
                        .filter(|c| c.id.is_some())
                        .map(|c| c.id.clone())
                        .collect();
                    if self.option_idx >= 1 {
                        if let Some(Some(id)) = with_id.get(self.option_idx - 1) {
                            self.ensure_role_override(slot).model = Some(id.clone());
                        } else if !is_type_your_own(&row.label) {
                            self.ensure_role_override(slot).model = Some(row.label.clone());
                        }
                    }
                } else if !is_type_your_own(&row.label) {
                    self.ensure_role_override(slot).model = Some(row.label.clone());
                }
            }
            StepId::RoleEffort(slot) => {
                if row.label == "Inherit" {
                    if let Some(o) = self.role_override_mut(slot).as_mut() {
                        o.effort = None;
                    }
                    self.prune_empty_role(slot);
                } else if !is_type_your_own(&row.label) {
                    self.ensure_role_override(slot).effort = Some(row.label.clone());
                }
            }
            StepId::Confirm => {}
        }
        ApplyResult::Advance
    }

    /// Returns true when the edit was committed (caller should advance).
    fn commit_text_edit(&mut self) -> bool {
        let BodyMode::TextEdit { buffer, for_step } = &self.mode else {
            return false;
        };
        let raw = buffer.trim().to_string();
        let for_step = *for_step;
        match for_step {
            StepId::Model => {
                self.draft.model = if raw.is_empty() { None } else { Some(raw) };
            }
            StepId::Effort => {
                if raw.is_empty() {
                    self.draft.effort = None;
                    self.draft.session_options.clear();
                } else {
                    apply_session_option_choice(&mut self.draft, &raw);
                }
            }
            StepId::Image => {
                if raw.is_empty() {
                    self.status = Some("sandbox image cannot be empty".into());
                    return false;
                }
                self.draft.sandbox_image = raw;
                if is_agentless_stock_image(&self.draft.sandbox_image) {
                    self.status = Some(format!(
                        "warning: `{}` looks like a stock base without a coding agent",
                        self.draft.sandbox_image
                    ));
                } else {
                    self.status = None;
                }
            }
            StepId::BuildIters => match raw.parse::<u32>() {
                Ok(n) if n >= 1 => {
                    self.draft.max_iters = Some(n);
                    self.status = None;
                }
                _ => {
                    self.status = Some("enter a positive integer".into());
                    return false;
                }
            },
            StepId::SwarmWorkers => match raw.parse::<u32>() {
                Ok(n) if n >= 1 => {
                    self.draft.swarm_max_workers = n;
                    self.status = None;
                }
                _ => {
                    self.status = Some("enter a positive integer".into());
                    return false;
                }
            },
            StepId::RoleModel(slot) => {
                if raw.is_empty() {
                    if let Some(o) = self.role_override_mut(slot).as_mut() {
                        o.model = None;
                    }
                    self.prune_empty_role(slot);
                } else {
                    self.ensure_role_override(slot).model = Some(raw);
                }
            }
            StepId::RoleEffort(slot) => {
                if raw.is_empty() {
                    if let Some(o) = self.role_override_mut(slot).as_mut() {
                        o.effort = None;
                    }
                    self.prune_empty_role(slot);
                } else {
                    self.ensure_role_override(slot).effort = Some(raw);
                }
            }
            _ => {}
        }
        self.mode = BodyMode::Select;
        true
    }

    fn validate_draft(&self) -> Result<(), String> {
        if self.draft.sandbox_enabled && self.draft.sandbox_image.trim().is_empty() {
            return Err("sandbox enabled requires an OCI image".into());
        }
        Ok(())
    }

    fn move_step(&mut self, delta: isize) {
        if matches!(self.mode, BodyMode::TextEdit { .. }) {
            return;
        }
        let n = self.steps.len() as isize;
        let next = (self.step_idx as isize + delta).rem_euclid(n) as usize;
        self.step_idx = next;
        self.mode = BodyMode::Select;
        self.status = None;
        self.body_scroll = 0;
        self.sync_option_cursor_to_draft();
    }

    fn move_option(&mut self, delta: isize) {
        if matches!(self.mode, BodyMode::TextEdit { .. }) {
            return;
        }
        let step = self.current_step();
        if step == StepId::Confirm {
            if delta > 0 {
                self.body_scroll = self.body_scroll.saturating_add(delta as u16);
            } else {
                self.body_scroll = self.body_scroll.saturating_sub((-delta) as u16);
            }
            return;
        }
        let n = self.options_for(step).len() as isize;
        if n == 0 {
            return;
        }
        self.option_idx = (self.option_idx as isize + delta).rem_euclid(n) as usize;
        self.list_state.select(Some(self.option_idx));
    }

    fn page_delta(&self) -> isize {
        // Roughly one viewport of options (each option is often 1–2 rows).
        (self.list_viewport_rows.max(3) / 2).max(3) as isize
    }

    /// Map a click inside the list viewport to an option index, honouring scroll offset.
    fn option_at_list_row(&self, abs_row: u16) -> Option<usize> {
        let list = self.hits.list;
        if list.height == 0 || abs_row < list.y || abs_row >= list.y.saturating_add(list.height) {
            return None;
        }
        let local_y = abs_row.saturating_sub(list.y);
        let offset = self.list_state.offset();
        let mut y = 0u16;
        for (i, h) in self.hits.option_heights.iter().enumerate().skip(offset) {
            let h = (*h).max(1);
            if local_y >= y && local_y < y.saturating_add(h) {
                return Some(i);
            }
            y = y.saturating_add(h);
            if y >= list.height {
                break;
            }
        }
        None
    }

    fn jump_to_step(&mut self, idx: usize) {
        if idx >= self.steps.len() || idx == self.step_idx {
            return;
        }
        self.step_idx = idx;
        self.mode = BodyMode::Select;
        self.status = None;
        self.body_scroll = 0;
        self.sync_option_cursor_to_draft();
    }

    /// Returns `Some(resolved)` when a click commits Confirm.
    fn handle_mouse(&mut self, mouse: MouseEvent) -> Option<Resolved> {
        let col = mouse.column;
        let row = mouse.row;

        match mouse.kind {
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                let up = matches!(mouse.kind, MouseEventKind::ScrollUp);
                let delta: isize = if up { -1 } else { 1 };

                if matches!(self.mode, BodyMode::TextEdit { .. }) {
                    return None;
                }

                // Prefer scrolling the pane under the cursor.
                if rect_contains(self.hits.tabs, col, row) {
                    self.move_step(delta);
                } else {
                    // List, confirm body, or anywhere else → scroll active content.
                    self.move_option(delta);
                }
                None
            }
            MouseEventKind::Down(MouseButton::Left) => {
                // Click outside text edit cancels the edit.
                if matches!(self.mode, BodyMode::TextEdit { .. }) {
                    if !rect_contains(self.hits.body, col, row) {
                        self.mode = BodyMode::Select;
                        self.status = None;
                    }
                    return None;
                }

                // Tab strip — jump to step.
                if rect_contains(self.hits.tabs, col, row) {
                    for &(x0, x1, idx) in &self.hits.tab_hits {
                        if col >= x0 && col < x1 {
                            self.jump_to_step(idx);
                            return None;
                        }
                    }
                    return None;
                }

                // Confirm: left-click commits (same as Enter).
                if self.current_step() == StepId::Confirm && rect_contains(self.hits.body, col, row)
                {
                    if let Err(msg) = self.validate_draft() {
                        self.status = Some(msg);
                        return None;
                    }
                    return Some(self.draft.clone());
                }

                // Option list — select; click again on the selected row to apply.
                if let Some(idx) = self.option_at_list_row(row) {
                    if !rect_contains(self.hits.list, col, row) {
                        return None;
                    }
                    if idx == self.option_idx {
                        match self.apply_selection() {
                            ApplyResult::Stay => {}
                            ApplyResult::Advance => self.move_step(1),
                            ApplyResult::Done => return Some(self.draft.clone()),
                        }
                    } else {
                        self.option_idx = idx;
                        self.list_state.select(Some(idx));
                    }
                }
                None
            }
            _ => None,
        }
    }

    async fn event_loop(&mut self, terminal: &mut DefaultTerminal) -> Result<Option<Resolved>> {
        // Align cursor with defaults on first paint.
        self.sync_option_cursor_to_draft();

        loop {
            while let Ok(msg) = self.model_rx.try_recv() {
                self.apply_model_msg(msg);
            }
            self.expire_stale_model_fetch();

            terminal.draw(|f| self.draw(f))?;

            // Non-blocking poll, then yield: a blocking poll starves the ACP
            // fetch (no `.await` on this task) and a child that inherited this
            // TTY can hold stdin so poll never returns.
            if event::poll(Duration::ZERO)? {
                match event::read()? {
                    Event::Key(key) => {
                        if !matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) {
                            continue;
                        }

                        let editing = matches!(self.mode, BodyMode::TextEdit { .. });
                        if editing {
                            match key.code {
                                KeyCode::Esc => {
                                    self.mode = BodyMode::Select;
                                    self.status = None;
                                }
                                KeyCode::Enter if self.commit_text_edit() => {
                                    self.move_step(1);
                                }
                                KeyCode::Backspace | KeyCode::Delete => {
                                    if let BodyMode::TextEdit { buffer, .. } = &mut self.mode {
                                        buffer.pop();
                                    }
                                }
                                KeyCode::Char(c)
                                    if !key.modifiers.contains(KeyModifiers::CONTROL)
                                        && !key.modifiers.contains(KeyModifiers::ALT)
                                        && !key.modifiers.contains(KeyModifiers::SUPER) =>
                                {
                                    if let BodyMode::TextEdit { buffer, .. } = &mut self.mode {
                                        buffer.push(c);
                                    }
                                }
                                _ => {}
                            }
                        } else {
                            match key.code {
                                KeyCode::Esc => return Ok(None),
                                KeyCode::Left => self.move_step(-1),
                                KeyCode::Right | KeyCode::Tab => self.move_step(1),
                                KeyCode::BackTab => self.move_step(-1),
                                KeyCode::Up => self.move_option(-1),
                                KeyCode::Down => self.move_option(1),
                                KeyCode::PageUp => self.move_option(-self.page_delta()),
                                KeyCode::PageDown => self.move_option(self.page_delta()),
                                KeyCode::Home => {
                                    if self.current_step() == StepId::Confirm {
                                        self.body_scroll = 0;
                                    } else {
                                        self.option_idx = 0;
                                    }
                                }
                                KeyCode::End if self.current_step() != StepId::Confirm => {
                                    let n = self.options_for(self.current_step()).len();
                                    if n > 0 {
                                        self.option_idx = n - 1;
                                    }
                                }
                                KeyCode::Enter => match self.apply_selection() {
                                    ApplyResult::Stay => {}
                                    ApplyResult::Advance => self.move_step(1),
                                    ApplyResult::Done => return Ok(Some(self.draft.clone())),
                                },
                                _ => {}
                            }
                        }
                    }
                    Event::Mouse(mouse) => {
                        if let Some(resolved) = self.handle_mouse(mouse) {
                            return Ok(Some(resolved));
                        }
                    }
                    _ => {}
                }
                continue;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    fn draw(&mut self, f: &mut Frame<'_>) {
        let area = f.area();
        f.render_widget(Clear, area);
        f.render_widget(
            Block::default().style(Style::default().bg(CANVAS).fg(BONE)),
            area,
        );

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(7),
                Constraint::Length(3),
                Constraint::Min(8),
                Constraint::Length(2),
            ])
            .split(area);

        self.draw_banner(f, chunks[0]);
        self.draw_tabs(f, chunks[1]);
        self.draw_body(f, chunks[2]);
        self.draw_footer(f, chunks[3]);
    }

    fn draw_banner(&self, f: &mut Frame<'_>, area: Rect) {
        let (title, here, here_detail) = match self.flow {
            WizardFlow::Init => (
                " koi init ",
                "init",
                " — set how the driver runs this effort",
            ),
            WizardFlow::Setup => (
                " koi setup ",
                "setup",
                " — scaffold the durable project home (once per repo)",
            ),
        };
        let lines = vec![
            Line::from(vec![
                Span::styled(
                    " koi",
                    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    " — durable memory for long engineering projects",
                    Style::default().fg(BONE),
                ),
            ]),
            Line::from(Span::styled(
                " the filesystem is memory; the context window is cache",
                Style::default().fg(MUTED),
            )),
            Line::from(""),
            Line::from(vec![
                Span::styled(" pipeline  ", Style::default().fg(MUTED)),
                Span::raw("setup → init → begin → plan → refine → next ↺ → (iterate → next ↺)* → consolidate"),
            ]),
            Line::from(vec![
                Span::styled(" you are here  ", Style::default().fg(MUTED)),
                Span::styled(
                    here,
                    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                ),
                Span::styled(here_detail, Style::default().fg(BONE)),
            ]),
        ];
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(STEEL))
            .title(Span::styled(title, Style::default().fg(ACCENT)));
        f.render_widget(
            Paragraph::new(lines)
                .block(block)
                .style(Style::default().fg(BONE)),
            area,
        );
    }

    fn draw_tabs(&mut self, f: &mut Frame<'_>, area: Rect) {
        let block = Block::default()
            .borders(Borders::LEFT | Borders::RIGHT | Borders::TOP)
            .border_style(Style::default().fg(STEEL));
        let inner = block.inner(area);
        f.render_widget(block, area);
        self.hits.tabs = inner;
        self.hits.tab_hits.clear();

        // Build tab labels with widths so we can scroll the active tab into view.
        let labels: Vec<(String, bool)> = self
            .steps
            .iter()
            .enumerate()
            .map(|(i, step)| (format!(" {} ", step.title()), i == self.step_idx))
            .collect();
        let widths: Vec<usize> = labels.iter().map(|(s, _)| s.chars().count()).collect();
        let total: usize = widths.iter().sum::<usize>() + labels.len().saturating_sub(1);
        let view_w = inner.width as usize;

        let mut start_col = 0usize;
        if total > view_w && view_w > 0 {
            // Scroll so the selected tab is visible (prefer left-aligning it when possible).
            let mut selected_start = 0usize;
            for (i, w) in widths.iter().enumerate() {
                if i == self.step_idx {
                    break;
                }
                selected_start += w + 1; // +1 gap
            }
            let selected_end = selected_start + widths.get(self.step_idx).copied().unwrap_or(0);
            if selected_end > start_col + view_w {
                start_col = selected_end.saturating_sub(view_w);
            }
            if selected_start < start_col {
                start_col = selected_start;
            }
        }

        let mut spans: Vec<Span<'_>> = Vec::new();
        let mut col = 0usize;
        for (i, ((label, active), w)) in labels.into_iter().zip(widths).enumerate() {
            if i > 0 {
                if col >= start_col && col < start_col + view_w {
                    spans.push(Span::styled(" ", Style::default().fg(MUTED)));
                }
                col += 1;
            }
            let tab_start = col;
            let tab_end = col + w;
            col = tab_end;
            if tab_end <= start_col || tab_start >= start_col + view_w {
                continue;
            }
            // Clip label if partially visible.
            let skip = start_col.saturating_sub(tab_start);
            let take = (tab_end.min(start_col + view_w)) - tab_start.max(start_col);
            let clipped: String = label.chars().skip(skip).take(take).collect();

            // Absolute screen X for this visible slice.
            let vis_start = tab_start.max(start_col) - start_col;
            let screen_x0 = inner.x.saturating_add(vis_start as u16);
            let screen_x1 = screen_x0.saturating_add(take as u16);
            self.hits.tab_hits.push((screen_x0, screen_x1, i));

            if active {
                spans.push(Span::styled(
                    clipped,
                    Style::default()
                        .bg(ACCENT)
                        .fg(Color::Black)
                        .add_modifier(Modifier::BOLD),
                ));
            } else {
                spans.push(Span::styled(clipped, Style::default().fg(MUTED)));
            }
        }
        f.render_widget(Paragraph::new(Line::from(spans)), inner);
    }

    fn draw_body(&mut self, f: &mut Frame<'_>, area: Rect) {
        let step = self.current_step();
        let (question, help) = self.question_for(step);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(STEEL))
            .title(Span::styled(
                format!(" {question} "),
                Style::default().fg(BONE).add_modifier(Modifier::BOLD),
            ));

        let inner = block.inner(area);
        f.render_widget(block, area);
        self.hits.body = inner;
        self.hits.list = Rect::default();
        self.hits.option_heights.clear();

        if let BodyMode::TextEdit { buffer, for_step } = &self.mode {
            let hint = match for_step {
                StepId::Effort | StepId::Model => {
                    "type a value · blank = agent default · Enter keep · Esc cancel"
                }
                StepId::RoleModel(_) | StepId::RoleEffort(_) => {
                    "type a value · blank = Inherit · Enter keep · Esc cancel"
                }
                StepId::BuildIters | StepId::SwarmWorkers => {
                    "type a positive integer · Enter keep · Esc cancel"
                }
                StepId::Image => "type an OCI image tag · Enter keep · Esc cancel",
                _ => "type a value · Enter keep · Esc cancel",
            };
            let placeholder = match for_step {
                StepId::Model => self.draft.model.as_deref().unwrap_or("(agent default)"),
                StepId::Effort => self.draft.effort.as_deref().unwrap_or("(agent default)"),
                StepId::RoleModel(slot) => self
                    .role_override(*slot)
                    .and_then(|o| o.model.as_deref())
                    .unwrap_or("Inherit"),
                StepId::RoleEffort(slot) => self
                    .role_override(*slot)
                    .and_then(|o| o.effort.as_deref())
                    .unwrap_or("Inherit"),
                StepId::Image => {
                    if self.draft.sandbox_image.is_empty() {
                        "koi-<repo>-sandbox"
                    } else {
                        self.draft.sandbox_image.as_str()
                    }
                }
                StepId::BuildIters => "1",
                StepId::SwarmWorkers => "8",
                _ => "",
            };
            let input_line = if buffer.is_empty() {
                Line::from(vec![
                    Span::styled("> ", Style::default().fg(ACCENT)),
                    Span::styled(
                        format!("{placeholder} "),
                        Style::default().fg(MUTED).add_modifier(Modifier::ITALIC),
                    ),
                    Span::styled("█", Style::default().fg(ACCENT)),
                ])
            } else {
                Line::from(vec![
                    Span::styled("> ", Style::default().fg(ACCENT)),
                    Span::styled(buffer.clone(), Style::default().fg(BONE)),
                    Span::styled("█", Style::default().fg(ACCENT)),
                ])
            };
            let lines = vec![
                Line::from(Span::styled(
                    "Type your own answer",
                    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(help, Style::default().fg(MUTED))),
                Line::from(""),
                input_line,
                Line::from(""),
                Line::from(Span::styled(hint, Style::default().fg(MUTED))),
            ];
            f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
            return;
        }

        if step == StepId::Confirm {
            self.draw_confirm(f, inner, help);
            return;
        }

        let mut lines: Vec<Line<'_>> = vec![
            Line::from(Span::styled(help, Style::default().fg(MUTED))),
            Line::from(""),
        ];
        if let ModelFetch::Failed(msg) = &self.model_fetch {
            if shows_model_fetch_error(step) {
                lines.push(Line::from(Span::styled(
                    msg.clone(),
                    Style::default().fg(Color::Rgb(0xf9, 0xe2, 0xaf)),
                )));
                lines.push(Line::from(""));
            }
        }
        if let Some(status) = &self.status {
            lines.push(Line::from(Span::styled(
                status.clone(),
                Style::default().fg(Color::Rgb(0xf9, 0xe2, 0xaf)),
            )));
            lines.push(Line::from(""));
        }

        let opts = self.options_for(step);
        let list_area = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(lines.len() as u16), Constraint::Min(3)])
            .split(inner);

        f.render_widget(Paragraph::new(lines), list_area[0]);

        self.list_viewport_rows = list_area[1].height;
        self.hits.list = list_area[1];
        self.hits.option_heights = opts
            .iter()
            .map(|row| if row.detail.is_some() { 2 } else { 1 })
            .collect();

        let n = opts.len();
        let items: Vec<ListItem<'_>> = opts
            .iter()
            .enumerate()
            .map(|(i, row)| {
                let selected = i == self.option_idx;
                let mark = if selected { "✔ " } else { "  " };
                let title_style = if selected {
                    Style::default()
                        .bg(ACCENT)
                        .fg(Color::Black)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(BONE)
                };
                let detail_style = if selected {
                    Style::default().bg(ACCENT).fg(Color::Rgb(0x30, 0x28, 0x40))
                } else {
                    Style::default().fg(MUTED)
                };
                let mut text_lines = vec![Line::from(Span::styled(
                    format!("{mark}{}. {}", i + 1, row.label),
                    title_style,
                ))];
                if let Some(detail) = &row.detail {
                    text_lines.push(Line::from(Span::styled(
                        format!("     {detail}"),
                        detail_style,
                    )));
                }
                ListItem::new(text_lines)
            })
            .collect();

        self.list_state.select(Some(self.option_idx));
        let scroll_hint = if n > list_area[1].height as usize {
            format!(" ↑↓ scroll · {}/{} ", self.option_idx + 1, n)
        } else {
            String::new()
        };
        let list = List::new(items)
            .style(Style::default().bg(CANVAS))
            .highlight_symbol(""); // we paint selection ourselves
        f.render_stateful_widget(list, list_area[1], &mut self.list_state);

        // Corner scroll position when the list overflows the viewport.
        if !scroll_hint.is_empty() && list_area[1].height > 0 {
            let hint_area = Rect {
                x: list_area[1]
                    .x
                    .saturating_add(list_area[1].width.saturating_sub(scroll_hint.len() as u16)),
                y: list_area[1]
                    .y
                    .saturating_add(list_area[1].height.saturating_sub(1)),
                width: scroll_hint.len() as u16,
                height: 1,
            };
            f.render_widget(
                Paragraph::new(Span::styled(scroll_hint, Style::default().fg(MUTED))),
                hint_area,
            );
        }
    }

    fn draw_confirm(&mut self, f: &mut Frame<'_>, area: Rect, help: &str) {
        let r = &self.draft;
        let mut lines = vec![
            Line::from(Span::styled(help, Style::default().fg(MUTED))),
            Line::from(""),
        ];
        match self.flow {
            WizardFlow::Init => {
                let model = r.model.clone().unwrap_or_else(|| "(agent default)".into());
                let effort = r.effort.clone().unwrap_or_else(|| "(agent default)".into());
                let iters = r
                    .max_iters
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "∞".into());
                let build = format!("max_iters={iters}, judge={}", r.build_judge);
                lines.push(review_line("agent", &r.agent));
                lines.push(review_line("model", &model));
                lines.push(review_line("effort", &effort));
                lines.push(review_line("permission", perm_kebab(r.permission)));
                lines.push(review_line("build", &build));
                lines.push(review_line(
                    "recovery",
                    if r.recovery { "on" } else { "off" },
                ));
                let swarm = if r.swarm_enabled {
                    format!("on, max_workers={}", r.swarm_max_workers)
                } else {
                    "off".into()
                };
                lines.push(review_line("swarm", &swarm));
                if r.role_overrides_enabled && roles_any_set(&r.roles) {
                    lines.push(review_line("roles", &format_roles_summary(&r.roles)));
                } else {
                    lines.push(review_line("roles", "(inherit defaults)"));
                }
            }
            WizardFlow::Setup => {
                let sandbox = if r.sandbox_enabled {
                    format!(
                        "enabled ({}/{})",
                        r.sandbox_backend.as_str(),
                        r.sandbox_image
                    )
                } else {
                    "disabled (host)".into()
                };
                lines.push(review_line("sandbox", &sandbox));
                lines.push(review_line(
                    "sensors",
                    "scaffold folder + README (authoring: yokai skill / junji plan)",
                ));
                lines.push(review_line(
                    "gitignore",
                    "ensure the tool-droppings block at the repo root",
                ));
            }
        }
        if let Some(status) = &self.status {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                status.clone(),
                Style::default().fg(Color::Rgb(0xf9, 0xe2, 0xaf)),
            )));
        }

        let max_scroll = lines.len().saturating_sub(area.height as usize) as u16;
        if self.body_scroll > max_scroll {
            self.body_scroll = max_scroll;
        }
        let scroll = self.body_scroll;
        f.render_widget(
            Paragraph::new(lines)
                .wrap(Wrap { trim: false })
                .scroll((scroll, 0)),
            area,
        );
    }

    fn draw_footer(&self, f: &mut Frame<'_>, area: Rect) {
        let text = if matches!(self.mode, BodyMode::TextEdit { .. }) {
            " type to edit  ·  enter keep  ·  esc / click away cancel"
        } else if self.current_step() == StepId::Confirm {
            " ←→ / click tabs  ·  ↑↓ / wheel scroll  ·  enter / click write  ·  esc dismiss"
        } else if matches!(self.model_fetch, ModelFetch::Loading)
            && shows_model_fetch_error(self.current_step())
        {
            " loading models  ·  ←→ tabs stay live  ·  enter default to continue  ·  esc dismiss"
        } else {
            " click / ↑↓ select  ·  click again next  ·  wheel scroll  ·  esc dismiss"
        };
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(text, Style::default().fg(MUTED)))),
            area,
        );
    }
}

fn review_line(key: &str, value: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {key:<12}"), Style::default().fg(MUTED)),
        Span::styled(value.to_string(), Style::default().fg(BONE)),
    ])
}

fn format_roles_summary(roles: &RolesFileConfig) -> String {
    let mut parts = Vec::new();
    for (name, ov) in [
        ("plan", roles.plan.as_ref()),
        ("coder", roles.coder.as_ref()),
        ("judge", roles.judge.as_ref()),
        ("seal", roles.seal.as_ref()),
        ("triage", roles.triage.as_ref()),
    ] {
        if let Some(o) = ov {
            let mut bits = Vec::new();
            if let Some(a) = &o.agent {
                bits.push(a.as_str());
            }
            if let Some(m) = &o.model {
                bits.push(m.as_str());
            }
            if let Some(e) = &o.effort {
                bits.push(e.as_str());
            }
            if !bits.is_empty() {
                parts.push(format!("{name}={}", bits.join("/")));
            }
        }
    }
    if parts.is_empty() {
        "(none)".into()
    } else {
        parts.join(" · ")
    }
}

enum ApplyResult {
    /// Stay on this step (custom text, loading, validation error).
    Stay,
    /// Selection applied — move to the next step.
    Advance,
    Done,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_fetch_err_uses_not_found_copy() {
        assert_eq!(
            model_fetch_failure("cursor", Err("spawning cursor-agent: no such file")),
            AGENT_NOT_FOUND
        );
        assert_eq!(
            model_fetch_failure("codex", Err("listing models for `codex` timed out")),
            AGENT_NOT_FOUND
        );
    }

    #[test]
    fn empty_acp_menu_copy_stays_distinct() {
        let msg = model_fetch_failure("claude", Ok(()));
        assert!(msg.contains("exposes no model menu"), "{msg}");
        assert_ne!(msg, AGENT_NOT_FOUND);
    }

    #[test]
    fn which_bin_misses_unknown_program() {
        assert!(which_bin("koi-definitely-not-a-real-adapter-bin").is_none());
    }

    #[test]
    fn agent_adapter_unavailable_when_launch_tool_missing() {
        assert!(
            agent_adapter_unavailable("cursor") == which_bin("cursor-agent").is_none(),
            "cursor unavailable should track cursor-agent on PATH"
        );
        assert!(
            agent_adapter_unavailable("opencode") == which_bin("opencode").is_none(),
            "opencode unavailable should track opencode on PATH"
        );
        assert!(!agent_adapter_unavailable("gemini"));
    }

    #[test]
    fn model_fetch_error_banner_on_model_and_role_model() {
        assert!(shows_model_fetch_error(StepId::Model));
        assert!(shows_model_fetch_error(StepId::RoleModel(RoleSlot::Coder)));
        assert!(!shows_model_fetch_error(StepId::Agent));
        assert!(!shows_model_fetch_error(StepId::Effort));
    }

    #[test]
    fn fetch_deadline_expires_at_twelve_seconds() {
        let t = Instant::now();
        assert!(!fetch_deadline_expired(t, t + Duration::from_secs(11)));
        assert!(fetch_deadline_expired(t, t + Duration::from_secs(12)));
        assert_eq!(
            model_fetch_failure("claude", Err("timed out")),
            AGENT_NOT_FOUND
        );
    }

    #[test]
    fn loading_models_label_cycles_ascii_dots() {
        let t = Instant::now();
        assert_eq!(loading_models_label(Some(t), t), "loading models");
        assert_eq!(
            loading_models_label(Some(t), t + Duration::from_millis(300)),
            "loading models."
        );
        assert_eq!(
            loading_models_label(Some(t), t + Duration::from_millis(600)),
            "loading models.."
        );
        assert_eq!(
            loading_models_label(Some(t), t + Duration::from_millis(900)),
            "loading models..."
        );
        assert!(is_loading_models_row("loading models.."));
        assert!(!is_loading_models_row("(agent default)"));
    }
}
