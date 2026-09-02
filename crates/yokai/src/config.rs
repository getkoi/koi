//! Run configuration and the canonical paths within a junji project home / working folder.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tori::PermissionMode;

/// Durable project home at the repo root (framework ADR-0004).
pub const DEFAULT_PROJECT_HOME: &str = ".koi";

/// Default volatile working folder (framework ADR-0004).
pub const DEFAULT_WORKING_FOLDER: &str = ".koi/run";

/// Optional once-per-sandbox setup hook in the project home.
pub const SETUP_SCRIPT_NAME: &str = "sandbox-setup.sh";

/// Durable project-home Dockerfile that builds the sandbox OCI image (ADR-0028).
pub const SANDBOX_DOCKERFILE_NAME: &str = "Dockerfile.sandbox";

/// Derive the project home from a working-folder path.
///
/// `.koi/run` → `.koi`. Any other path is treated as its own project home.
pub fn project_home_of(working_folder: &Path) -> PathBuf {
    match working_folder.file_name().and_then(|s| s.to_str()) {
        Some("run") => working_folder
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| working_folder.to_path_buf()),
        _ => working_folder.to_path_buf(),
    }
}

/// Which turn role a profile applies to (ADR-0038). Repair inherits run defaults
/// and is not a first-class slot; sensors are non-agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoleKind {
    Plan,
    Coder,
    Judge,
    Seal,
    Triage,
}

impl RoleKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Plan => "plan",
            Self::Coder => "coder",
            Self::Judge => "judge",
            Self::Seal => "seal",
            Self::Triage => "triage",
        }
    }
}

/// Fully resolved agent/model/effort for one role after inheritance (ADR-0038).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRole {
    pub agent: String,
    pub model: Option<String>,
    pub effort: Option<String>,
}

/// Per-role profiles for plan / coder / judge / seal / triage (ADR-0038).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleProfiles {
    pub plan: ResolvedRole,
    pub coder: ResolvedRole,
    pub judge: ResolvedRole,
    pub seal: ResolvedRole,
    pub triage: ResolvedRole,
}

impl RoleProfiles {
    /// All five roles copy the same agent/model/effort (test and single-agent defaults).
    pub fn from_defaults(
        agent: impl Into<String>,
        model: Option<String>,
        effort: Option<String>,
    ) -> Self {
        let role = ResolvedRole {
            agent: agent.into(),
            model,
            effort,
        };
        Self {
            plan: role.clone(),
            coder: role.clone(),
            judge: role.clone(),
            seal: role.clone(),
            triage: role,
        }
    }

    pub fn get(&self, kind: RoleKind) -> &ResolvedRole {
        match kind {
            RoleKind::Plan => &self.plan,
            RoleKind::Coder => &self.coder,
            RoleKind::Judge => &self.judge,
            RoleKind::Seal => &self.seal,
            RoleKind::Triage => &self.triage,
        }
    }
}

/// Optional per-role overrides in `config.yml` `roles:` (ADR-0038).
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleOverride {
    pub agent: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
}

/// The `roles:` block — unknown role keys fail parse via `deny_unknown_fields`.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RolesFileConfig {
    pub plan: Option<RoleOverride>,
    pub coder: Option<RoleOverride>,
    pub judge: Option<RoleOverride>,
    pub seal: Option<RoleOverride>,
    pub triage: Option<RoleOverride>,
}

