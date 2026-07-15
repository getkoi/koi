//! Run configuration and the canonical paths within a junji project home / working folder.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tori::PermissionMode;

/// Durable project home at the repo root (framework ADR-0004).
pub const DEFAULT_PROJECT_HOME: &str = ".mugen";

/// Default volatile working folder (framework ADR-0004).
pub const DEFAULT_WORKING_FOLDER: &str = ".mugen/run";

/// Optional once-per-sandbox setup hook in the project home.
pub const SETUP_SCRIPT_NAME: &str = "sandbox-setup.sh";

/// Durable project-home Dockerfile that builds the sandbox OCI image (ADR-0028).
pub const SANDBOX_DOCKERFILE_NAME: &str = "Dockerfile.sandbox";

/// Derive the project home from a working-folder path.
///
/// `.mugen/run` → `.mugen`. A legacy flat `.mugen` working folder is its own project home.
pub fn project_home_of(working_folder: &Path) -> PathBuf {
    match working_folder.file_name().and_then(|s| s.to_str()) {
        Some("run") => working_folder
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| working_folder.to_path_buf()),
        _ => working_folder.to_path_buf(),
    }
}

#[derive(Debug, Clone)]
pub struct RunConfig {
    /// Git repo the agent works in (cwd for the connector). Default: current dir.
    pub repo: PathBuf,
    /// Junji working folder. Default: [`.mugen/run`](DEFAULT_WORKING_FOLDER).
    pub working_folder: PathBuf,
    /// Agent name to drive (`claude` | `cursor` | `opencode`).
    pub agent: String,
    /// Desired model id, passed opaquely to the agent (`--model`). `None` ⇒ the
    /// agent's default. The driver never enumerates or interprets this string.
    pub model: Option<String>,
    /// Desired effort/reasoning level, passed opaquely to the agent. `None` ⇒ the
    /// agent's default. Like `model`, never enumerated or interpreted.
    pub effort: Option<String>,
    /// Proceed through 🔒 gated phases instead of halting at them — the human
    /// go-ahead for an unattended run. On by default for bare `yokai`; off with
    /// `--guarded`.
    pub allow_gated: bool,
    /// Run exactly one phase then stop (`--once`) instead of looping until a halt.
    pub run_once: bool,
    /// How much the agent may do without a human.
    pub permission: PermissionMode,
    /// Selected per-phase implementation flow (ADR-0014).
    pub flow: Flow,
    /// Tengu's 3-act tuning; present only when `flow == Flow::Tengu`.
    pub tengu: Option<TenguConfig>,
    /// Recovery settings (ADR-0010) — the intelligent last look before a halt
    /// becomes final. Always present (resolved from defaults): `repair` ships on,
    /// `triage` is opt-in.
    pub recovery: RecoveryConfig,
    /// Run-wide cost ceiling in US dollars (`--max-cost`); `None` ⇒ unbounded (the
    /// account balance is the only bound). A per-run launch choice, never config
    /// (ADR-0010) — checked pre-turn against the ledger's summed `cost_usd`. The
    /// preferred meter, since it's agent-reported.
    pub max_cost: Option<f64>,
    /// Run-wide token ceiling (`--max-tokens`); `None` ⇒ unbounded. The fallback
    /// meter when the agent doesn't report cost — checked pre-turn against the
    /// ledger's summed `tokens`.
    pub max_tokens: Option<u64>,
    /// Cockpit hour override (`--theme` / `YOKAI_THEME`). `None` ⇒ the TUI
    /// auto-detects the terminal's light/dark mode (ADR-0023), falling back to yoru.
    pub theme: Option<ThemeHour>,
    /// Sandbox run mode (ADR-0020 / ADR-0024). When enabled, host `yokai` is a thin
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

/// Resolved sandbox settings from `.mugen/sandbox.yml` (ADR-0027). `enabled` defaults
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
                    "sandbox.enabled requires `image` in .mugen/sandbox.yml \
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

/// The Sentinel's four pastel hours — yoru / yoi / asa / hiru (ADR-0023).
/// A launch preference only; never written to `config.yml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeHour {
    Yoru,
    Yoi,
    Asa,
    Hiru,
}

/// Configuration for the tengu flow (Plan → Build → Seal). The driver-facing
/// subset of tengu's options (ADR-0007); the sensor (the gate) and the judge's
/// advisory-only authority are junji's contract, not configurable here.
#[derive(Debug, Clone)]
pub struct TenguConfig {
    /// Max tengu correction iterations for the Build act.
    pub max_iters: u32,
    /// Run the advisory review judge each iteration.
    pub judge: bool,
    /// Model for the judge's review turn; `None` ⇒ reuse `model`.
    pub judge_model: Option<String>,
    /// Feedforward guide files the coder reads first (besides CONTEXT/HOW-WE-WORK).
    pub guides: Vec<PathBuf>,
}

