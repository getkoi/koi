//! Run configuration and the canonical paths within a junji project home / working folder.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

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

/// Which turn role a profile applies to (ADR-0038 / ADR-0049). Sensors are non-agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoleKind {
    Plan,
    Coder,
    Judge,
    Seal,
    Triage,
    Repair,
    Fix,
}

impl RoleKind {
    /// Profile and conversation shared by this role in token savings mode.
    pub fn session_role(self) -> Self {
        match self {
            Self::Plan | Self::Coder | Self::Fix | Self::Seal | Self::Repair => Self::Coder,
            Self::Judge | Self::Triage => Self::Judge,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Plan => "plan",
            Self::Coder => "coder",
            Self::Judge => "judge",
            Self::Seal => "seal",
            Self::Triage => "triage",
            Self::Repair => "repair",
            Self::Fix => "fix",
        }
    }

    /// Repair, Fix, and Diagnose (triage) omit to ultra; the others omit to the phase tag.
    pub fn omits_to_ultra(self) -> bool {
        matches!(self, Self::Triage | Self::Repair | Self::Fix)
    }
}

/// Optional per-role tier lift in `yokai.yml` `roles:` (ADR-0049).
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleOverride {
    pub tier: Option<crate::domain::ModelTier>,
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
    pub repair: Option<RoleOverride>,
    pub fix: Option<RoleOverride>,
}

/// Resolved per-slot tier lifts. `None` means use [`RoleKind::omits_to_ultra`] / the phase tag.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RoleTiers {
    pub plan: Option<crate::domain::ModelTier>,
    pub coder: Option<crate::domain::ModelTier>,
    pub judge: Option<crate::domain::ModelTier>,
    pub seal: Option<crate::domain::ModelTier>,
    pub triage: Option<crate::domain::ModelTier>,
    pub repair: Option<crate::domain::ModelTier>,
    pub fix: Option<crate::domain::ModelTier>,
}

impl RoleTiers {
    pub fn get(&self, kind: RoleKind) -> Option<crate::domain::ModelTier> {
        match kind {
            RoleKind::Plan => self.plan,
            RoleKind::Coder => self.coder,
            RoleKind::Judge => self.judge,
            RoleKind::Seal => self.seal,
            RoleKind::Triage => self.triage,
            RoleKind::Repair => self.repair,
            RoleKind::Fix => self.fix,
        }
    }
}

/// Four ordered candidate lists plus retry-after (ADR-0049).
#[derive(Debug, Clone)]
pub struct TiersConfig {
    pub retry_after_secs: u64,
    pub low: Vec<crate::domain::Candidate>,
    pub medium: Vec<crate::domain::Candidate>,
    pub high: Vec<crate::domain::Candidate>,
    pub ultra: Vec<crate::domain::Candidate>,
}

impl TiersConfig {
    pub const DEFAULT_RETRY_AFTER_SECS: u64 = 3600;

    /// One identical candidate on every band — test fixtures and `--yes` stamp.
    pub fn uniform(
        agent: impl Into<String>,
        model: Option<String>,
        effort: Option<String>,
    ) -> Self {
        let c = crate::domain::Candidate {
            agent: agent.into(),
            model,
            effort,
            speed: None,
        };
        Self {
            retry_after_secs: Self::DEFAULT_RETRY_AFTER_SECS,
            low: vec![c.clone()],
            medium: vec![c.clone()],
            high: vec![c.clone()],
            ultra: vec![c],
        }
    }

    /// Every band holds the same candidates, so a phase's tier changes nothing:
    /// the "one model" setup. Phase tiers are then neither asked for nor required.
    pub fn is_uniform(&self) -> bool {
        self.low == self.medium && self.medium == self.high && self.high == self.ultra
    }

    /// A different model on the high band, so tiers are not uniform (tests).
    pub fn with_distinct_high(mut self) -> Self {
        if let Some(first) = self.high.first_mut() {
            first.model = Some("big-model".into());
        }
        self
    }

    pub fn list(&self, tier: crate::domain::ModelTier) -> &[crate::domain::Candidate] {
        match tier {
            crate::domain::ModelTier::Low => &self.low,
            crate::domain::ModelTier::Medium => &self.medium,
            crate::domain::ModelTier::High => &self.high,
            crate::domain::ModelTier::Ultra => &self.ultra,
        }
    }