#[derive(Debug, Clone)]
pub struct RunConfig {
    /// Git repo the agent works in (cwd for the connector). Default: current dir.
    pub repo: PathBuf,
    /// Junji working folder. Default: [`.koi/run`](DEFAULT_WORKING_FOLDER).
    pub working_folder: PathBuf,
    /// Default agent (`claude` | `cursor` | `opencode` | `codex`) — inheritance root for roles.
    pub agent: String,
    /// Desired model id, passed opaquely to the agent (`--model`). `None` ⇒ the
    /// agent's default. The driver never enumerates or interprets this string.
    pub model: Option<String>,
    /// Desired effort/reasoning level, passed opaquely to the agent. `None` ⇒ the
    /// agent's default. Alias for ACP `ThoughtLevel` (merged into
    /// [`Self::session_options`]); skipped with a notice when the agent has no
    /// ThoughtLevel selector (Cursor).
    pub effort: Option<String>,
    /// Opaque ACP session-config overrides keyed by category / id / name
    /// (e.g. `Mode`, `reasoning`, `fast`).
    pub session_options: std::collections::BTreeMap<String, String>,
    /// Wall-clock budget per agent turn; `None` ⇒ tori default (30m).
    pub agent_timeout: Option<std::time::Duration>,
    /// Wall-clock budget per computational sensor; `None` ⇒ tori default (15m).
    pub sensor_timeout: Option<std::time::Duration>,
    /// Proceed through `[gated]` phases instead of halting at them — the human
    /// go-ahead for an unattended run. On by default for bare `yokai`; off with
    /// `--guarded`.
    pub allow_gated: bool,
    /// Run exactly one phase then stop (`--once`) instead of looping until a halt.
    pub run_once: bool,
    /// How much the agent may do without a human.
    pub permission: PermissionMode,
    /// Build loop tuning (`build:` in config.yml): max_iters, judge, guides.
    pub build: BuildConfig,
    /// Optional inside-phase fan-out (ADR-0045). Off when omitted.
    pub swarm: SwarmConfig,
    /// Recovery on/off (ADR-0044). Default on: repair plus diagnose → fix → re-enter.
    /// Off is fail-fast Halt on a contract/Build miss.
    pub recovery: bool,
    /// Resolved per-role agent/model/effort (ADR-0038). Plan/coder/judge/seal/triage
    /// turns use these; repair uses the top-level defaults.
    pub roles: RoleProfiles,
    /// Run-wide cost ceiling in US dollars (`--max-cost`); `None` ⇒ unbounded (the
    /// account balance is the only bound). A per-run launch choice, never config
    /// (ADR-0010) — checked pre-turn against the ledger's summed `cost_usd`. The
    /// preferred meter, since it's agent-reported.
    pub max_cost: Option<f64>,
    /// Run-wide token ceiling (`--max-tokens`); `None` ⇒ unbounded. The fallback
    /// meter when the agent doesn't report cost — checked pre-turn against the
    /// ledger's summed `tokens`.
    pub max_tokens: Option<u64>,
    /// Cockpit theme override (`--theme` / `YOKAI_THEME`). `None` ⇒ **terminal**
    /// (ADR-0042). Hours are opt-in via the flag or the `[t]` cycle.
    pub theme: Option<ThemeHour>,
    /// Sandbox run mode (ADR-0024 / ADR-0027). When enabled, host `yokai` is a thin
    /// launcher unless `--host` or `YOKAI_SANDBOX_INNER` is set.
    pub sandbox: SandboxConfig,
}

/// Which host engine runs the sandbox VM (ADR-0024). Default [`SandboxBackend::Docker`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SandboxBackend {
    #[default]
    Docker,
    Apple,
}

impl SandboxBackend {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Docker => "docker",
            Self::Apple => "apple",
        }
    }
}

/// Default VM RAM for Apple Container creates (ADR-0026). Apple's CLI default is
/// 1 GiB — too tight for yokai + agent + gate; we raise it unless overridden.
pub const APPLE_DEFAULT_MEMORY: &str = "8g";

/// Default VM CPUs for Apple Container creates (ADR-0026). Matches Apple's CLI default.
pub const APPLE_DEFAULT_CPUS: u32 = 4;

/// Resolved sandbox settings from `.koi/sandbox.yml` (ADR-0027). `enabled` defaults
/// off; `name` is derived from the repo basename when unset. `image` is required when
/// enabled (both backends).
#[derive(Debug, Clone, Default)]
pub struct SandboxConfig {
    pub enabled: bool,
    /// Host engine; default docker.
    pub backend: SandboxBackend,
    /// Explicit sandbox name from config; `None` ⇒ derive `yokai-<repo-basename>`.
    pub name: Option<String>,
    /// Repo-owned OCI image; required when [`Self::enabled`].
    pub image: Option<String>,
    /// Apple VM memory for `container run --memory` (e.g. `8g`). Docker ignores.
    /// Resolved via [`Self::resolved_memory`].
    pub memory: Option<String>,
    /// Apple VM CPUs for `container run --cpus`. Docker ignores.
    /// Resolved via [`Self::resolved_cpus`].
    pub cpus: Option<u32>,
}

impl SandboxConfig {
    /// Declared OCI image (empty if unset).
    pub fn resolved_image(&self) -> &str {
        self.image
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("")
    }

    /// Resolved Apple VM memory string for `container run --memory`.
    pub fn resolved_memory(&self) -> &str {
        self.memory
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(APPLE_DEFAULT_MEMORY)
    }

    /// Resolved Apple VM CPU count for `container run --cpus`.
    pub fn resolved_cpus(&self) -> u32 {
        self.cpus.unwrap_or(APPLE_DEFAULT_CPUS).max(1)
    }

    /// Fail closed when enabled without an image, or when Apple memory/cpus are malformed.
    pub fn validate(&self) -> Result<()> {
        if self.enabled {
            let img = self.resolved_image();
            if img.is_empty() {
                anyhow::bail!(
                    "sandbox.enabled requires `image` in .koi/sandbox.yml \
                     (repo-owned OCI image — ADR-0027)"
                );
            }
        }
        if self.backend == SandboxBackend::Apple {
            let mem = self.resolved_memory();
            parse_memory_bytes(mem).with_context(|| {
                format!(
                    "sandbox.memory `{mem}` is not a valid Apple Container size \
                     (examples: 8g, 8192m, 4gb)"
                )
            })?;
            if self.cpus == Some(0) {
                anyhow::bail!("sandbox.cpus must be >= 1");
            }
        }
        Ok(())
    }
}

