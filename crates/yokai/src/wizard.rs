//! OpenCode-style ratatui step strip for interactive `yokai` and `yokai sandbox`
//! (ADR-0030 / ADR-0032) — one strip, two flows.
//!
//! Full-terminal panel: banner, horizontal step tabs, select / custom-text body,
//! Confirm review. Defaults are pre-filled; Esc cancels with nothing written.
//! The `Init` flow configures the volatile run prefs; the `Setup` flow scaffolds
//! the durable project home (sandbox steps) and never spawns a model fetch.

use crate::init::{
    band_dirty_index, build_model_choices, cascade_bands, format_candidate, move_candidate,
    perm_kebab, restamp_and_cascade, roles_any_set, toggle_model, ModelChoice, Resolved,
};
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

fn selected_band_index(label: &str) -> Option<usize> {
    let rest = label.strip_prefix("[x] ")?;
    let (num, _) = rest.split_once(". ")?;
    num.parse::<usize>().ok().map(|n| n.saturating_sub(1))
}

fn shows_model_fetch_error(step: StepId) -> bool {
    matches!(step, StepId::Band(_))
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
    Repair,
    Fix,
}

impl RoleSlot {
    fn all() -> [Self; 7] {
        [
            Self::Plan,
            Self::Coder,
            Self::Judge,
            Self::Seal,
            Self::Triage,
            Self::Repair,
            Self::Fix,
        ]
    }