    pub fn all_candidates(&self) -> impl Iterator<Item = &crate::domain::Candidate> {
        self.low
            .iter()
            .chain(self.medium.iter())
            .chain(self.high.iter())
            .chain(self.ultra.iter())
    }
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TiersFileConfig {
    pub retry_after_secs: Option<u64>,
    pub low: Option<Vec<crate::domain::Candidate>>,
    pub medium: Option<Vec<crate::domain::Candidate>>,
    pub high: Option<Vec<crate::domain::Candidate>>,
    pub ultra: Option<Vec<crate::domain::Candidate>>,
}

#[derive(Debug, Clone)]
pub struct RunConfig {
    /// Effort-specific execution choices, keyed by backlog phase ID.
    pub phases: std::collections::BTreeMap<String, PhaseOverride>,
    /// Reuse implementation, review, and seal conversations within each phase.
    pub token_savings: bool,
    /// Git repo the agent works in (cwd for the connector). Default: current dir.
    pub repo: PathBuf,
    /// Junji working folder. Default: [`.koi/run`](DEFAULT_WORKING_FOLDER).
    pub working_folder: PathBuf,
    /// Default agent for display / pin (`claude` | `cursor` | `opencode` | `codex`).
    /// Inheritance root is [`Self::tiers`], not this field.
    pub agent: String,
    /// Pin model when CLI `--model` is set; otherwise unused for the walk.
    pub model: Option<String>,
    /// Pin effort when CLI `--effort` is set; otherwise unused for the walk.
    pub effort: Option<String>,
    /// When set, this launch skips the candidate walk (CLI `--agent`/`--model`/`--effort`).
    pub pin: Option<crate::domain::Candidate>,
    /// Ordered candidate lists per capability band (ADR-0049).
    pub tiers: TiersConfig,
    /// Opaque ACP session-config overrides keyed by category / id / name
    /// (e.g. `Mode`, `reasoning`, `fast`).
    pub session_options: std::collections::BTreeMap<String, String>,
    /// Wall-clock budget per agent turn; `None` ⇒ tori default (30m).
    pub agent_timeout: Option<std::time::Duration>,
    /// Wall-clock budget per computational sensor; `None` ⇒ tori default (15m).
    pub sensor_timeout: Option<std::time::Duration>,
    /// Proceed through `[gated]` phases instead of halting at them — the human
    /// go-ahead for an unattended run. Requires explicit `--allow-gated`; off by default.
    pub allow_gated: bool,
    /// Run exactly one phase then stop (`--once`) instead of looping until a halt.
    pub run_once: bool,
    /// Build loop tuning (`build:` in yokai.yml): max_iters, judge, guides.
    pub build: BuildConfig,
    /// Recovery on/off (ADR-0044). Default on: repair plus diagnose → fix → re-enter.
    /// Off is fail-fast Halt on a contract/Build miss.
    pub recovery: bool,
    /// Diagnose cycles recovery may spend on one phase per launch before it Halts.
    /// Defaults to [`DEFAULT_RECOVERY_CYCLES`]; `None` ⇒ unbounded, only when the
    /// settings say `recovery_cycles: unlimited` (ADR-0081).
    pub recovery_cycles: Option<u32>,
    /// Per-slot tier lifts (ADR-0049). Plan/coder/judge/seal omit to the phase tag;
    /// repair/fix/triage omit to ultra.
    pub roles: RoleTiers,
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

/// Resolved sandbox settings from `.koi/yokai.yml sandbox:` (ADR-0027). `enabled` defaults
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
                    "sandbox.enabled requires `image` in .koi/yokai.yml sandbox: \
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

/// Cockpit theme — yoru / hiru plus **terminal** inherit (ADR-0042).
/// yoi and asa are CLI aliases for yoru. A launch preference only; never written to `yokai.yml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeHour {
    Yoru,
    Hiru,
    /// Named ANSI + `Reset` — follow the emulator palette. Not an hour.
    Terminal,
}

impl ThemeHour {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Terminal)
    }
}

/// The Budget when neither `--max-iters` nor `build.max_iters` sets one (ADR-0081).
pub const DEFAULT_MAX_ITERS: u32 = 3;

/// Recovery's Diagnose cycles per phase when `recovery_cycles` is unset (ADR-0081).
pub const DEFAULT_RECOVERY_CYCLES: u32 = 3;

/// A limit as written in `yokai.yml` (`build.max_iters`, `recovery_cycles`): a
/// count, or the word `unlimited`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IterLimit {
    Count(u32),
    Unlimited,
}

impl<'de> Deserialize<'de> for IterLimit {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Count(u32),
            Word(String),
        }
        match Raw::deserialize(d) {
            Ok(Raw::Count(n)) => Ok(Self::Count(n)),
            Ok(Raw::Word(w)) if w == "unlimited" => Ok(Self::Unlimited),
            _ => Err(serde::de::Error::custom(
                "expected a whole number (0 or more) or `unlimited`",
            )),
        }
    }
}

/// The effective Budget: the flag, then the file, then [`DEFAULT_MAX_ITERS`].
/// `None` is unbounded, reachable only through `max_iters: unlimited`.
pub fn resolve_max_iters(cli: Option<u32>, file: Option<IterLimit>) -> Option<u32> {
    resolve_limit(cli, file, DEFAULT_MAX_ITERS)
}

fn resolve_limit(cli: Option<u32>, file: Option<IterLimit>, default: u32) -> Option<u32> {
    match cli.map(IterLimit::Count).or(file) {
        None => Some(default),
        Some(IterLimit::Count(n)) => Some(n),
        Some(IterLimit::Unlimited) => None,
    }
}

/// Build loop knobs (Plan → Build → Seal). The gate and the judge's advisory-only
/// authority are junji's contract, not configurable here.
#[derive(Debug, Clone)]
pub struct BuildConfig {
    /// Max coder iterations for the Build act. Defaults to [`DEFAULT_MAX_ITERS`];
    /// `None` ⇒ unbounded, only when the settings say `unlimited` (ADR-0081).
    /// `Some(0)` still means run zero iterations.
    pub max_iters: Option<u32>,
    /// Run the advisory review judge each iteration.
    pub judge: bool,
    /// Model for the judge's review turn; `None` ⇒ reuse `model`.
    pub judge_model: Option<String>,
    /// Feedforward guide files the coder reads first (besides CONTEXT/METHOD).
    pub guides: Vec<PathBuf>,
}