/// Parse an Apple/`container` memory string (`8g`, `8192m`, `2048mb`, …) into bytes.
pub fn parse_memory_bytes(s: &str) -> Result<u64> {
    let s = s.trim();
    if s.is_empty() {
        anyhow::bail!("empty memory size");
    }
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 {
        anyhow::bail!("memory size must start with a number");
    }
    let n: u64 = s[..i]
        .parse()
        .with_context(|| format!("memory size number `{}`", &s[..i]))?;
    let unit = s[i..].trim().to_ascii_lowercase();
    let mult = match unit.as_str() {
        "" | "b" => 1u64,
        "k" | "kb" => 1024,
        "m" | "mb" => 1024 * 1024,
        "g" | "gb" => 1024 * 1024 * 1024,
        other => anyhow::bail!("unknown memory unit `{other}` (use b/k/m/g or kb/mb/gb)"),
    };
    n.checked_mul(mult)
        .ok_or_else(|| anyhow::anyhow!("memory size overflows u64"))
}

/// Cockpit theme — four pastel hours (ADR-0023) plus **terminal** inherit (ADR-0042).
/// A launch preference only; never written to `config.yml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeHour {
    Yoru,
    Yoi,
    Asa,
    Hiru,
    /// Named ANSI + `Reset` — follow the emulator palette. Not an hour.
    Terminal,
}

impl ThemeHour {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Terminal)
    }
}

/// Build loop knobs (Plan → Build → Seal). The gate and the judge's advisory-only
/// authority are junji's contract, not configurable here.
#[derive(Debug, Clone)]
pub struct BuildConfig {
    /// Max coder iterations for the Build act. `None` ⇒ unbounded (ADR-0044).
    /// `Some(0)` still means run zero iterations.
    pub max_iters: Option<u32>,
    /// Run the advisory review judge each iteration.
    pub judge: bool,
    /// Model for the judge's review turn; `None` ⇒ reuse `model`.
    pub judge_model: Option<String>,
    /// Feedforward guide files the coder reads first (besides CONTEXT/METHOD).
    pub guides: Vec<PathBuf>,
}

/// Optional Build fan-out (ADR-0045). `enabled: false` and `max_workers: 8` when omitted.
#[derive(Debug, Clone)]
pub struct SwarmConfig {
    pub enabled: bool,
    /// Item cap and concurrency. Default 8.
    pub max_workers: u32,
}

impl Default for SwarmConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            max_workers: DEFAULT_MAX_WORKERS,
        }
    }
}

/// Default `swarm.max_workers` (item cap and concurrency).
pub const DEFAULT_MAX_WORKERS: u32 = 8;

impl RunConfig {
    /// Durable project home (`.koi/`) derived from [`Self::working_folder`].
    pub fn project_home(&self) -> PathBuf {
        project_home_of(&self.working_folder)
    }

    pub fn backlog_path(&self) -> PathBuf {
        self.working_folder.join("BACKLOG.md")
    }

    pub fn method_path(&self) -> PathBuf {
        self.working_folder.join("METHOD.md")
    }

    pub fn context_path(&self) -> PathBuf {
        self.working_folder.join("CONTEXT.md")
    }

    /// Durable gate in the project home: exit 0 ⇒ the phase passed verification.
    /// Durable sensors folder — atomic `*.sh` scripts composing the gate (ADR-0029).
    pub fn sensors_dir(&self) -> PathBuf {
        self.project_home().join(crate::sensors::SENSORS_DIR_NAME)
    }

    /// Optional once-per-sandbox setup hook in the project home.
    pub fn sandbox_setup_script(&self) -> PathBuf {
        self.project_home().join(SETUP_SCRIPT_NAME)
    }

    /// Durable Dockerfile recipe for the sandbox image (ADR-0028).
    pub fn sandbox_dockerfile(&self) -> PathBuf {
        self.project_home().join(SANDBOX_DOCKERFILE_NAME)
    }

    pub fn ledger_path(&self) -> PathBuf {
        self.working_folder.join("ledger.jsonl")
    }

    /// The session log — the per-turn counterpart to the per-phase ledger (ADR-0009).
    pub fn sessions_path(&self) -> PathBuf {
        self.working_folder.join("sessions.jsonl")
    }

    /// In-flight ACP session handle (ADR-0041) — crash-safe, not the session log.
    pub fn live_session_path(&self) -> PathBuf {
        self.working_folder.join("live-session.json")
    }

    /// The recovery index (ADR-0044) — driver-owned. Episode bodies live in [`Self::saves_dir`].
    pub fn recovery_path(&self) -> PathBuf {
        self.working_folder.join("RECOVERY.md")
    }

    /// Recovery episode documents (ADR-0044). Excluded from the clean-tree check.
    pub fn saves_dir(&self) -> PathBuf {
        self.working_folder.join("saves")
    }