/// Resolved recovery settings (ADR-0010 / ADR-0022). `repair` restores a clean tree
/// under a green gate (on by default); `triage` adjudicates one more
/// bounded tengu run on non-convergence (opt-in, P5). `model` is an opaque
/// passthrough — `None` ⇒ the recovery turn reuses the phase `model` (the driver
/// never names or ranks models), mirroring [`TenguConfig::judge_model`].
/// `max_grants` is the structural count cap.
#[derive(Debug, Clone)]
pub struct RecoveryConfig {
    pub repair: bool,
    /// Opt-in (ADR-0010). Gates the triage path in `step_once`'s BuildHalted arm.
    pub triage: bool,
    pub model: Option<String>,
    pub max_grants: u32,
}

impl Default for RecoveryConfig {
    fn default() -> Self {
        // The ADR-0010 rollout defaults — repair on, triage off, one grant. A hand
        // impl because `repair` must be `true`, not the derived bool default.
        Self {
            repair: true,
            triage: false,
            model: None,
            max_grants: 1,
        }
    }
}

impl RunConfig {
    /// Durable project home (`.mugen/`) derived from [`Self::working_folder`].
    pub fn project_home(&self) -> PathBuf {
        project_home_of(&self.working_folder)
    }

    pub fn worklog_path(&self) -> PathBuf {
        self.working_folder.join("WORKLOG.md")
    }

    pub fn how_we_work_path(&self) -> PathBuf {
        self.working_folder.join("HOW-WE-WORK.md")
    }

    pub fn context_path(&self) -> PathBuf {
        self.working_folder.join("CONTEXT.md")
    }

    /// Durable gate in the project home: exit 0 ⇒ the phase passed verification.
    pub fn gate_script(&self) -> PathBuf {
        self.project_home().join("gate.sh")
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

    /// The recovery log (ADR-0010) — driver-owned, append-only prose, one entry per
    /// recovery event. Excluded from the clean-tree check like the audit logs.
    pub fn recovery_path(&self) -> PathBuf {
        self.working_folder.join("RECOVERY.md")
    }

    /// The tengu feedback thread, in the working folder (`tengu` is its sole
    /// writer). Triage points its read-only adjudication turn at this path (ADR-0010).
    pub fn feedback_path(&self) -> PathBuf {
        self.working_folder.join("FEEDBACK.md")
    }
}

/// The per-phase implementation strategy (CONTEXT glossary: *Flow*). Selected per
/// project in `config.yml`; `--flow` overrides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Flow {
    Oni,
    Tengu,
}

impl Flow {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Oni => "oni",
            Self::Tengu => "tengu",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Oni => "Oni",
            Self::Tengu => "Tengu",
        }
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

/// `.mugen/run/config.yml` — the driver's per-run settings (ADR-0007 / ADR-0004).
/// Every field is optional; a missing file or field falls back through [`resolve`].
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectConfig {
    pub agent: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub flow: Option<Flow>,
    pub permission: Option<PermissionChoice>,
    pub recovery: Option<RecoveryFileConfig>,
}

/// `.mugen/sandbox.yml` — durable sandbox declaration (ADR-0027). Flat keys (not nested).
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

/// The `recovery:` block in `config.yml` (ADR-0010) — every field optional, falling
/// back through [`resolve`] to [`RecoveryConfig::default`]. Recovery is
/// flow-independent (oni phases leave dirty trees too), so it lives in
/// `config.yml`, never `tengu.yml`.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecoveryFileConfig {
    pub repair: Option<bool>,
    pub triage: Option<bool>,
    pub model: Option<String>,
    pub max_grants: Option<u32>,
}

/// `.mugen/tengu.yml` — the safe tengu tuning surface (ADR-0007). The sensor (the
/// gate) and the judge's advisory-only authority are junji's contract, not here.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TenguFileConfig {
    pub max_iters: Option<u32>,
    pub judge: Option<bool>,
    pub judge_model: Option<String>,
    pub guides: Option<Vec<PathBuf>>,
}

pub fn project_config_path(working_folder: &Path) -> PathBuf {
    working_folder.join("config.yml")
}

pub fn tengu_config_path(working_folder: &Path) -> PathBuf {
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

/// Read `tengu.yml` if present; a missing file is the empty config (all defaults).
pub fn load_tengu(working_folder: &Path) -> Result<TenguFileConfig> {
    let path = tengu_config_path(working_folder);
    match std::fs::read_to_string(&path) {
        Ok(s) => serde_yaml::from_str(&s).with_context(|| format!("parsing {}", path.display())),
        Err(_) => Ok(TenguFileConfig::default()),
    }
}

/// Read `.mugen/sandbox.yml` if present; a missing file is the empty config (disabled).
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
    pub flow: Option<Flow>,
    pub permission: Option<PermissionMode>,
    pub tengu_max_iters: Option<u32>,
    pub allow_gated: bool,
    pub run_once: bool,
    /// Run-wide cost / token ceilings (`--max-cost` / `--max-tokens`). Per-run
    /// launch choices, so they live here only — never in the committed file.
    pub max_cost: Option<f64>,
    pub max_tokens: Option<u64>,
    /// Explicit cockpit hour; `None` ⇒ TUI auto-detects (ADR-0011).
    pub theme: Option<ThemeHour>,
}