impl RunConfig {
    /// Durable project home (`.koi/`) derived from [`Self::working_folder`].
    pub fn project_home(&self) -> PathBuf {
        project_home_of(&self.working_folder)
    }

    pub fn backlog_path(&self) -> PathBuf {
        crate::board::progress_path(&self.working_folder)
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

    /// Capability band this turn kind walks (ADR-0049).
    pub fn resolved_tier(
        &self,
        kind: RoleKind,
        phase: crate::domain::ModelTier,
    ) -> crate::domain::ModelTier {
        let kind = if self.token_savings {
            kind.session_role()
        } else {
            kind
        };
        self.roles.get(kind).unwrap_or(if kind.omits_to_ultra() {
            crate::domain::ModelTier::Ultra
        } else {
            phase
        })
    }

    /// Preferred (first) candidate for a turn kind, honoring pin.
    pub fn preferred_candidate(
        &self,
        kind: RoleKind,
        phase: crate::domain::ModelTier,
    ) -> Option<&crate::domain::Candidate> {
        if let Some(p) = &self.pin {
            return Some(p);
        }
        self.tiers.list(self.resolved_tier(kind, phase)).first()
    }

    /// Agent string for display / session recording before a walk picks a fallback.
    pub fn display_agent(&self, kind: RoleKind, phase: crate::domain::ModelTier) -> &str {
        self.preferred_candidate(kind, phase)
            .map(|c| c.agent.as_str())
            .unwrap_or(self.agent.as_str())
    }

    /// Distinct agents across every candidate (and pin) — doctor / sandbox union.
    pub fn agents_in_use(&self) -> Vec<String> {
        let mut out = Vec::new();
        let push = |out: &mut Vec<String>, a: &str| {
            if !out.iter().any(|x| x == a) {
                out.push(a.to_string());
            }
        };
        if let Some(p) = &self.pin {
            push(&mut out, &p.agent);
        }
        for c in self.tiers.all_candidates() {
            push(&mut out, &c.agent);
        }
        if out.is_empty() {
            push(&mut out, &self.agent);
        }
        out
    }

    /// Fixture used by unit tests that construct a `RunConfig` by hand.
    pub fn for_tests(agent: &str) -> Self {
        Self {
            phases: Default::default(),
            token_savings: false,
            repo: PathBuf::from("."),
            working_folder: PathBuf::from(DEFAULT_WORKING_FOLDER),
            agent: agent.into(),
            model: None,
            effort: None,
            pin: None,
            tiers: TiersConfig::uniform(agent, None, None),
            session_options: Default::default(),
            agent_timeout: None,
            sensor_timeout: None,
            allow_gated: false,
            run_once: false,
            build: BuildConfig {
                max_iters: Some(1),
                judge: false,
                judge_model: None,
                guides: vec![],
            },
            recovery: true,
            recovery_cycles: Some(DEFAULT_RECOVERY_CYCLES),
            roles: RoleTiers::default(),
            max_cost: None,
            max_tokens: None,
            theme: None,
            sandbox: SandboxConfig::default(),
        }
    }
}

fn resolve_role_tiers(file: Option<&RolesFileConfig>) -> RoleTiers {
    let empty = RolesFileConfig::default();
    let f = file.unwrap_or(&empty);
    RoleTiers {
        plan: f.plan.as_ref().and_then(|o| o.tier),
        coder: f.coder.as_ref().and_then(|o| o.tier),
        judge: f.judge.as_ref().and_then(|o| o.tier),
        seal: f.seal.as_ref().and_then(|o| o.tier),
        triage: f.triage.as_ref().and_then(|o| o.tier),
        repair: f.repair.as_ref().and_then(|o| o.tier),
        fix: f.fix.as_ref().and_then(|o| o.tier),
    }
}

pub fn validate_tiers(file: Option<&TiersFileConfig>) -> Result<()> {
    require_tiers(file).map(|_| ())
}

fn require_tiers(file: Option<&TiersFileConfig>) -> Result<TiersConfig> {
    let Some(t) = file else {
        anyhow::bail!("yokai.yml has no tiers: block — re-run `yokai`");
    };
    let band = |name: &str,
                list: &Option<Vec<crate::domain::Candidate>>|
     -> Result<Vec<crate::domain::Candidate>> {
        let Some(v) = list else {
            anyhow::bail!(
                "yokai.yml tiers.{name} must list at least one candidate — re-run `yokai`"
            );
        };
        if v.is_empty() || v.iter().any(|c| c.agent.trim().is_empty()) {
            anyhow::bail!(
                "yokai.yml tiers.{name} must list at least one candidate — re-run `yokai`"
            );
        }
        Ok(v.clone())
    };
    Ok(TiersConfig {
        retry_after_secs: t
            .retry_after_secs
            .unwrap_or(TiersConfig::DEFAULT_RETRY_AFTER_SECS),
        low: band("low", &t.low)?,
        medium: band("medium", &t.medium)?,
        high: band("high", &t.high)?,
        ultra: band("ultra", &t.ultra)?,
    })
}

fn compose_pin(cli: &Overrides, tiers: &TiersConfig) -> crate::domain::Candidate {
    let haystack: Vec<&crate::domain::Candidate> = tiers.all_candidates().collect();
    let matched = haystack.iter().copied().find(|c| {
        cli.agent.as_deref().is_none_or(|a| a == c.agent)
            && cli
                .model
                .as_deref()
                .is_none_or(|m| c.model.as_deref() == Some(m))
            && cli
                .effort
                .as_deref()
                .is_none_or(|e| c.effort.as_deref() == Some(e))
    });
    if let Some(c) = matched {
        crate::domain::Candidate {
            agent: cli.agent.clone().unwrap_or_else(|| c.agent.clone()),
            model: cli.model.clone().or_else(|| c.model.clone()),
            effort: cli.effort.clone().or_else(|| c.effort.clone()),
            speed: c.speed.clone(),
        }
    } else {
        crate::domain::Candidate {
            agent: cli
                .agent
                .clone()
                .unwrap_or_else(|| tiers.medium[0].agent.clone()),
            model: cli.model.clone(),
            effort: cli.effort.clone(),
            speed: None,
        }
    }
}

/// Shown wherever the removed permission option used to appear (setup, wizard,
/// `doctor`; ADR-0066). koi has no confirmation prompts by design.
pub const AUTONOMY_NOTICE: &str = "Be aware: the agent acts without asking for confirmation. \
koi is built for unattended runs; the gate and Git are the safety net. Use a sandbox or a \
throwaway branch if that is a concern.";

/// One-line warning for a `permission:` key left in an old `yokai.yml` (ADR-0066).
pub const PERMISSION_REMOVED_WARNING: &str = "`permission:` in yokai.yml was removed and is \
ignored: the agent always acts without asking (delete the key to silence this warning)";

/// Warnings about removed settings keys still present in `yokai.yml` (durable or
/// effort). Reads the merged settings; never writes. Unreadable settings yield no
/// warnings here (resolution reports those errors itself).
pub fn removed_settings_warnings(working_folder: &Path) -> Vec<&'static str> {
    let Ok(value) = crate::settings::load(working_folder) else {
        return Vec::new();
    };
    removed_key_warnings(&value)
}