    /// The Build feedback thread, in the working folder (yokai is its sole
    /// writer). Diagnose reads this path on a non-converged Build (ADR-0044).
    pub fn feedback_path(&self) -> PathBuf {
        self.working_folder.join("FEEDBACK.md")
    }

    /// Resolved profile for a turn role (ADR-0038).
    pub fn role(&self, kind: RoleKind) -> &ResolvedRole {
        self.roles.get(kind)
    }

    /// Distinct agents referenced by the default or any role — for doctor / sandbox
    /// union bake (ADR-0038). Stable order: default first, then role order.
    pub fn agents_in_use(&self) -> Vec<String> {
        let mut out = Vec::new();
        let push = |out: &mut Vec<String>, a: &str| {
            if !out.iter().any(|x| x == a) {
                out.push(a.to_string());
            }
        };
        push(&mut out, &self.agent);
        for kind in [
            RoleKind::Plan,
            RoleKind::Coder,
            RoleKind::Judge,
            RoleKind::Seal,
            RoleKind::Triage,
        ] {
            push(&mut out, &self.role(kind).agent);
        }
        out
    }
}

/// Resolve one role override against the top-level inheritance root (ADR-0038).
///
/// Same-agent: omitted model/effort inherit from the root. Cross-agent: omitted
/// model/effort become `None` (agent defaults) — do not carry the previous agent's
/// values. `legacy_model` folds `judge_model` / `recovery.model` when the role omits
/// `model`.
fn resolve_role(
    root_agent: &str,
    root_model: &Option<String>,
    root_effort: &Option<String>,
    ov: Option<&RoleOverride>,
    legacy_model: Option<&str>,
) -> ResolvedRole {
    let agent = ov
        .and_then(|o| o.agent.as_deref())
        .unwrap_or(root_agent)
        .to_string();
    let same_agent = agent == root_agent;
    let model = ov
        .and_then(|o| o.model.clone())
        .or_else(|| legacy_model.map(str::to_string))
        .or_else(|| if same_agent { root_model.clone() } else { None });
    let effort = ov.and_then(|o| o.effort.clone()).or_else(|| {
        if same_agent {
            root_effort.clone()
        } else {
            None
        }
    });
    ResolvedRole {
        agent,
        model,
        effort,
    }
}

fn resolve_roles(
    root_agent: &str,
    root_model: &Option<String>,
    root_effort: &Option<String>,
    file: Option<&RolesFileConfig>,
    judge_model_legacy: Option<&str>,
    triage_model_legacy: Option<&str>,
) -> RoleProfiles {
    let empty = RolesFileConfig::default();
    let f = file.unwrap_or(&empty);
    RoleProfiles {
        plan: resolve_role(root_agent, root_model, root_effort, f.plan.as_ref(), None),
        coder: resolve_role(root_agent, root_model, root_effort, f.coder.as_ref(), None),
        judge: resolve_role(
            root_agent,
            root_model,
            root_effort,
            f.judge.as_ref(),
            judge_model_legacy,
        ),
        seal: resolve_role(root_agent, root_model, root_effort, f.seal.as_ref(), None),
        triage: resolve_role(
            root_agent,
            root_model,
            root_effort,
            f.triage.as_ref(),
            triage_model_legacy,
        ),
    }
}

/// How much the agent may do without a human — the config-file spelling of
/// [`PermissionMode`].
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PermissionChoice {
    ApproveAll,
    ApproveReads,
    DenyAll,
}

impl From<PermissionChoice> for PermissionMode {
    fn from(p: PermissionChoice) -> Self {
        match p {
            PermissionChoice::ApproveAll => PermissionMode::ApproveAll,
            PermissionChoice::ApproveReads => PermissionMode::ApproveReads,
            PermissionChoice::DenyAll => PermissionMode::DenyAll,
        }
    }
}

/// `.koi/run/config.yml` — the driver's per-run settings (ADR-0007 / ADR-0004).
/// Every field is optional; a missing file or field falls back through [`resolve`].
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectConfig {
    pub agent: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// Opaque ACP session-config map (category/id/name → value).
    #[serde(default)]
    pub session_options: Option<std::collections::BTreeMap<String, String>>,
    /// Agent turn wall-clock seconds; omit ⇒ 1800 (30m).
    pub agent_timeout_secs: Option<u64>,
    /// Sensor wall-clock seconds; omit ⇒ 900 (15m).
    pub sensor_timeout_secs: Option<u64>,
    pub permission: Option<PermissionChoice>,
    pub recovery: Option<RecoveryFileConfig>,
    /// Build loop knobs (`max_iters`, `judge`, `guides`).
    pub build: Option<BuildFileConfig>,
    /// Per-role agent/model/effort overrides (ADR-0038).
    pub roles: Option<RolesFileConfig>,
    /// Optional inside-phase fan-out (ADR-0045).
    pub swarm: Option<SwarmFileConfig>,
}