    fn omits_to_ultra(self) -> bool {
        matches!(self, Self::Triage | Self::Repair | Self::Fix)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StepId {
    Agent,
    Band(yokai::ModelTier),
    Permission,
    Sandbox,
    Backend,
    Image,
    BuildIters,
    TokenSavings,
    BuildJudge,
    Recovery,
    Swarm,
    SwarmWorkers,
    RoleOverrides,
    RoleTier(RoleSlot),
    Confirm,
}

impl StepId {
    fn title(self) -> &'static str {
        match self {
            Self::Agent => "Agent",
            Self::Band(yokai::ModelTier::Low) => "Low",
            Self::Band(yokai::ModelTier::Medium) => "Medium",
            Self::Band(yokai::ModelTier::High) => "High",
            Self::Band(yokai::ModelTier::Ultra) => "Ultra",
            Self::Permission => "Permission",
            Self::Sandbox => "Sandbox",
            Self::Backend => "Backend",
            Self::Image => "Image",
            Self::BuildIters => "Build iters",
            Self::TokenSavings => "Token savings",
            Self::BuildJudge => "Build judge",
            Self::Recovery => "Recovery",
            Self::Swarm => "Swarm",
            Self::SwarmWorkers => "Swarm workers",
            Self::RoleOverrides => "Role overrides",
            Self::RoleTier(RoleSlot::Plan) => "Plan tier",
            Self::RoleTier(RoleSlot::Coder) => "Coder tier",
            Self::RoleTier(RoleSlot::Judge) => "Judge tier",
            Self::RoleTier(RoleSlot::Seal) => "Seal tier",
            Self::RoleTier(RoleSlot::Triage) => "Triage tier",
            Self::RoleTier(RoleSlot::Repair) => "Repair tier",
            Self::RoleTier(RoleSlot::Fix) => "Fix tier",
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

#[derive(Clone, Copy)]
enum BandEdit {
    Custom,
    Effort(usize),
    Speed(usize),
}

struct Wizard {
    theme: yokai::tui::Theme,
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
    /// What a Band-step text edit is writing (model id / effort / speed).
    band_edit: Option<BandEdit>,
    /// Per-band operator edits (Low..Ultra). Cascade skips dirty bands.
    band_dirty: [bool; 4],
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

/// Run the interactive stepper for `yokai`. `None` = user cancelled (Esc).
pub async fn run_init(
    defaults: &Resolved,
    repo: &Path,
    theme: yokai::ThemeHour,
) -> Result<Option<Resolved>> {
    run_flow(WizardFlow::Init, defaults, repo, theme).await
}

/// Run the interactive stepper for `yokai sandbox`. `None` = user cancelled (Esc).
pub async fn run_setup(
    defaults: &Resolved,
    repo: &Path,
    theme: yokai::ThemeHour,
) -> Result<Option<Resolved>> {
    run_flow(WizardFlow::Setup, defaults, repo, theme).await
}

async fn run_flow(
    flow: WizardFlow,
    defaults: &Resolved,
    repo: &Path,
    theme: yokai::ThemeHour,
) -> Result<Option<Resolved>> {
    let mut draft = defaults.clone();
    if draft.sandbox_enabled && draft.sandbox_image.trim().is_empty() {
        draft.sandbox_image = suggested_sandbox_image_tag(repo);
    }

    let (model_tx, model_rx) = mpsc::unbounded_channel();
    let model_fetch_agent = draft.agent.clone();
    let band_dirty = if draft.tiers_from_file {
        [true; 4]
    } else {
        [false; 4]
    };
    let mut w = Wizard {
        theme: yokai::tui::preparation_theme(theme),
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
        band_edit: None,
        band_dirty,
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
                    StepId::Band(yokai::ModelTier::Low),
                    StepId::Band(yokai::ModelTier::Medium),
                    StepId::Band(yokai::ModelTier::High),
                    StepId::Band(yokai::ModelTier::Ultra),
                    StepId::Permission,
                    StepId::BuildIters,
                    StepId::TokenSavings,
                    StepId::Recovery,
                ];
                if !self.draft.token_savings {
                    s.push(StepId::BuildJudge);
                    s.push(StepId::Swarm);
                }
                if self.draft.swarm_enabled && !self.draft.token_savings {
                    s.push(StepId::SwarmWorkers);
                }
                s.push(StepId::RoleOverrides);
                if self.draft.role_overrides_enabled {
                    for slot in RoleSlot::all() {
                        s.push(StepId::RoleTier(slot));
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
            RoleSlot::Repair => self.draft.roles.repair.as_ref(),
            RoleSlot::Fix => self.draft.roles.fix.as_ref(),
        }
    }

    fn role_override_mut(&mut self, slot: RoleSlot) -> &mut Option<RoleOverride> {
        match slot {
            RoleSlot::Plan => &mut self.draft.roles.plan,
            RoleSlot::Coder => &mut self.draft.roles.coder,
            RoleSlot::Judge => &mut self.draft.roles.judge,
            RoleSlot::Seal => &mut self.draft.roles.seal,
            RoleSlot::Triage => &mut self.draft.roles.triage,
            RoleSlot::Repair => &mut self.draft.roles.repair,
            RoleSlot::Fix => &mut self.draft.roles.fix,
        }
    }

    fn ensure_role_override(&mut self, slot: RoleSlot) -> &mut RoleOverride {
        self.role_override_mut(slot)
            .get_or_insert_with(RoleOverride::default)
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

    fn mark_band_dirty(&mut self, tier: yokai::ModelTier) {
        self.band_dirty[band_dirty_index(tier)] = true;
    }

    fn restamp_and_cascade_if_init(&mut self) {
        if self.flow == WizardFlow::Init {
            restamp_and_cascade(&mut self.draft, &self.band_dirty);
        }
    }

    fn cascade_if_init(&mut self) {
        if self.flow == WizardFlow::Init {
            cascade_bands(&mut self.draft, &self.band_dirty);
        }
    }

    fn prune_empty_role(&mut self, slot: RoleSlot) {
        let empty = self.role_override(slot).is_none_or(|o| o.tier.is_none());
        if empty {
            *self.role_override_mut(slot) = None;
        }
    }

    /// Band-step action. Returns true when the wizard should Stay on this step.
    /// Space toggles membership; Enter only switches the browse agent or starts
    /// a custom-model edit — otherwise the caller Advances if the band is non-empty.
    fn apply_band_row(&mut self, tier: yokai::ModelTier, label: &str, space: bool) -> bool {
        if let Some(agent) = label.strip_prefix("browse: ") {
            if agent != self.draft.agent {
                self.draft.agent = agent.to_string();
                self.start_model_fetch();
            }
            return true;
        }
        if is_loading_models_row(label) {
            return true;
        }
        if is_type_your_own(label) {
            self.band_edit = Some(BandEdit::Custom);
            self.mode = BodyMode::TextEdit {
                buffer: String::new(),
                for_step: StepId::Band(tier),
            };
            return true;
        }
        if !space {
            return false;
        }
        if selected_band_index(label).is_some() {
            if let Some(i) = selected_band_index(label) {
                let list = self.draft.band_mut(tier);
                if i < list.len() {
                    list.remove(i);
                    self.mark_band_dirty(tier);
                }
            }
            return true;
        }
        if let Some(offer) = label.strip_prefix("[ ] ") {
            let model = match &self.model_fetch {
                ModelFetch::Ready(choices) => choices
                    .iter()
                    .find(|c| c.label == offer)
                    .and_then(|c| c.id.clone()),
                _ => None,
            };
            let agent = self.draft.agent.clone();
            let effort = self.draft.effort.clone();
            toggle_model(self.draft.band_mut(tier), &agent, model, effort);
            self.mark_band_dirty(tier);
            return true;
        }
        if label == "(agent default)" {
            let agent = self.draft.agent.clone();
            let effort = self.draft.effort.clone();
            toggle_model(self.draft.band_mut(tier), &agent, None, effort);
            self.mark_band_dirty(tier);
            return true;
        }
        true
    }

    fn cycle_browse_agent(&mut self, delta: isize) {
        let i = WIZARD_AGENTS
            .iter()
            .position(|a| *a == self.draft.agent.as_str())
            .unwrap_or(0);
        let n = WIZARD_AGENTS.len() as isize;
        let j = (i as isize + delta).rem_euclid(n) as usize;
        let next = WIZARD_AGENTS[j];
        if next != self.draft.agent.as_str() {
            self.draft.agent = next.to_string();
            self.start_model_fetch();
        }
    }

    /// Band-step hotkeys. Returns true when the key was consumed.
    fn handle_band_hotkey(&mut self, c: char) -> bool {
        let StepId::Band(tier) = self.current_step() else {
            return false;
        };
        let label = self
            .options_for(StepId::Band(tier))
            .get(self.option_idx)
            .map(|r| r.label.clone());
        match c {
            ' ' => {
                if let Some(label) = label {
                    self.apply_band_row(tier, &label, true);
                    self.sync_option_cursor_to_draft();
                }
                true
            }
            '<' | ',' => {
                if let Some(label) = label.as_deref() {
                    if let Some(i) = selected_band_index(label) {
                        move_candidate(self.draft.band_mut(tier), i, -1);
                        self.mark_band_dirty(tier);
                        self.sync_option_cursor_to_draft();
                    }
                }
                true
            }
            '>' | '.' => {
                if let Some(label) = label.as_deref() {
                    if let Some(i) = selected_band_index(label) {
                        move_candidate(self.draft.band_mut(tier), i, 1);
                        self.mark_band_dirty(tier);
                        self.sync_option_cursor_to_draft();
                    }
                }
                true
            }
            'e' | 's' => {
                if let Some(label) = label.as_deref() {
                    if let Some(i) = selected_band_index(label) {
                        let buffer = self
                            .draft
                            .band(tier)
                            .get(i)
                            .and_then(|cand| {
                                if c == 'e' {
                                    cand.effort.clone()
                                } else {
                                    cand.speed.clone()
                                }
                            })
                            .unwrap_or_default();
                        self.band_edit = Some(if c == 'e' {
                            BandEdit::Effort(i)
                        } else {
                            BandEdit::Speed(i)
                        });
                        self.mode = BodyMode::TextEdit {
                            buffer,
                            for_step: StepId::Band(tier),
                        };
                    }
                }
                true
            }
            '[' => {
                self.cycle_browse_agent(-1);
                true
            }
            ']' => {
                self.cycle_browse_agent(1);
                true
            }
            _ => false,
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
                if matches!(self.current_step(), StepId::Band(_)) {
                    self.option_idx = start.min(
                        self.options_for(self.current_step())
                            .len()
                            .saturating_sub(1),
                    );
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

    fn band_option_rows(&self, tier: yokai::ModelTier) -> Vec<OptionRow> {
        let mut rows = Vec::new();
        for a in WIZARD_AGENTS {
            let current = *a == self.draft.agent.as_str();
            rows.push(OptionRow {
                label: format!("browse: {a}"),
                detail: Some(if current {
                    "model menu source (current)".into()
                } else {
                    "switch to mix providers on this band".into()
                }),
            });
        }
        let selected = self.draft.band(tier);
        for (i, c) in selected.iter().enumerate() {
            rows.push(OptionRow {
                label: format!("[x] {}. {}", i + 1, format_candidate(c)),
                detail: Some("Space drops · < > reorders · e/s sets effort/speed".into()),
            });
        }
        match &self.model_fetch {
            ModelFetch::Loading => {
                rows.push(OptionRow {
                    label: loading_models_label(self.fetch_started, Instant::now()),
                    detail: Some("tabs stay live".into()),
                });
            }
            ModelFetch::Ready(choices) => {
                for c in choices {
                    let already = selected
                        .iter()
                        .any(|s| s.agent == self.draft.agent && s.model == c.id);
                    if already {
                        continue;
                    }
                    rows.push(OptionRow {
                        label: format!("[ ] {}", c.label),
                        detail: Some("Space adds as next preference".into()),
                    });
                }
            }
            ModelFetch::Failed(_) => {
                rows.push(OptionRow {
                    label: "(agent default)".into(),
                    detail: Some("Space adds this agent with its default model".into()),
                });
            }
        }
        rows.push(OptionRow {
            label: TYPE_YOUR_OWN.into(),
            detail: Some("opaque model id for the browse agent".into()),
        });
        rows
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
            StepId::Band(tier) => self.band_option_rows(tier),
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
            StepId::TokenSavings => vec![
                OptionRow {
                    label: "No".into(),
                    detail: Some("fresh session for every turn (default)".into()),
                },
                OptionRow {
                    label: "Yes".into(),
                    detail: Some(
                        "reuse two sessions per phase; review required, no swarms or delegation"
                            .into(),
                    ),
                },
            ],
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
                    detail: Some(
                        "phase tag (plan/coder/judge/seal) or ultra (repair/fix/triage)".into(),
                    ),
                },
                OptionRow {
                    label: "Yes".into(),
                    detail: Some("lift a slot onto a different band".into()),
                },
            ],
            StepId::RoleTier(slot) => {
                let inherit = if slot.omits_to_ultra() {
                    "ultra (default)"
                } else {
                    "phase tag"
                };
                vec![
                    OptionRow {
                        label: "Inherit".into(),
                        detail: Some(inherit.into()),
                    },
                    OptionRow {
                        label: "low".into(),
                        detail: None,
                    },
                    OptionRow {
                        label: "medium".into(),
                        detail: None,
                    },
                    OptionRow {
                        label: "high".into(),
                        detail: None,
                    },
                    OptionRow {
                        label: "ultra".into(),
                        detail: None,
                    },
                ]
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
            StepId::Band(_) => {
                let n_browse = WIZARD_AGENTS.len();
                opts.iter()
                    .position(|o| o.label.starts_with("[x] "))
                    .unwrap_or(n_browse)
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
            StepId::TokenSavings => usize::from(self.draft.token_savings),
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
            StepId::RoleTier(slot) => match self.role_override(slot).and_then(|o| o.tier) {
                None => 0,
                Some(yokai::ModelTier::Low) => 1,
                Some(yokai::ModelTier::Medium) => 2,
                Some(yokai::ModelTier::High) => 3,
                Some(yokai::ModelTier::Ultra) => 4,
            },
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
        if matches!(step, StepId::Band(_)) {
            self.start_model_fetch();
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
            StepId::Band(yokai::ModelTier::Low) => (
                "Low band — ordered fallbacks for mechanical work",
                "Space toggles · first [x] is preferred · [ ] / ] switch the browse agent",
            ),
            StepId::Band(yokai::ModelTier::Medium) => (
                "Medium band — ordinary implementation (the default tag)",
                "Space toggles · mix providers by switching the browse agent",
            ),
            StepId::Band(yokai::ModelTier::High) => (
                "High band — sustained hard engineering",
                "Space toggles · list order is preference",
            ),
            StepId::Band(yokai::ModelTier::Ultra) => (
                "Ultra band — rare, hours-long, unsplittable work",
                "Need at least one candidate on every band",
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
            StepId::TokenSavings => (
                "Token savings — reuse context within each phase?",
                "planning + implementation + seal, review; replacements allowed when needed",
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
                "Advanced: per-role tier lifts?",
                "omit a slot to use the phase tag (or ultra for repair/fix/triage)",
            ),
            StepId::RoleTier(_) => (
                "This slot — which band?",
                "Inherit leaves the default; a name pins the slot to that list",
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
            if matches!(step, StepId::Band(_)) {
                self.band_edit = Some(BandEdit::Custom);
            }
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
                    self.restamp_and_cascade_if_init();
                }
            }
            StepId::Band(tier) => {
                if self.apply_band_row(tier, &row.label, false) {
                    return ApplyResult::Stay;
                }
                if self.draft.band(tier).is_empty() {
                    self.status = Some("pick at least one candidate (Space to toggle)".into());
                    return ApplyResult::Stay;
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
            StepId::TokenSavings => {
                self.draft.token_savings = row.label == "Yes";
                self.rebuild_steps(Some(StepId::TokenSavings));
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
            StepId::RoleTier(slot) => {
                if row.label == "Inherit" {
                    if let Some(o) = self.role_override_mut(slot).as_mut() {
                        o.tier = None;
                    }
                    self.prune_empty_role(slot);
                } else if let Some(t) = yokai::ModelTier::from_name(&row.label) {
                    self.ensure_role_override(slot).tier = Some(t);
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
            StepId::Band(tier) => match self.band_edit.take() {
                Some(BandEdit::Effort(i)) => {
                    if let Some(c) = self.draft.band_mut(tier).get_mut(i) {
                        c.effort = if raw.is_empty() { None } else { Some(raw) };
                    }
                    self.mark_band_dirty(tier);
                }
                Some(BandEdit::Speed(i)) => {
                    if let Some(c) = self.draft.band_mut(tier).get_mut(i) {
                        c.speed = if raw.is_empty() { None } else { Some(raw) };
                    }
                    self.mark_band_dirty(tier);
                }
                _ => {
                    if raw.is_empty() {
                        self.status = Some("model id cannot be empty".into());
                        return false;
                    }
                    let agent = self.draft.agent.clone();
                    let effort = self.draft.effort.clone();
                    toggle_model(self.draft.band_mut(tier), &agent, Some(raw), effort);
                    self.mark_band_dirty(tier);
                }
            },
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
            _ => {}
        }
        self.mode = BodyMode::Select;
        true
    }

    fn validate_draft(&self) -> Result<(), String> {
        if self.draft.sandbox_enabled && self.draft.sandbox_image.trim().is_empty() {
            return Err("sandbox enabled requires an OCI image".into());
        }
        for (name, list) in [
            ("low", &self.draft.low),
            ("medium", &self.draft.medium),
            ("high", &self.draft.high),
            ("ultra", &self.draft.ultra),
        ] {
            if list.is_empty() {
                return Err(format!("{name} band needs at least one candidate"));
            }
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
        self.cascade_if_init();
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
        self.cascade_if_init();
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
                        self.band_edit = None;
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
                                    self.band_edit = None;
                                    self.status = None;
                                }
                                KeyCode::Enter if self.commit_text_edit() => {
                                    // Band edits stay on the band so the operator can keep
                                    // toggling; other custom-text steps advance.
                                    if !matches!(self.current_step(), StepId::Band(_)) {
                                        self.move_step(1);
                                    }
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
                                KeyCode::Char(c) if self.handle_band_hotkey(c) => {}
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
            Block::default().style(Style::default().bg(self.theme.bg).fg(self.theme.agent)),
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
                " yokai ",
                "runtime",
                " — reusable preferences for this project",
            ),
            WizardFlow::Setup => (
                " yokai · sandbox ",
                "sandbox",
                " — choose the execution environment",
            ),
        };
        let lines = vec![
            Line::from(vec![
                Span::styled(
                    " yokai",
                    Style::default()
                        .fg(self.theme.turn)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    " — setup and execution for prepared Junji projects",
                    Style::default().fg(self.theme.agent),
                ),
            ]),
            Line::from(Span::styled(
                " the filesystem is memory; the context window is cache",
                Style::default().fg(self.theme.mute),
            )),
            Line::from(""),
            Line::from(vec![
                Span::styled(" setup  ", Style::default().fg(self.theme.mute)),
                Span::raw("runtime → sandbox → review checks → assess phases → readiness"),
            ]),
            Line::from(vec![
                Span::styled(" you are here  ", Style::default().fg(self.theme.mute)),
                Span::styled(
                    here,
                    Style::default()
                        .fg(self.theme.turn)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(here_detail, Style::default().fg(self.theme.agent)),
            ]),
        ];
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(self.theme.border))
            .title(Span::styled(title, Style::default().fg(self.theme.turn)));
        f.render_widget(
            Paragraph::new(lines)
                .block(block)
                .style(Style::default().fg(self.theme.agent)),
            area,
        );
    }

    fn draw_tabs(&mut self, f: &mut Frame<'_>, area: Rect) {
        let block = Block::default()
            .borders(Borders::LEFT | Borders::RIGHT | Borders::TOP)
            .border_style(Style::default().fg(self.theme.border));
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
                    spans.push(Span::styled(" ", Style::default().fg(self.theme.mute)));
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
                        .bg(self.theme.turn)
                        .fg(Color::Black)
                        .add_modifier(Modifier::BOLD),
                ));
            } else {
                spans.push(Span::styled(clipped, Style::default().fg(self.theme.mute)));
            }
        }
        f.render_widget(Paragraph::new(Line::from(spans)), inner);
    }

    fn draw_body(&mut self, f: &mut Frame<'_>, area: Rect) {
        let step = self.current_step();
        let (question, help) = self.question_for(step);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(self.theme.border))
            .title(Span::styled(
                format!(" {question} "),
                Style::default()
                    .fg(self.theme.agent)
                    .add_modifier(Modifier::BOLD),
            ));

        let inner = block.inner(area);
        f.render_widget(block, area);
        self.hits.body = inner;
        self.hits.list = Rect::default();
        self.hits.option_heights.clear();

        if let BodyMode::TextEdit { buffer, for_step } = &self.mode {
            let hint = match for_step {
                StepId::Band(_) => match self.band_edit {
                    Some(BandEdit::Effort(_)) => {
                        "effort overlay · blank = agent default · Enter keep · Esc cancel"
                    }
                    Some(BandEdit::Speed(_)) => {
                        "speed overlay · blank = omit · Enter keep · Esc cancel"
                    }
                    _ => "opaque model id for the browse agent · Enter keep · Esc cancel",
                },
                StepId::BuildIters | StepId::SwarmWorkers => {
                    "type a positive integer · Enter keep · Esc cancel"
                }
                StepId::Image => "type an OCI image tag · Enter keep · Esc cancel",
                _ => "type a value · Enter keep · Esc cancel",
            };
            let placeholder = match for_step {
                StepId::Band(_) => match self.band_edit {
                    Some(BandEdit::Effort(_)) => "high",
                    Some(BandEdit::Speed(_)) => "true",
                    _ => "model-id",
                },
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
                    Span::styled("> ", Style::default().fg(self.theme.turn)),
                    Span::styled(
                        format!("{placeholder} "),
                        Style::default()
                            .fg(self.theme.mute)
                            .add_modifier(Modifier::ITALIC),
                    ),
                    Span::styled("█", Style::default().fg(self.theme.turn)),
                ])
            } else {
                Line::from(vec![
                    Span::styled("> ", Style::default().fg(self.theme.turn)),
                    Span::styled(buffer.clone(), Style::default().fg(self.theme.agent)),
                    Span::styled("█", Style::default().fg(self.theme.turn)),
                ])
            };
            let lines = vec![
                Line::from(Span::styled(
                    "Type your own answer",
                    Style::default()
                        .fg(self.theme.turn)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(help, Style::default().fg(self.theme.mute))),
                Line::from(""),
                input_line,
                Line::from(""),
                Line::from(Span::styled(hint, Style::default().fg(self.theme.mute))),
            ];
            f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
            return;
        }

        if step == StepId::Confirm {
            self.draw_confirm(f, inner, help);
            return;
        }

        let mut lines: Vec<Line<'_>> = vec![
            Line::from(Span::styled(help, Style::default().fg(self.theme.mute))),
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
                        .bg(self.theme.turn)
                        .fg(Color::Black)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(self.theme.agent)
                };
                let detail_style = if selected {
                    Style::default()
                        .bg(self.theme.turn)
                        .fg(Color::Rgb(0x30, 0x28, 0x40))
                } else {
                    Style::default().fg(self.theme.mute)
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
            .style(Style::default().bg(self.theme.bg))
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
                Paragraph::new(Span::styled(
                    scroll_hint,
                    Style::default().fg(self.theme.mute),
                )),
                hint_area,
            );
        }
    }

    fn draw_confirm(&mut self, f: &mut Frame<'_>, area: Rect, help: &str) {
        let r = &self.draft;
        let mut lines = vec![
            Line::from(Span::styled(help, Style::default().fg(self.theme.mute))),
            Line::from(""),
        ];
        match self.flow {
            WizardFlow::Init => {
                let iters = r
                    .max_iters
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "∞".into());
                let build = format!(
                    "max_iters={iters}, judge={}",
                    r.token_savings || r.build_judge
                );
                for (name, list) in [
                    ("low", r.low.as_slice()),
                    ("medium", r.medium.as_slice()),
                    ("high", r.high.as_slice()),
                    ("ultra", r.ultra.as_slice()),
                ] {
                    let summary = if list.is_empty() {
                        "(empty)".into()
                    } else {
                        list.iter()
                            .map(format_candidate)
                            .collect::<Vec<_>>()
                            .join(" → ")
                    };
                    lines.push(review_line(&self.theme, name, &summary));
                }
                lines.push(review_line(
                    &self.theme,
                    "permission",
                    perm_kebab(r.permission),
                ));
                lines.push(review_line(
                    &self.theme,
                    "token savings",
                    if r.token_savings {
                        "on — two reusable sessions; no delegation"
                    } else {
                        "off"
                    },
                ));
                lines.push(review_line(&self.theme, "build", &build));
                lines.push(review_line(
                    &self.theme,
                    "recovery",
                    if r.recovery { "on" } else { "off" },
                ));
                let swarm = if r.swarm_enabled && !r.token_savings {
                    format!("on, max_workers={}", r.swarm_max_workers)
                } else {
                    "off".into()
                };
                lines.push(review_line(&self.theme, "swarm", &swarm));
                if r.role_overrides_enabled && roles_any_set(&r.roles) {
                    lines.push(review_line(
                        &self.theme,
                        "roles",
                        &format_roles_summary(&r.roles),
                    ));
                } else {
                    lines.push(review_line(&self.theme, "roles", "(inherit defaults)"));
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
                lines.push(review_line(&self.theme, "sandbox", &sandbox));
                lines.push(review_line(
                    &self.theme,
                    "sensors",
                    "scaffold folder + README (authoring: yokai skill / junji plan)",
                ));
                lines.push(review_line(
                    &self.theme,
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
        } else if matches!(self.current_step(), StepId::Band(_)) {
            " space toggle  ·  < > order  ·  e/s effort/speed  ·  [ ] browse agent  ·  enter next  ·  esc dismiss"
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
            Paragraph::new(Line::from(Span::styled(
                text,
                Style::default().fg(self.theme.mute),
            ))),
            area,
        );
    }
}

fn review_line(theme: &yokai::tui::Theme, key: &str, value: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {key:<12}"), Style::default().fg(theme.mute)),
        Span::styled(value.to_string(), Style::default().fg(theme.agent)),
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
        ("repair", roles.repair.as_ref()),
        ("fix", roles.fix.as_ref()),
    ] {
        if let Some(t) = ov.and_then(|o| o.tier) {
            parts.push(format!("{name}={}", t.as_str()));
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
    fn model_fetch_error_banner_on_band_steps() {
        assert!(shows_model_fetch_error(StepId::Band(yokai::ModelTier::Low)));
        assert!(shows_model_fetch_error(StepId::Band(
            yokai::ModelTier::Medium
        )));
        assert!(!shows_model_fetch_error(StepId::Agent));
        assert!(!shows_model_fetch_error(StepId::Permission));
    }

    #[test]
    fn selected_band_index_parses_checked_rows() {
        assert_eq!(
            selected_band_index("[x] 2. claude / opus effort=high"),
            Some(1)
        );
        assert_eq!(selected_band_index("[ ] opus"), None);
        assert_eq!(selected_band_index("browse: claude"), None);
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