/// [`removed_settings_warnings`] for an already-loaded settings mapping.
pub fn removed_key_warnings(value: &serde_yaml::Value) -> Vec<&'static str> {
    let mut out = Vec::new();
    if value.get("permission").is_some() {
        out.push(PERMISSION_REMOVED_WARNING);
    }
    out
}

/// Setup's model-selection style; candidate lists still determine execution.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ModelMode {
    Single,
    Tiers,
}

/// Shared schema for durable `.koi/yokai.yml` and optional effort overrides.
/// Every field is optional; a missing file or field falls back through [`resolve`].
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectConfig {
    /// Setup presentation preference. Candidate lists remain authoritative for execution.
    pub model_mode: Option<ModelMode>,
    pub gate_review: Option<crate::gate_review::Metadata>,
    pub sandbox: Option<SandboxFileConfig>,
    pub phases: Option<std::collections::BTreeMap<String, PhaseOverride>>,
    pub token_savings: Option<bool>,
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
    /// Removed (ADR-0066). Accepted so an old file still loads; ignored, reported
    /// by [`removed_settings_warnings`], and dropped on the next save.
    #[serde(default, skip_serializing)]
    pub permission: Option<serde_yaml::Value>,
    pub recovery: Option<RecoveryFileConfig>,
    /// Diagnose cycles per phase: a count, or `unlimited`. Omitted or null ⇒
    /// [`DEFAULT_RECOVERY_CYCLES`].
    pub recovery_cycles: Option<IterLimit>,
    /// Build loop knobs (`max_iters`, `judge`, `guides`).
    pub build: Option<BuildFileConfig>,
    /// Per-role tier lifts (ADR-0049).
    pub roles: Option<RolesFileConfig>,
    /// Ordered candidate lists per capability band (ADR-0049). Required at resolve.
    pub tiers: Option<TiersFileConfig>,
    /// Leftover fan-out block. Loaded so existing files parse; ignored, and omitted on save.
    #[serde(default, skip_serializing)]
    pub swarm: Option<SwarmFileConfig>,
}

/// Fields within the `sandbox` mapping of Yokai settings.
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

/// `recovery:` in `yokai.yml` (ADR-0044) — a boolean, or a legacy 0010 mapping.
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

/// The `build:` block in `yokai.yml`. The gate and the judge's advisory-only
/// authority are junji's contract, not here.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildFileConfig {
    /// A count, or `unlimited`. Omitted or null ⇒ [`DEFAULT_MAX_ITERS`].
    pub max_iters: Option<IterLimit>,
    pub judge: Option<bool>,
    pub judge_model: Option<String>,
    pub guides: Option<Vec<PathBuf>>,
}

/// Leftover `swarm:` block in `yokai.yml`. Accepted so `deny_unknown_fields` does not
/// reject an existing file. Resolve does not read it; the next save omits it.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwarmFileConfig {
    pub enabled: Option<bool>,
    pub max_workers: Option<u32>,
}