/// `.koi/sandbox.yml` — durable sandbox declaration (ADR-0027). Flat keys (not nested).
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SandboxFileConfig {
    pub enabled: Option<bool>,
    pub backend: Option<SandboxBackend>,
    pub name: Option<String>,
    /// Repo-owned OCI image — required when enabled.
    pub image: Option<String>,
    /// Apple VM memory for `container run --memory` (default `8g`). Docker ignores.
    pub memory: Option<String>,
    /// Apple VM CPUs for `container run --cpus` (default 4). Docker ignores.
    pub cpus: Option<u32>,
}

/// `recovery:` in `config.yml` (ADR-0044) — a boolean, or a legacy 0010 mapping.
#[derive(Debug, Clone)]
pub struct RecoveryFileConfig {
    pub enabled: bool,
    /// Present only when a legacy mapping set `model`; folded into `roles.triage`.
    pub legacy_model: Option<String>,
}

impl<'de> Deserialize<'de> for RecoveryFileConfig {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct LegacyMap {
            repair: Option<bool>,
            triage: Option<bool>,
            #[serde(rename = "continue")]
            continue_: Option<bool>,
            model: Option<String>,
            max_grants: Option<u32>,
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Flag(bool),
            Map(LegacyMap),
        }
        match Raw::deserialize(deserializer)? {
            Raw::Flag(enabled) => Ok(Self {
                enabled,
                legacy_model: None,
            }),
            Raw::Map(m) => {
                // All-off only when repair is explicitly false and triage/continue
                // are absent or false. Any other mapping → on.
                let _ = m.max_grants; // accepted so legacy files still parse
                let enabled = !(m.repair == Some(false)
                    && m.triage != Some(true)
                    && m.continue_ != Some(true));
                Ok(Self {
                    enabled,
                    legacy_model: m.model,
                })
            }
        }
    }
}

/// The `build:` block in `config.yml`. The gate and the judge's advisory-only
/// authority are junji's contract, not here.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildFileConfig {
    pub max_iters: Option<u32>,
    pub judge: Option<bool>,
    pub judge_model: Option<String>,
    pub guides: Option<Vec<PathBuf>>,
}

/// The `swarm:` block in `config.yml` (ADR-0045, ADR-0047, ADR-0048).
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwarmFileConfig {
    pub enabled: Option<bool>,
    pub max_workers: Option<u32>,
}

pub fn project_config_path(working_folder: &Path) -> PathBuf {
    working_folder.join("config.yml")
}

/// Leftover path from before `build:` lived in config.yml. Doctor warns; yokai
/// does not read this file.
pub fn leftover_tengu_yml(working_folder: &Path) -> PathBuf {
    working_folder.join("tengu.yml")
}

pub fn sandbox_config_path(project_home: &Path) -> PathBuf {
    project_home.join("sandbox.yml")
}

/// Read `config.yml` if present; a missing file is the empty config (all defaults).
pub fn load_project(working_folder: &Path) -> Result<ProjectConfig> {
    let path = project_config_path(working_folder);
    match std::fs::read_to_string(&path) {
        Ok(s) => serde_yaml::from_str(&s).with_context(|| format!("parsing {}", path.display())),
        Err(_) => Ok(ProjectConfig::default()),
    }
}

/// Read `.koi/sandbox.yml` if present; a missing file is the empty config (disabled).
pub fn load_sandbox(project_home: &Path) -> Result<SandboxFileConfig> {
    let path = sandbox_config_path(project_home);
    match std::fs::read_to_string(&path) {
        Ok(s) => serde_yaml::from_str(&s).with_context(|| format!("parsing {}", path.display())),
        Err(_) => Ok(SandboxFileConfig::default()),
    }
}

/// The per-invocation inputs [`resolve`] merges over `config.yml` (ADR-0007
/// precedence: flag > file > default). Per-run choices (`allow_gated`, `run_once`)
/// live here only — never in the committed file.
pub struct Overrides {
    pub repo: PathBuf,
    pub working_folder: PathBuf,
    pub agent: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub permission: Option<PermissionMode>,
    pub max_iters: Option<u32>,
    pub allow_gated: bool,
    pub run_once: bool,
    /// Run-wide cost / token ceilings (`--max-cost` / `--max-tokens`). Per-run
    /// launch choices, so they live here only — never in the committed file.
    pub max_cost: Option<f64>,
    pub max_tokens: Option<u64>,
    /// Explicit cockpit theme; `None` ⇒ **terminal** (ADR-0042).
    pub theme: Option<ThemeHour>,
}