/// Build a [`RunConfig`] by merging CLI overrides over `config.yml`/`tengu.yml`/
/// `sandbox.yml` over built-in defaults. The no-config fallback flow is `oni`
/// (ADR-0014); the `init` wizard is what defaults a *new* project to `tengu`.
pub fn resolve(cli: Overrides) -> Result<RunConfig> {
    let proj = load_project(&cli.working_folder)?;
    let home = project_home_of(&cli.working_folder);
    let flow = cli.flow.or(proj.flow).unwrap_or(Flow::Oni);
    let tengu = match flow {
        Flow::Oni => None,
        Flow::Tengu => {
            let af = load_tengu(&cli.working_folder)?;
            Some(TenguConfig {
                max_iters: cli.tengu_max_iters.or(af.max_iters).unwrap_or(3),
                judge: af.judge.unwrap_or(true),
                judge_model: af.judge_model,
                guides: af.guides.unwrap_or_default(),
            })
        }
    };
    // Recovery (ADR-0010): each field from the file over the rollout defaults.
    // Flow-independent, so it is read regardless of `flow`.
    let rf = proj.recovery.unwrap_or_default();
    let rd = RecoveryConfig::default();
    let recovery = RecoveryConfig {
        repair: rf.repair.unwrap_or(rd.repair),
        triage: rf.triage.unwrap_or(rd.triage),
        model: rf.model,
        max_grants: rf.max_grants.unwrap_or(rd.max_grants),
    };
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
    Ok(RunConfig {
        repo: cli.repo,
        working_folder: cli.working_folder,
        agent: cli.agent.or(proj.agent).unwrap_or_else(|| "claude".into()),
        model: cli.model.or(proj.model),
        effort: cli.effort.or(proj.effort),
        allow_gated: cli.allow_gated,
        run_once: cli.run_once,
        permission: cli
            .permission
            .or(proj.permission.map(Into::into))
            .unwrap_or_default(),
        flow,
        tengu,
        recovery,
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
            flow: None,
            permission: None,
            tengu_max_iters: None,
            allow_gated: false,
            run_once: false,
            max_cost: None,
            max_tokens: None,
            theme: None,
        }
    }

    #[test]
    fn project_config_rejects_removed_single_turn_flow() {
        let parsed = serde_yaml::from_str::<ProjectConfig>("flow: single-turn\n");

        assert!(parsed.is_err());
    }

    #[test]
    fn resolve_falls_back_to_oni_without_config() {
        let dir = tempfile::tempdir().unwrap();

        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();

        assert_eq!(cfg.flow, Flow::Oni);
    }

    #[test]
    fn recovery_block_parses_every_field() {
        let proj: ProjectConfig = serde_yaml::from_str(
            "recovery:\n  repair: false\n  triage: true\n  model: opus\n  max_grants: 2\n",
        )
        .unwrap();
        let r = proj.recovery.expect("a recovery block");
        assert_eq!(r.repair, Some(false));
        assert_eq!(r.triage, Some(true));
        assert_eq!(r.model.as_deref(), Some("opus"));
        assert_eq!(r.max_grants, Some(2));
    }

    #[test]
    fn recovery_block_rejects_an_unknown_field() {
        // `deny_unknown_fields` catches a typo'd sub-key, matching the strictness of
        // the other config blocks.
        let parsed = serde_yaml::from_str::<ProjectConfig>("recovery:\n  bogus: 1\n");
        assert!(parsed.is_err(), "a typo'd recovery key must be rejected");
    }

    #[test]
    fn resolve_defaults_recovery_when_no_config() {
        // No config.yml ⇒ the rollout defaults: repair on, triage off, one grant.
        let dir = tempfile::tempdir().unwrap();
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert!(cfg.recovery.repair);
        assert!(!cfg.recovery.triage);
        assert_eq!(cfg.recovery.max_grants, 1);
        assert_eq!(cfg.recovery.model, None);
    }

    #[test]
    fn resolve_reads_a_partial_recovery_block_and_defaults_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("config.yml"),
            "recovery:\n  triage: true\n  max_grants: 3\n  model: opus\n",
        )
        .unwrap();
        let cfg = resolve(overrides_in(dir.path().to_path_buf())).unwrap();
        assert!(cfg.recovery.repair, "repair defaults on when unspecified");
        assert!(cfg.recovery.triage, "triage from the file");
        assert_eq!(cfg.recovery.max_grants, 3, "max_grants from the file");
        assert_eq!(
            cfg.recovery.model.as_deref(),
            Some("opus"),
            "model is an opaque passthrough"
        );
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
        assert_eq!(cfg.gate_script(), home.join("gate.sh"));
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
            project_home_of(Path::new(".mugen/run")),
            PathBuf::from(".mugen")
        );
        assert_eq!(
            project_home_of(Path::new(".mugen")),
            PathBuf::from(".mugen")
        );
    }
}