/// Optional effort overrides; most runs need no file here.
pub fn project_config_path(working_folder: &Path) -> PathBuf {
    working_folder.join("yokai.yml")
}

/// Leftover pre-Build configuration, reported by diagnostics.
pub fn leftover_tengu_yml(working_folder: &Path) -> PathBuf {
    working_folder.join("tengu.yml")
}

/// Durable Yokai settings, including the nested `sandbox:` mapping.
pub fn sandbox_config_path(project_home: &Path) -> PathBuf {
    project_home.join("yokai.yml")
}

/// Read and merge durable settings and optional effort overrides.
pub fn load_project(working_folder: &Path) -> Result<ProjectConfig> {
    let mut project: ProjectConfig =
        serde_yaml::from_value(crate::settings::load(working_folder)?)?;
    let path = crate::board::progress_path(working_folder);
    if crate::board::is_board(&path) {
        anyhow::ensure!(project.phases.as_ref().is_none_or(|entries| entries.is_empty()), "Both a JSON board and YAML phase overrides exist. Move reviewed phase entries to each card’s yokai object and remove the YAML phases mapping.");
        project.phases = Some(crate::board::Board::read(&path)?.choices());
    }
    Ok(project)
}

/// Read the durable sandbox declaration without swallowing unreadable files.
pub fn load_sandbox(project_home: &Path) -> Result<SandboxFileConfig> {
    let path = sandbox_config_path(project_home);
    let value =
        crate::settings::read(&path)?.unwrap_or(serde_yaml::Value::Mapping(Default::default()));
    crate::settings::validate(&path, &value)?;
    let proj: ProjectConfig = serde_yaml::from_value(value)?;
    Ok(proj.sandbox.unwrap_or_default())
}

/// Runtime choices override legacy heading annotations without rewriting user content.
#[derive(Debug, Default, Clone, serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseOverride {
    pub reason: Option<String>,
    /// Accepted for compatibility with older effort files; no longer used or written.
    #[serde(skip_serializing)]
    pub reviewed_sha256: Option<String>,
    /// Leftover plain/swarm choice. Loaded so existing files parse; ignored, and omitted on save.
    #[serde(default, skip_serializing)]
    pub strategy: Option<LegacyStrategy>,
    pub tier: Option<crate::domain::ModelTier>,
}

/// Ignored `phases.*.strategy` value from before every Build was one coder and one judge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LegacyStrategy {
    Plain,
    Swarm,
}

impl RunConfig {
    /// Apply the effort's runtime choices after parsing a legacy or ordinary heading.
    pub fn apply_phase_override(&self, phase: &mut crate::domain::Phase) {
        if crate::board::is_board(&self.backlog_path()) {
            return;
        }
        if let Some(overrides) = self.phases.get(&phase.id) {
            if let Some(tier) = overrides.tier {
                phase.tier = tier;
            }
        }
    }
}