/// Build a [`RunConfig`] by merging CLI overrides over `config.yml` /
/// `sandbox.yml` over built-in defaults.
pub fn resolve(cli: Overrides) -> Result<RunConfig> {
    let proj = load_project(&cli.working_folder)?;
    let home = project_home_of(&cli.working_folder);
    let bf = proj.build.unwrap_or_default();
    let build = BuildConfig {
        max_iters: cli.max_iters.or(bf.max_iters),
        judge: bf.judge.unwrap_or(true),
        judge_model: bf.judge_model,
        guides: bf.guides.unwrap_or_default(),
    };
    let recovery_file = proj.recovery;
    let recovery = recovery_file.as_ref().map(|r| r.enabled).unwrap_or(true);
    let swarm_file = proj.swarm.unwrap_or_default();
    let swarm = SwarmConfig {
        enabled: swarm_file.enabled.unwrap_or(false),
        max_workers: swarm_file.max_workers.unwrap_or(DEFAULT_MAX_WORKERS),
    };
    let triage_model_legacy = recovery_file
        .as_ref()
        .and_then(|r| r.legacy_model.as_deref());
    let sf = load_sandbox(&home)?;
    let backend = sf.backend.unwrap_or_default();
    let image = sf.image.filter(|s| !s.is_empty());
    let memory = sf.memory.filter(|s| !s.is_empty());
    let sandbox = SandboxConfig {
        enabled: sf.enabled.unwrap_or(false),
        backend,
        name: sf.name.filter(|n| !n.is_empty()),
        image,
        memory,
        cpus: sf.cpus,
    };
    sandbox.validate()?;
    let agent = cli.agent.or(proj.agent).unwrap_or_else(|| "claude".into());
    let model = cli.model.or(proj.model);
    let effort = cli.effort.or(proj.effort);
    let roles = resolve_roles(
        &agent,
        &model,
        &effort,
        proj.roles.as_ref(),
        build.judge_model.as_deref(),
        triage_model_legacy,
    );
    Ok(RunConfig {
        repo: cli.repo,
        working_folder: cli.working_folder,
        agent,
        model,
        effort,
        session_options: proj.session_options.unwrap_or_default(),
        agent_timeout: proj.agent_timeout_secs.map(std::time::Duration::from_secs),
        sensor_timeout: proj.sensor_timeout_secs.map(std::time::Duration::from_secs),
        allow_gated: cli.allow_gated,
        run_once: cli.run_once,
        permission: cli
            .permission
            .or(proj.permission.map(Into::into))
            .unwrap_or_default(),
        build,
        swarm,
        recovery,
        roles,
        // Per-run launch choices (ADR-0010): straight from the flags, no file
        // fallback — like `allow_gated` / `run_once`.
        max_cost: cli.max_cost,
        max_tokens: cli.max_tokens,
        theme: cli.theme,
        sandbox,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn overrides_in(working_folder: PathBuf) -> Overrides {
        Overrides {
            repo: PathBuf::from("."),
            working_folder,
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
        }
    }

    #[test]
    fn resolve_always_loads_build_without_config() {
        let dir = tempfile::tempdir().unwrap();

        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();

        assert_eq!(cfg.build.max_iters, None);
        assert!(cfg.build.judge);
        assert!(cfg.recovery);
        assert!(!cfg.swarm.enabled);
        assert_eq!(cfg.swarm.max_workers, DEFAULT_MAX_WORKERS);
    }

    #[test]
    fn recovery_bool_parses() {
        let on: ProjectConfig = serde_yaml::from_str("recovery: true\n").unwrap();
        assert!(on.recovery.expect("a recovery key").enabled);
        let off: ProjectConfig = serde_yaml::from_str("recovery: false\n").unwrap();
        assert!(!off.recovery.expect("a recovery key").enabled);
    }

    #[test]
    fn recovery_legacy_mapping_all_off_is_false() {
        let proj: ProjectConfig =
            serde_yaml::from_str("recovery:\n  repair: false\n  triage: false\n").unwrap();
        let r = proj.recovery.expect("a recovery block");
        assert!(!r.enabled);
    }

    #[test]
    fn recovery_legacy_mapping_otherwise_is_true() {
        let proj: ProjectConfig = serde_yaml::from_str(
            "recovery:\n  repair: false\n  triage: true\n  model: opus\n  max_grants: 2\n",
        )
        .unwrap();
        let r = proj.recovery.expect("a recovery block");
        assert!(r.enabled);
        assert_eq!(r.legacy_model.as_deref(), Some("opus"));
    }

    #[test]
    fn recovery_block_rejects_an_unknown_field() {
        let parsed = serde_yaml::from_str::<ProjectConfig>("recovery:\n  bogus: 1\n");
        assert!(parsed.is_err(), "a typo'd recovery key must be rejected");
    }

    #[test]
    fn resolve_defaults_recovery_on_when_no_config() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert!(cfg.recovery);
    }

    #[test]
    fn resolve_reads_recovery_false() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("config.yml"), "recovery: false\n").unwrap();
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert!(!cfg.recovery);
    }

    #[test]
    fn resolve_reads_a_legacy_recovery_block() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("config.yml"),
            "recovery:\n  triage: true\n  max_grants: 3\n  model: opus\n",
        )
        .unwrap();
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert!(cfg.recovery);
        assert_eq!(
            cfg.role(RoleKind::Triage).model.as_deref(),
            Some("opus"),
            "legacy recovery.model folds into roles.triage"
        );
    }

    #[test]
    fn resolve_omitted_max_iters_is_unbounded() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("config.yml"), "build:\n  judge: true\n").unwrap();
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert_eq!(cfg.build.max_iters, None);
    }

    #[test]
    fn resolve_max_iters_zero_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("config.yml"), "build:\n  max_iters: 0\n").unwrap();
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert_eq!(cfg.build.max_iters, Some(0));
    }

    #[test]
    fn sandbox_yml_parses() {
        let s: SandboxFileConfig =
            serde_yaml::from_str("enabled: true\nname: yokai-demo\nimage: my/img:1\n").unwrap();
        assert_eq!(s.enabled, Some(true));
        assert_eq!(s.name.as_deref(), Some("yokai-demo"));
        assert_eq!(s.image.as_deref(), Some("my/img:1"));
    }

    #[test]
    fn sandbox_backend_and_image_resolve_from_yml() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let run = home.join("run");
        std::fs::create_dir_all(&run).unwrap();
        std::fs::write(
            home.join("sandbox.yml"),
            "enabled: true\nbackend: apple\nimage: ubuntu:24.04\n",
        )
        .unwrap();
        let cfg = resolve(overrides_in(run)).unwrap();
        assert_eq!(cfg.sandbox.backend, SandboxBackend::Apple);
        assert_eq!(cfg.sandbox.resolved_image(), "ubuntu:24.04");
        assert_eq!(cfg.sensors_dir(), home.join("sensors"));
        assert_eq!(cfg.project_home(), home);
    }

    #[test]
    fn sandbox_enabled_requires_image() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let run = home.join("run");
        std::fs::create_dir_all(&run).unwrap();
        std::fs::write(home.join("sandbox.yml"), "enabled: true\nbackend: docker\n").unwrap();
        assert!(resolve(overrides_in(run)).is_err());
    }

    #[test]
    fn sandbox_apple_memory_and_cpus_parse() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let run = home.join("run");
        std::fs::create_dir_all(&run).unwrap();
        std::fs::write(
            home.join("sandbox.yml"),
            "enabled: true\nbackend: apple\nimage: node:22\nmemory: 16g\ncpus: 6\n",
        )
        .unwrap();
        let cfg = resolve(overrides_in(run)).unwrap();
        assert_eq!(cfg.sandbox.resolved_memory(), "16g");
        assert_eq!(cfg.sandbox.resolved_cpus(), 6);
    }

    #[test]
    fn sandbox_apple_rejects_bad_memory_and_zero_cpus() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let run = home.join("run");
        std::fs::create_dir_all(&run).unwrap();
        std::fs::write(
            home.join("sandbox.yml"),
            "enabled: true\nbackend: apple\nimage: node:22\nmemory: lots\n",
        )
        .unwrap();
        assert!(resolve(overrides_in(run.clone())).is_err());

        std::fs::write(
            home.join("sandbox.yml"),
            "enabled: true\nbackend: apple\nimage: node:22\ncpus: 0\n",
        )
        .unwrap();
        assert!(resolve(overrides_in(run)).is_err());
    }

    #[test]
    fn parse_memory_bytes_accepts_common_units() {
        assert_eq!(parse_memory_bytes("8g").unwrap(), 8 * 1024 * 1024 * 1024);
        assert_eq!(parse_memory_bytes("8192m").unwrap(), 8192 * 1024 * 1024);
        assert_eq!(parse_memory_bytes("2048mb").unwrap(), 2048 * 1024 * 1024);
        assert_eq!(parse_memory_bytes("1gb").unwrap(), 1024 * 1024 * 1024);
        assert!(parse_memory_bytes("").is_err());
        assert!(parse_memory_bytes("xg").is_err());
    }

    #[test]
    fn sandbox_defaults_disabled_when_absent() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert!(!cfg.sandbox.enabled);
        assert_eq!(cfg.sandbox.backend, SandboxBackend::Docker);
        assert!(cfg.sandbox.name.is_none());
        assert!(cfg.sandbox.image.is_none());
    }

    #[test]
    fn sandbox_yml_rejects_unknown_field() {
        let parsed = serde_yaml::from_str::<SandboxFileConfig>("bogus: 1\n");
        assert!(parsed.is_err());
    }

    #[test]
    fn project_home_of_run_subdir() {
        assert_eq!(
            project_home_of(Path::new(".koi/run")),
            PathBuf::from(".koi")
        );
        assert_eq!(project_home_of(Path::new(".koi")), PathBuf::from(".koi"));
    }

    #[test]
    fn roles_same_agent_inherits_model_and_effort() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("config.yml"),
            "agent: claude\nmodel: opus\neffort: high\nroles:\n  plan:\n    model: fable\n",
        )
        .unwrap();
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert_eq!(cfg.role(RoleKind::Plan).agent, "claude");
        assert_eq!(cfg.role(RoleKind::Plan).model.as_deref(), Some("fable"));
        assert_eq!(cfg.role(RoleKind::Plan).effort.as_deref(), Some("high"));
        // Unmentioned roles fully inherit.
        assert_eq!(cfg.role(RoleKind::Coder).model.as_deref(), Some("opus"));
        assert_eq!(cfg.role(RoleKind::Coder).effort.as_deref(), Some("high"));
    }

    #[test]
    fn roles_cross_agent_does_not_inherit_model_or_effort() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("config.yml"),
            "agent: claude\nmodel: opus\neffort: high\nroles:\n  coder:\n    agent: cursor\n",
        )
        .unwrap();
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert_eq!(cfg.role(RoleKind::Coder).agent, "cursor");
        assert_eq!(cfg.role(RoleKind::Coder).model, None);
        assert_eq!(cfg.role(RoleKind::Coder).effort, None);
        // Default role still inherits.
        assert_eq!(cfg.role(RoleKind::Plan).model.as_deref(), Some("opus"));
    }

    #[test]
    fn roles_unknown_key_is_rejected() {
        let parsed = serde_yaml::from_str::<ProjectConfig>("roles:\n  repair:\n    model: x\n");
        assert!(parsed.is_err(), "unknown role keys must hard-fail");
    }

    #[test]
    fn roles_legacy_judge_model_and_recovery_model() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("config.yml"),
            "agent: claude\nmodel: opus\nrecovery:\n  model: triage-opus\nbuild:\n  judge_model: sonnet\n",
        )
        .unwrap();
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert_eq!(cfg.role(RoleKind::Judge).model.as_deref(), Some("sonnet"));
        assert_eq!(
            cfg.role(RoleKind::Triage).model.as_deref(),
            Some("triage-opus")
        );
    }

    #[test]
    fn roles_file_overrides_legacy_judge_and_recovery_model() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("config.yml"),
            "agent: claude\nmodel: opus\nrecovery:\n  model: legacy-triage\nroles:\n  judge:\n    model: role-judge\n  triage:\n    model: role-triage\nbuild:\n  judge_model: legacy-judge\n",
        )
        .unwrap();
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert_eq!(
            cfg.role(RoleKind::Judge).model.as_deref(),
            Some("role-judge")
        );
        assert_eq!(
            cfg.role(RoleKind::Triage).model.as_deref(),
            Some("role-triage")
        );
    }

    #[test]
    fn roles_cli_defaults_plus_roles_on_top() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("config.yml"),
            "agent: claude\nmodel: opus\nroles:\n  seal:\n    agent: opencode\n    model: flash\n",
        )
        .unwrap();
        let mut o = overrides_in(dir.path().to_path_buf());
        o.agent = Some("cursor".into());
        o.model = Some("grok".into());
        let cfg = resolve(o).unwrap();
        assert_eq!(cfg.agent, "cursor");
        assert_eq!(cfg.model.as_deref(), Some("grok"));
        // Seal keeps its own agent+model; plan inherits CLI defaults (same agent as root).
        assert_eq!(cfg.role(RoleKind::Seal).agent, "opencode");
        assert_eq!(cfg.role(RoleKind::Seal).model.as_deref(), Some("flash"));
        assert_eq!(cfg.role(RoleKind::Plan).agent, "cursor");
        assert_eq!(cfg.role(RoleKind::Plan).model.as_deref(), Some("grok"));
    }

    #[test]
    fn agents_in_use_lists_distinct_agents() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("config.yml"),
            "agent: claude\nroles:\n  coder:\n    agent: cursor\n  seal:\n    agent: opencode\n  judge:\n    agent: cursor\n",
        )
        .unwrap();
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert_eq!(cfg.agents_in_use(), vec!["claude", "cursor", "opencode"]);
    }

    #[test]
    fn swarm_omitted_is_off_with_default_cap() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert!(!cfg.swarm.enabled);
        assert_eq!(cfg.swarm.max_workers, DEFAULT_MAX_WORKERS);
    }

    #[test]
    fn swarm_enabled_defaults_max_workers() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("config.yml"), "swarm:\n  enabled: true\n").unwrap();
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert!(cfg.swarm.enabled);
        assert_eq!(cfg.swarm.max_workers, DEFAULT_MAX_WORKERS);
    }

    #[test]
    fn swarm_max_workers_from_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("config.yml"),
            "swarm:\n  enabled: true\n  max_workers: 3\n",
        )
        .unwrap();
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert_eq!(cfg.swarm.max_workers, 3);
    }

    #[test]
    fn swarm_unknown_field_fails() {
        let parsed = serde_yaml::from_str::<ProjectConfig>("swarm:\n  bogus: 1\n");
        assert!(parsed.is_err());
    }
}