/// The per-invocation inputs [`resolve`] merges over `yokai.yml` (ADR-0007
/// precedence: flag > file > default). Per-run choices (`allow_gated`, `run_once`)
/// live here only — never in the committed file.
#[derive(Clone)]
pub struct Overrides {
    pub token_savings: Option<bool>,
    pub repo: PathBuf,
    pub working_folder: PathBuf,
    pub agent: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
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

/// Build a [`RunConfig`] by merging CLI overrides over `yokai.yml` /
/// `sandbox.yml` over built-in defaults.
pub fn resolve(cli: Overrides) -> Result<RunConfig> {
    let proj = load_project(&cli.working_folder)?;
    let token_savings = cli.token_savings.or(proj.token_savings).unwrap_or(false);
    let bf = proj.build.unwrap_or_default();
    let build = BuildConfig {
        max_iters: resolve_max_iters(cli.max_iters, bf.max_iters),
        judge: token_savings || bf.judge.unwrap_or(true),
        judge_model: bf.judge_model,
        guides: bf.guides.unwrap_or_default(),
    };
    let recovery_file = proj.recovery;
    let recovery = recovery_file.as_ref().map(|r| r.enabled).unwrap_or(true);
    let _ = proj.swarm;
    let _ = proj.permission;
    let _ = recovery_file
        .as_ref()
        .and_then(|r| r.legacy_model.as_deref());
    let sf = proj.sandbox.unwrap_or_default();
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
    let default_agent = proj.agent.as_deref().unwrap_or("claude");
    let defaults = TiersConfig::uniform(default_agent, proj.model.clone(), proj.effort.clone());
    let tiers = if let Some(mut tiers) = proj.tiers {
        tiers.low.get_or_insert(defaults.low);
        tiers.medium.get_or_insert(defaults.medium);
        tiers.high.get_or_insert(defaults.high);
        tiers.ultra.get_or_insert(defaults.ultra);
        require_tiers(Some(&tiers))?
    } else {
        defaults
    };
    let pin = if cli.agent.is_some() || cli.model.is_some() || cli.effort.is_some() {
        Some(compose_pin(&cli, &tiers))
    } else {
        None
    };
    let agent = pin
        .as_ref()
        .map(|c| c.agent.clone())
        .unwrap_or_else(|| tiers.medium[0].agent.clone());
    let model = pin.as_ref().and_then(|c| c.model.clone());
    let effort = pin.as_ref().and_then(|c| c.effort.clone());
    let roles = resolve_role_tiers(proj.roles.as_ref());
    Ok(RunConfig {
        phases: proj.phases.unwrap_or_default(),
        token_savings,
        repo: cli.repo,
        working_folder: cli.working_folder,
        agent,
        model,
        effort,
        pin,
        tiers,
        session_options: proj.session_options.unwrap_or_default(),
        agent_timeout: proj.agent_timeout_secs.map(std::time::Duration::from_secs),
        sensor_timeout: proj.sensor_timeout_secs.map(std::time::Duration::from_secs),
        allow_gated: cli.allow_gated,
        run_once: cli.run_once,
        build,
        recovery,
        recovery_cycles: resolve_limit(None, proj.recovery_cycles, DEFAULT_RECOVERY_CYCLES),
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
            token_savings: None,
            repo: PathBuf::from("."),
            working_folder,
            agent: None,
            model: None,
            effort: None,
            max_iters: None,
            allow_gated: false,
            run_once: false,
            max_cost: None,
            max_tokens: None,
            theme: None,
        }
    }

    const MIN_TIERS: &str = "\
tiers:
  low:
    - agent: claude
  medium:
    - agent: claude
  high:
    - agent: claude
  ultra:
    - agent: claude
";

    fn write_cfg(dir: &std::path::Path, extra: &str) {
        std::fs::write(dir.join("yokai.yml"), format!("{MIN_TIERS}{extra}")).unwrap();
    }

    #[test]
    fn resolve_defaults_without_writing_settings() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert_eq!(cfg.tiers.medium[0].agent, "claude");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn runtime_layers_preserve_nested_defaults_and_apply_launch_and_phase_choices() {
        let dir = tempfile::tempdir().unwrap();
        let run = dir.path().join(".koi/run");
        std::fs::create_dir_all(&run).unwrap();
        std::fs::write(crate::settings::durable_path(&run),
            "agent: codex\nagent_timeout_secs: 77\ntoken_savings: true\nbuild:\n  max_iters: 8\n  guides: [docs/style.md]\nroles:\n  plan: {tier: high}\nsession_options:\n  Mode: agent\ntiers:\n  retry_after_secs: 90\n  medium: [{agent: claude}, {agent: codex}]\nsandbox:\n  backend: apple\n  memory: 16g\n").unwrap();
        std::fs::write(run.join("yokai.yml"),
            "build: {max_iters: 3}\nsession_options: {fast: 'true'}\ntiers:\n  medium: [{agent: cursor}]\nsandbox: {cpus: 6}\nphases:\n  P0: {strategy: swarm, tier: ultra}\n").unwrap();
        let mut cli = overrides_in(run);
        cli.max_iters = Some(2);
        cli.token_savings = Some(false);
        let cfg = resolve(cli).unwrap();
        assert_eq!(cfg.build.max_iters, Some(2));
        assert_eq!(cfg.build.guides, [PathBuf::from("docs/style.md")]);
        assert!(!cfg.token_savings);
        assert_eq!(cfg.agent_timeout, Some(std::time::Duration::from_secs(77)));
        assert_eq!(cfg.session_options["Mode"], "agent");
        assert_eq!(cfg.session_options["fast"], "true");
        assert_eq!(cfg.tiers.medium.len(), 1);
        assert_eq!(cfg.tiers.medium[0].agent, "cursor");
        assert_eq!(cfg.tiers.low[0].agent, "codex");
        assert_eq!(cfg.tiers.retry_after_secs, 90);
        assert_eq!(cfg.sandbox.memory.as_deref(), Some("16g"));
        assert_eq!(cfg.sandbox.cpus, Some(6));
        let mut phase = crate::backlog::parse_str("### [gated] [todo] P0 - Keep this\n").remove(0);
        cfg.apply_phase_override(&mut phase);
        assert_eq!(
            cfg.phases["P0"].strategy,
            Some(LegacyStrategy::Swarm),
            "a leftover strategy still loads"
        );
        assert!(serde_yaml::to_value(&cfg.phases["P0"])
            .unwrap()
            .get("strategy")
            .is_none());
        assert_eq!(phase.tier, crate::domain::ModelTier::Ultra);
        assert!(phase.gated);
        assert_eq!(phase.title, "Keep this");
    }

    #[test]
    fn resolve_always_loads_build_with_tiers() {
        let dir = tempfile::tempdir().unwrap();
        write_cfg(dir.path(), "");

        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();

        assert_eq!(cfg.build.max_iters, Some(DEFAULT_MAX_ITERS));
        assert!(cfg.build.judge);
        assert!(cfg.recovery);
        assert_eq!(cfg.tiers.medium[0].agent, "claude");
        assert_eq!(
            cfg.tiers.retry_after_secs,
            TiersConfig::DEFAULT_RETRY_AFTER_SECS
        );
        assert!(cfg.pin.is_none());
        assert!(!cfg.token_savings);
    }

    #[test]
    fn token_savings_requires_review_and_ignores_a_leftover_swarm_block() {
        let dir = tempfile::tempdir().unwrap();
        write_cfg(dir.path(), "token_savings: true\nbuild:\n  judge: false\nswarm:\n  enabled: true\n  max_workers: 3\nrecovery: false\n");
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert!(cfg.token_savings && cfg.build.judge);
        assert!(!cfg.recovery, "recovery enablement remains configurable");
        let project = load_project(dir.path()).unwrap();
        let swarm = project.swarm.expect("leftover swarm block still loads");
        assert_eq!(swarm.enabled, Some(true));
        assert_eq!(swarm.max_workers, Some(3));
    }

    #[test]
    fn token_savings_cli_enables_mode_over_false_config() {
        let dir = tempfile::tempdir().unwrap();
        write_cfg(dir.path(), "token_savings: false\n");
        let mut cli = overrides_in(dir.path().to_path_buf());
        cli.token_savings = Some(true);
        assert!(resolve(cli).unwrap().token_savings);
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
    fn resolve_defaults_recovery_on_when_tiers_only() {
        let dir = tempfile::tempdir().unwrap();
        write_cfg(dir.path(), "");
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert!(cfg.recovery);
    }

    #[test]
    fn resolve_reads_recovery_false() {
        let dir = tempfile::tempdir().unwrap();
        write_cfg(dir.path(), "recovery: false\n");
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert!(!cfg.recovery);
    }

    #[test]
    fn resolve_reads_a_legacy_recovery_block() {
        let dir = tempfile::tempdir().unwrap();
        write_cfg(
            dir.path(),
            "recovery:\n  triage: true\n  max_grants: 3\n  model: opus\n",
        );
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert!(cfg.recovery);
        assert_eq!(
            cfg.resolved_tier(RoleKind::Triage, crate::domain::ModelTier::Medium),
            crate::domain::ModelTier::Ultra,
            "omitted triage lift is ultra, not legacy recovery.model"
        );
    }

    #[test]
    fn resolve_omitted_max_iters_is_the_default() {
        for body in ["build:\n  judge: true\n", "build:\n  max_iters: null\n"] {
            let dir = tempfile::tempdir().unwrap();
            write_cfg(dir.path(), body);
            let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
            assert_eq!(cfg.build.max_iters, Some(3), "{body}");
        }
    }

    #[test]
    fn resolve_max_iters_unlimited_is_unbounded_and_the_flag_still_wins() {
        let dir = tempfile::tempdir().unwrap();
        write_cfg(dir.path(), "build:\n  max_iters: unlimited\n");
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert_eq!(cfg.build.max_iters, None);

        let mut cli = overrides_in(dir.path().to_path_buf());
        cli.max_iters = Some(2);
        assert_eq!(resolve(cli).unwrap().build.max_iters, Some(2));
    }

    #[test]
    fn resolve_recovery_cycles_defaults_to_three_and_reads_the_file() {
        for (body, want) in [
            ("", Some(3)),
            ("recovery_cycles: 1\n", Some(1)),
            ("recovery_cycles: unlimited\n", None),
        ] {
            let dir = tempfile::tempdir().unwrap();
            write_cfg(dir.path(), body);
            let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
            assert_eq!(cfg.recovery_cycles, want, "{body}");
        }
    }

    #[test]
    fn resolve_rejects_other_max_iters_words() {
        let dir = tempfile::tempdir().unwrap();
        write_cfg(dir.path(), "build:\n  max_iters: forever\n");
        assert!(resolve(overrides_in(dir.path().to_path_buf())).is_err());
    }

    #[test]
    fn resolve_max_iters_zero_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        write_cfg(dir.path(), "build:\n  max_iters: 0\n");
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
        write_cfg(&run, "");
        std::fs::write(
            home.join("yokai.yml"),
            "sandbox:\n  enabled: true\n  backend: apple\n  image: ubuntu:24.04\n",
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
        write_cfg(&run, "");
        std::fs::write(
            home.join("yokai.yml"),
            "sandbox:\n  enabled: true\n  backend: docker\n",
        )
        .unwrap();
        assert!(resolve(overrides_in(run)).is_err());
    }

    #[test]
    fn sandbox_apple_memory_and_cpus_parse() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let run = home.join("run");
        std::fs::create_dir_all(&run).unwrap();
        write_cfg(&run, "");
        std::fs::write(
            home.join("yokai.yml"),
            "sandbox:\n  enabled: true\n  backend: apple\n  image: node:22\n  memory: 16g\n  cpus: 6\n",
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
        write_cfg(&run, "");
        std::fs::write(
            home.join("yokai.yml"),
            "sandbox:\n  enabled: true\n  backend: apple\n  image: node:22\n  memory: lots\n",
        )
        .unwrap();
        assert!(resolve(overrides_in(run.clone())).is_err());

        std::fs::write(
            home.join("yokai.yml"),
            "sandbox:\n  enabled: true\n  backend: apple\n  image: node:22\n  cpus: 0\n",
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
        write_cfg(dir.path(), "");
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
    fn role_tier_lift_and_ultra_defaults() {
        let dir = tempfile::tempdir().unwrap();
        write_cfg(
            dir.path(),
            "roles:\n  judge:\n    tier: high\n  repair:\n    tier: medium\n",
        );
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        let phase = crate::domain::ModelTier::Low;
        assert_eq!(
            cfg.resolved_tier(RoleKind::Coder, phase),
            crate::domain::ModelTier::Low
        );
        assert_eq!(
            cfg.resolved_tier(RoleKind::Judge, phase),
            crate::domain::ModelTier::High
        );
        assert_eq!(
            cfg.resolved_tier(RoleKind::Triage, phase),
            crate::domain::ModelTier::Ultra
        );
        assert_eq!(
            cfg.resolved_tier(RoleKind::Repair, phase),
            crate::domain::ModelTier::Medium
        );
        assert_eq!(
            cfg.resolved_tier(RoleKind::Fix, phase),
            crate::domain::ModelTier::Ultra
        );
    }

    #[test]
    fn roles_unknown_key_is_rejected() {
        let parsed = serde_yaml::from_str::<ProjectConfig>("roles:\n  bogus:\n    tier: high\n");
        assert!(parsed.is_err(), "unknown role keys must hard-fail");
    }

    #[test]
    fn roles_repair_accepts_tier_not_model() {
        let parsed = serde_yaml::from_str::<ProjectConfig>("roles:\n  repair:\n    model: x\n");
        assert!(parsed.is_err(), "role overlays are tier-only");
        let ok: ProjectConfig =
            serde_yaml::from_str("roles:\n  repair:\n    tier: medium\n").unwrap();
        assert_eq!(
            ok.roles.unwrap().repair.unwrap().tier,
            Some(crate::domain::ModelTier::Medium)
        );
    }

    #[test]
    fn pin_flags_skip_walk_and_compose_from_list() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("yokai.yml"),
            "tiers:\n  low:\n    - agent: claude\n      model: haiku\n  medium:\n    - agent: claude\n      model: sonnet\n      effort: high\n  high:\n    - agent: claude\n      model: opus\n  ultra:\n    - agent: claude\n      model: opus\n",
        )
        .unwrap();
        let mut o = overrides_in(dir.path().to_path_buf());
        o.model = Some("sonnet".into());
        let cfg = resolve(o).unwrap();
        let pin = cfg.pin.expect("CLI model pins");
        assert_eq!(pin.agent, "claude");
        assert_eq!(pin.model.as_deref(), Some("sonnet"));
        assert_eq!(pin.effort.as_deref(), Some("high"));
    }

    #[test]
    fn empty_tier_list_halts() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("yokai.yml"),
            "tiers:\n  low:\n    - agent: claude\n  medium: []\n  high:\n    - agent: claude\n  ultra:\n    - agent: claude\n",
        )
        .unwrap();
        let err = resolve(overrides_in(dir.path().to_path_buf())).unwrap_err();
        assert!(err.to_string().contains("medium"), "{err}");
    }

    #[test]
    fn agents_in_use_lists_distinct_candidate_agents() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("yokai.yml"),
            "tiers:\n  low:\n    - agent: claude\n  medium:\n    - agent: claude\n    - agent: cursor\n  high:\n    - agent: opencode\n  ultra:\n    - agent: claude\n",
        )
        .unwrap();
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert_eq!(cfg.agents_in_use(), vec!["claude", "cursor", "opencode"]);
    }

    #[test]
    fn leftover_swarm_block_loads_and_does_not_change_the_run() {
        let dir = tempfile::tempdir().unwrap();
        write_cfg(dir.path(), "swarm:\n  enabled: true\n  max_workers: 3\n");
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert!(!cfg.token_savings);
        assert!(cfg.build.judge);
        let project = load_project(dir.path()).unwrap();
        assert_eq!(project.swarm.unwrap().max_workers, Some(3));
    }

    #[test]
    fn removed_permission_key_loads_with_a_one_line_warning_and_is_dropped_on_save() {
        for value in ["deny-all", "approve-reads", "approve-all", "{ bogus: 1 }"] {
            let dir = tempfile::tempdir().unwrap();
            write_cfg(dir.path(), &format!("permission: {value}\n"));
            resolve(overrides_in(dir.path().to_path_buf()))
                .unwrap_or_else(|e| panic!("{value}: {e}"));
            let warnings = removed_settings_warnings(dir.path());
            assert_eq!(warnings, vec![PERMISSION_REMOVED_WARNING], "{value}");
            assert!(!PERMISSION_REMOVED_WARNING.contains('\n'));
            assert!(PERMISSION_REMOVED_WARNING.contains("removed and is ignored"));
            let path = dir.path().join("yokai.yml");
            let value = crate::settings::read(&path).unwrap().unwrap();
            crate::settings::write(&path, &value).unwrap();
            assert!(removed_settings_warnings(dir.path()).is_empty());
            assert!(!std::fs::read_to_string(&path)
                .unwrap()
                .contains("permission"));
        }
        let dir = tempfile::tempdir().unwrap();
        write_cfg(dir.path(), "");
        assert!(removed_settings_warnings(dir.path()).is_empty());
    }

    #[test]
    fn swarm_unknown_field_fails() {
        let parsed = serde_yaml::from_str::<ProjectConfig>("swarm:\n  bogus: 1\n");
        assert!(parsed.is_err());
    }
}
