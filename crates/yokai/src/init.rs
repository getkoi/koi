//! Interactive editor for durable Yokai runtime settings. Never authors Junji documents.

use anyhow::Result;
use std::path::{Path, PathBuf};
use yokai::config::{
    self, PermissionChoice, RoleOverride, RolesFileConfig, SandboxBackend, DEFAULT_MAX_WORKERS,
};
use yokai::{Candidate, ModelTier};

/// What `init` was asked for: where to write, and any pre-supplied values (flags).
/// `None` fields fall back to the existing config, then to built-in defaults.
pub struct InitOptions {
    pub working_folder: PathBuf,
    pub repo: PathBuf,
    /// Skip the wizard; write the resolved values silently (CI / scripting).
    pub yes: bool,
    pub agent: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub permission: Option<PermissionChoice>,
    pub max_iters: Option<u32>,
}

/// The fully-resolved settings the wizard confirms and writes.
#[derive(Debug, Clone)]
pub(crate) struct Resolved {
    pub(crate) token_savings: bool,
    /// Browse / `--yes` stamp source — not the inheritance root (that's [`Self::low`]…[`Self::ultra`]).
    pub(crate) agent: String,
    pub(crate) model: Option<String>,
    pub(crate) effort: Option<String>,
    pub(crate) low: Vec<Candidate>,
    pub(crate) medium: Vec<Candidate>,
    pub(crate) high: Vec<Candidate>,
    pub(crate) ultra: Vec<Candidate>,
    /// Opaque ACP session-config overrides (Cursor reasoning/fast, Mode, …).
    pub(crate) session_options: std::collections::BTreeMap<String, String>,
    pub(crate) permission: PermissionChoice,
    pub(crate) max_iters: Option<u32>,
    pub(crate) build_judge: bool,
    /// Recovery on/off (ADR-0044). Default true.
    pub(crate) recovery: bool,
    pub(crate) sandbox_enabled: bool,
    pub(crate) sandbox_backend: SandboxBackend,
    /// Repo-owned OCI image — required when [`Self::sandbox_enabled`].
    pub(crate) sandbox_image: String,
    /// When true, the wizard walked per-role overrides (ADR-0038 / ADR-0049).
    pub(crate) role_overrides_enabled: bool,
    /// Per-role tier lifts; only written when enabled and non-empty.
    pub(crate) roles: RolesFileConfig,
    /// Inside-phase fan-out (ADR-0045 / ADR-0047). Off when omitted from the file.
    pub(crate) swarm_enabled: bool,
    /// Item cap and concurrency when swarm is on. Default 8.
    pub(crate) swarm_max_workers: u32,
    /// Agents to bake into the Dockerfile scaffold (union; setup only). Empty ⇒ use [`Self::agent`].
    pub(crate) scaffold_agents: Vec<String>,
    /// Four non-empty `tiers:` lists were loaded from `config.yml` (reconfigure).
    /// The wizard starts those bands dirty so Agent restamp / cascade will not flatten them.
    pub(crate) tiers_from_file: bool,
}

pub(crate) fn stamp_candidate(
    agent: impl Into<String>,
    model: Option<String>,
    effort: Option<String>,
) -> Candidate {
    Candidate {
        agent: agent.into(),
        model,
        effort,
        speed: None,
    }
}

pub(crate) fn uniform_bands(c: Candidate) -> [Vec<Candidate>; 4] {
    [vec![c.clone()], vec![c.clone()], vec![c.clone()], vec![c]]
}

/// Space-toggle membership. Same (agent, model) is one row; effort/speed stay if already selected.
pub(crate) fn toggle_model(
    list: &mut Vec<Candidate>,
    agent: &str,
    model: Option<String>,
    effort: Option<String>,
) {
    if let Some(i) = list
        .iter()
        .position(|c| c.agent == agent && c.model == model)
    {
        list.remove(i);
    } else {
        list.push(stamp_candidate(agent, model, effort));
    }
}

/// Reorder a selected candidate. `delta` is typically -1 / +1.
pub(crate) fn move_candidate(list: &mut [Candidate], idx: usize, delta: isize) {
    if list.is_empty() {
        return;
    }
    let n = list.len() as isize;
    let j = (idx as isize + delta).clamp(0, n - 1) as usize;
    if j != idx {
        list.swap(idx, j);
    }
}

pub(crate) fn format_candidate(c: &Candidate) -> String {
    let model = c.model.as_deref().unwrap_or("(default)");
    let mut s = format!("{} / {model}", c.agent);
    if let Some(e) = &c.effort {
        s.push_str(&format!(" effort={e}"));
    }
    if let Some(sp) = &c.speed {
        s.push_str(&format!(" speed={sp}"));
    }
    s
}

impl Resolved {
    pub(crate) fn band(&self, tier: ModelTier) -> &[Candidate] {
        match tier {
            ModelTier::Low => &self.low,
            ModelTier::Medium => &self.medium,
            ModelTier::High => &self.high,
            ModelTier::Ultra => &self.ultra,
        }
    }

    pub(crate) fn band_mut(&mut self, tier: ModelTier) -> &mut Vec<Candidate> {
        match tier {
            ModelTier::Low => &mut self.low,
            ModelTier::Medium => &mut self.medium,
            ModelTier::High => &mut self.high,
            ModelTier::Ultra => &mut self.ultra,
        }
    }

    pub(crate) fn for_tests(agent: &str) -> Self {
        let [low, medium, high, ultra] = uniform_bands(stamp_candidate(agent, None, None));
        Self {
            token_savings: false,
            agent: agent.into(),
            model: None,
            effort: None,
            low,
            medium,
            high,
            ultra,
            session_options: Default::default(),
            permission: PermissionChoice::ApproveAll,
            max_iters: None,
            build_judge: true,
            recovery: true,
            sandbox_enabled: false,
            sandbox_backend: SandboxBackend::default(),
            sandbox_image: String::new(),
            role_overrides_enabled: false,
            roles: RolesFileConfig::default(),
            swarm_enabled: false,
            swarm_max_workers: DEFAULT_MAX_WORKERS,
            scaffold_agents: Vec::new(),
            tiers_from_file: false,
        }
    }
}

pub(crate) fn band_dirty_index(tier: ModelTier) -> usize {
    match tier {
        ModelTier::Low => 0,
        ModelTier::Medium => 1,
        ModelTier::High => 2,
        ModelTier::Ultra => 3,
    }
}

/// Copy each previous list into the next non-dirty band (Low→Medium→High→Ultra).
/// Skips a target that is dirty or whose previous list is empty.
pub(crate) fn cascade_bands(draft: &mut Resolved, dirty: &[bool; 4]) {
    if !dirty[1] && !draft.low.is_empty() {
        draft.medium = draft.low.clone();
    }
    if !dirty[2] && !draft.medium.is_empty() {
        draft.high = draft.medium.clone();
    }
    if !dirty[3] && !draft.high.is_empty() {
        draft.ultra = draft.high.clone();
    }
}

/// Fresh-init wizard: restamp non-dirty Low from the Agent step, then cascade.
pub(crate) fn restamp_and_cascade(draft: &mut Resolved, dirty: &[bool; 4]) {
    if !dirty[0] {
        let stamp = stamp_candidate(draft.agent.as_str(), None, draft.effort.clone());
        draft.low = vec![stamp];
    }
    cascade_bands(draft, dirty);
}

/// One row in the model picker — displays as the agent's label (with its context window),
/// and carries the opaque id to write (`None` = "(agent default)", leave it unset).
pub(crate) struct ModelChoice {
    pub(crate) label: String,
    pub(crate) id: Option<String>,
}

impl std::fmt::Display for ModelChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label)
    }
}

/// Compact token count for the picker label: `200k`, `1M`, `1.5M`.
fn human_tokens(n: u64) -> String {
    if n >= 1_000_000 && n.is_multiple_of(1_000_000) {
        format!("{}M", n / 1_000_000)
    } else if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{}k", n / 1_000)
    } else {
        n.to_string()
    }
}

/// Build the model picker from the agent's menu: a leading "(agent default)" (unset) then
/// each model, labelled with its context window and a "(current)" tag for the agent's
/// default. The second value is the cursor's start index — the configured model if it's
/// still offered, else "(agent default)". Pure, so it's unit-tested without a live agent.
pub(crate) fn build_model_choices(
    menu: &tori::ModelMenu,
    want: Option<&str>,
) -> (Vec<ModelChoice>, usize) {
    let mut choices = vec![ModelChoice {
        label: "(agent default)".to_string(),
        id: None,
    }];
    for m in &menu.models {
        let win = m
            .context_window
            .map(|w| format!("  ·  {} ctx", human_tokens(w)))
            .unwrap_or_default();
        let current = if menu.current.as_deref() == Some(m.id.as_str()) {
            "  (current)"
        } else {
            ""
        };
        choices.push(ModelChoice {
            label: format!("{}{}{}", m.name, win, current),
            id: Some(m.id.clone()),
        });
    }
    let start = want
        .and_then(|w| choices.iter().position(|c| c.id.as_deref() == Some(w)))
        .unwrap_or(0);
    (choices, start)
}

/// Run the wizard (or the non-interactive path) and write the config.
#[cfg(test)]
pub async fn run(opts: InitOptions) -> Result<bool> {
    run_draft(opts, yokai::ThemeHour::Terminal, None).await
}

/// Carry the preparation form into advanced editing without saving it first.
pub(crate) async fn run_draft(
    opts: InitOptions,
    theme: yokai::ThemeHour,
    draft: Option<serde_yaml::Value>,
) -> Result<bool> {
    let working_folder = opts.working_folder.clone();
    let cfg_path = yokai::settings::durable_path(&working_folder);
    let original = yokai::settings::read(&cfg_path)?;
    let proposed = draft.or_else(|| original.clone());

    // Existing config becomes the defaults, so a re-run is a reconfigure rather than
    // a reset.
    let proj: config::ProjectConfig = serde_yaml::from_value(
        proposed
            .clone()
            .unwrap_or(serde_yaml::Value::Mapping(Default::default())),
    )?;
    let build = proj.build.unwrap_or_default();
    let roles = proj.roles.unwrap_or_default();
    let role_overrides_enabled = roles_any_set(&roles);
    let swarm = proj.swarm.unwrap_or_default();
    let agent = opts.agent.or(proj.agent).unwrap_or_else(|| "claude".into());
    let model = opts.model.or(proj.model);
    let effort = opts.effort.or(proj.effort);
    let stamp = stamp_candidate(&agent, model.clone(), effort.clone());
    let (tiers_from_file, [low, medium, high, ultra]) = match &proj.tiers {
        Some(t) => (
            true,
            [
                t.low.clone().unwrap_or_else(|| vec![stamp.clone()]),
                t.medium.clone().unwrap_or_else(|| vec![stamp.clone()]),
                t.high.clone().unwrap_or_else(|| vec![stamp.clone()]),
                t.ultra.clone().unwrap_or_else(|| vec![stamp.clone()]),
            ],
        ),
        _ => (false, uniform_bands(stamp)),
    };
    let defaults = Resolved {
        token_savings: proj.token_savings.unwrap_or(false),
        agent,
        model,
        effort,
        low,
        medium,
        high,
        ultra,
        session_options: proj.session_options.unwrap_or_default(),
        permission: opts
            .permission
            .or(proj.permission)
            .unwrap_or(PermissionChoice::ApproveAll),
        max_iters: opts.max_iters.or(build.max_iters),
        build_judge: build.judge.unwrap_or(true),
        recovery: proj.recovery.as_ref().map(|r| r.enabled).unwrap_or(true),
        // Inert for init — sandbox is `yokai`'s concern (ADR-0032); the shared
        // wizard draft carries the fields but init never writes them.
        sandbox_enabled: false,
        sandbox_backend: SandboxBackend::default(),
        sandbox_image: String::new(),
        role_overrides_enabled,
        roles,
        swarm_enabled: swarm.enabled.unwrap_or(false),
        swarm_max_workers: swarm.max_workers.unwrap_or(DEFAULT_MAX_WORKERS),
        scaffold_agents: Vec::new(),
        tiers_from_file,
    };

    let interactive = !opts.yes;

    let resolved = if interactive {
        match crate::wizard::run_init(&defaults, &opts.repo, theme).await? {
            Some(r) => r,
            None => {
                return Ok(false);
            }
        }
    } else {
        defaults.clone()
    };

    if yokai::settings::read(&cfg_path)? != original {
        anyhow::bail!("settings changed during review; reload before continuing");
    }
    write_config(&working_folder, proposed, &defaults, &resolved)?;
    crate::setup::ensure_gitignore(&opts.repo)?;
    Ok(true)
}

// ── writing the files ─────────────────────────────────────────────────────────

fn write_config(
    working_folder: &Path,
    original: Option<serde_yaml::Value>,
    before: &Resolved,
    after: &Resolved,
) -> Result<()> {
    let path = yokai::settings::durable_path(working_folder);
    let rendered: serde_yaml::Value = serde_yaml::from_str(&render_config_yml(after))?;
    let value = match original {
        Some(mut original) => {
            let before = serde_yaml::from_str(&render_config_yml(before))?;
            apply_edits(&mut original, &before, &rendered);
            original
        }
        None => rendered,
    };
    // Never discard misplaced effort choices during reconfiguration.
    if value.get("phases").is_some() && path != working_folder.join("yokai.yml") {
        anyhow::bail!("move phase overrides to .koi/run/yokai.yml before reconfiguring");
    }
    yokai::settings::validate(&path, &value)?;
    yokai::settings::write(&path, &value)?;
    Ok(())
}

/// Apply only controls the user changed; preserve fields absent from the wizard.
pub(crate) fn apply_edits(
    target: &mut serde_yaml::Value,
    before: &serde_yaml::Value,
    after: &serde_yaml::Value,
) {
    use serde_yaml::Value;
    if before == after {
        return;
    }
    if let (Value::Mapping(before), Value::Mapping(after)) = (before, after) {
        if !target.is_mapping() {
            *target = Value::Mapping(Default::default());
        }
        if let Some(target) = target.as_mapping_mut() {
            for key in before.keys().chain(after.keys()) {
                let old = before.get(key).unwrap_or(&Value::Null);
                let new = after.get(key).unwrap_or(&Value::Null);
                if old != new {
                    apply_edits(target.entry(key.clone()).or_insert(Value::Null), old, new);
                }
            }
        }
    } else {
        *target = after.clone();
    }
}

fn render_config_yml(r: &Resolved) -> String {
    let session_options = if r.session_options.is_empty() {
        "# session_options:      # opaque ACP knobs, e.g. Mode / reasoning / fast\n\
         #   Mode: agent\n\
         #   fast: \"true\""
            .into()
    } else {
        let mut s = String::from("session_options:\n");
        for (k, v) in &r.session_options {
            s.push_str(&format!("  {k}: {v:?}\n"));
        }
        s
    };
    let timeouts = "# agent_timeout_secs: 1800   # wall-clock per agent turn (default 30m)\n\
         # sensor_timeout_secs: 900    # wall-clock per sensor script (default 15m)";
    let roles = if r.role_overrides_enabled && roles_any_set(&r.roles) {
        format!("\n{}", render_roles_yml(&r.roles))
    } else {
        String::new()
    };
    let swarm = render_swarm_yml(r);
    let iters = match r.max_iters {
        Some(n) => format!(
            "  max_iters: {n}        # coder iterations to turn the gate green before halting"
        ),
        None => {
            "  # max_iters: 3          # omit = unlimited coder iterations (sensors + judge decide)"
                .into()
        }
    };
    format!(
        "# .koi/yokai.yml — how the junji driver runs this project (ADR-0007 / ADR-0004).
# Written by `yokai`; read by `yokai` / `yokai doctor`.
# Precedence: CLI flag > this file > built-in default.
# Per-run choices (--once, --headless, --guarded, --host) are NOT here — they are
# launch flags, never persisted.
# Sandbox settings share this file; sensors stay in .koi/sensors/.

{tiers}
{session_options}
{timeouts}
permission: {perm}          # approve-all | approve-reads | deny-all
token_savings: {token_savings} # reuse two sessions per phase; review required, no swarms
{roles}
build:
{iters}
  judge: {judge}            # run the advisory review judge each iteration
#   guides:                 # extra feedforward files the coder reads first
#     - docs/style.md
recovery: {recovery}          # repair + diagnose → fix → re-enter; false = halt immediately
{swarm}
",
        tiers = render_tiers_yml(r),
        session_options = session_options,
        timeouts = timeouts,
        perm = perm_kebab(r.permission),
        roles = roles,
        iters = iters,
        token_savings = r.token_savings,
        judge = r.token_savings || r.build_judge,
        recovery = r.recovery,
        swarm = swarm,
    )
}

fn render_candidate_yml(c: &Candidate) -> String {
    let mut lines = vec![format!("    - agent: {}", c.agent)];
    if let Some(m) = &c.model {
        lines.push(format!("      model: {m:?}"));
    }
    if let Some(e) = &c.effort {
        lines.push(format!("      effort: {e:?}"));
    }
    if let Some(s) = &c.speed {
        lines.push(format!("      speed: {s:?}"));
    }
    lines.join("\n")
}

fn render_band_yml(name: &str, list: &[Candidate]) -> String {
    let mut s = format!("  {name}:\n");
    for c in list {
        s.push_str(&render_candidate_yml(c));
        s.push('\n');
    }
    s
}

fn render_tiers_yml(r: &Resolved) -> String {
    format!(
        "tiers:\n\
         # retry_after_secs: 3600   # cooldown after a skip (unreachable / limited / unstable)\n\
         {}{}{}{}",
        render_band_yml("low", &r.low),
        render_band_yml("medium", &r.medium),
        render_band_yml("high", &r.high),
        render_band_yml("ultra", &r.ultra),
    )
}

fn render_swarm_yml(r: &Resolved) -> String {
    if r.swarm_enabled && !r.token_savings {
        let n = r.swarm_max_workers.max(1);
        format!("swarm:\n  enabled: true\n  max_workers: {n}         # item cap and concurrency\n")
    } else {
        "# swarm:                    # omit = off (kill-switch; [swarm] phases still need enabled)\n\
         #   enabled: true\n\
         #   max_workers: 8          # item cap and concurrency\n"
            .into()
    }
}

fn role_override_is_set(o: &RoleOverride) -> bool {
    o.tier.is_some()
}

pub(crate) fn roles_any_set(r: &RolesFileConfig) -> bool {
    [
        r.plan.as_ref(),
        r.coder.as_ref(),
        r.judge.as_ref(),
        r.seal.as_ref(),
        r.triage.as_ref(),
        r.repair.as_ref(),
        r.fix.as_ref(),
    ]
    .into_iter()
    .flatten()
    .any(role_override_is_set)
}

fn render_role_override(name: &str, o: &RoleOverride) -> Option<String> {
    let tier = o.tier?;
    Some(format!("  {name}:\n    tier: {}", tier.as_str()))
}

fn render_roles_yml(roles: &RolesFileConfig) -> String {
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
        if let Some(o) = ov {
            if let Some(block) = render_role_override(name, o) {
                parts.push(block);
            }
        }
    }
    if parts.is_empty() {
        return String::new();
    }
    format!(
        "# Per-role tier lifts (ADR-0049). Omit a slot to use the phase tag\n\
         # (plan/coder/judge/seal) or ultra (repair/fix/triage).\n\
roles:\n\
{}\n",
        parts.join("\n")
    )
}

pub(crate) fn perm_kebab(p: PermissionChoice) -> &'static str {
    match p {
        PermissionChoice::ApproveAll => "approve-all",
        PermissionChoice::ApproveReads => "approve-reads",
        PermissionChoice::DenyAll => "deny-all",
    }
}

pub(crate) async fn is_git_repo(repo: &Path) -> bool {
    tokio::process::Command::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .current_dir(repo)
        .output()
        .await
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("koi-init-{}-{tag}", std::process::id()))
    }

    fn opts(working_folder: PathBuf) -> InitOptions {
        InitOptions {
            // `repo` defaults to the working folder itself so `ensure_gitignore`
            // writes into the per-test temp dir, never the real cwd. Tests that
            // exercise the `.gitignore` set `repo` to a proper temp repo.
            repo: working_folder.clone(),
            working_folder,
            yes: true, // non-interactive: no prompts in tests
            agent: None,
            model: None,
            effort: None,
            permission: None,
            max_iters: None,
        }
    }

    fn run_layout(tag: &str) -> (PathBuf, PathBuf) {
        let repo = scratch(tag);
        let _ = std::fs::remove_dir_all(&repo);
        let home = repo.join(".koi");
        let run = home.join("run");
        (repo, run)
    }

    #[test]
    fn render_config_has_no_sandbox_block() {
        let mut r = Resolved::for_tests("claude");
        r.sandbox_enabled = true;
        r.sandbox_backend = SandboxBackend::Docker;
        r.sandbox_image = "node:22".into();
        let yml = render_config_yml(&r);
        assert!(!yml.contains("sandbox:"), "{yml}");
        assert!(yml.contains(".koi/yokai.yml"), "{yml}");
        assert!(yml.contains("tiers:"), "{yml}");
        assert!(yml.contains("  low:"), "{yml}");
        assert!(yml.contains("  medium:"), "{yml}");
        assert!(yml.contains("  high:"), "{yml}");
        assert!(yml.contains("  ultra:"), "{yml}");
    }

    #[test]
    fn changing_a_wizard_control_preserves_unexposed_configuration() {
        let dir = tempfile::tempdir().unwrap();
        let original: serde_yaml::Value = serde_yaml::from_str(
            "agent_timeout_secs: 72\nsensor_timeout_secs: 13\nbuild:\n  judge: true\n  guides: [docs/style.md]\n  judge_model: custom\ntiers:\n  retry_after_secs: 9\n  medium: [{agent: codex}]\nrecovery: {repair: true, model: custom, max_grants: 5}\nsandbox: {enabled: false, name: custom-vm, memory: 24g, cpus: 7}\n"
        ).unwrap();
        let before = Resolved::for_tests("claude");
        let mut after = before.clone();
        after.build_judge = false;
        write_config(dir.path(), Some(original.clone()), &before, &after).unwrap();
        let actual = yokai::settings::read(&dir.path().join("yokai.yml"))
            .unwrap()
            .unwrap();
        let mut expected = original;
        expected["build"]["judge"] = serde_yaml::Value::Bool(false);
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn partial_tiers_survive_reconfiguration() {
        let dir = tempfile::tempdir().unwrap();
        let source = "tiers:\n  medium: [{agent: codex, model: custom}]\n";
        std::fs::write(dir.path().join("yokai.yml"), source).unwrap();
        run(opts(dir.path().into())).await.unwrap();
        let actual = yokai::settings::read(&dir.path().join("yokai.yml"))
            .unwrap()
            .unwrap();
        assert_eq!(
            actual,
            serde_yaml::from_str::<serde_yaml::Value>(source).unwrap()
        );
    }

    #[tokio::test]
    async fn token_savings_round_trips_and_constrains_rendered_settings() {
        let dir = tempfile::tempdir().unwrap();
        let mut r = Resolved::for_tests("claude");
        r.token_savings = true;
        r.build_judge = false;
        r.swarm_enabled = true;
        std::fs::write(dir.path().join("yokai.yml"), render_config_yml(&r)).unwrap();
        run(opts(dir.path().to_path_buf())).await.unwrap();
        let cfg = config::load_project(dir.path()).unwrap();
        assert_eq!(cfg.token_savings, Some(true));
        assert_eq!(cfg.build.unwrap().judge, Some(true));
        assert!(!cfg.swarm.unwrap_or_default().enabled.unwrap_or(false));
    }

    #[tokio::test]
    async fn writes_durable_config_without_method_stub() {
        let (repo, run_dir) = run_layout("default");

        let mut o = opts(run_dir.clone());
        o.repo = repo.clone();
        super::run(o).await.unwrap();

        let cfg = std::fs::read_to_string(yokai::settings::durable_path(&run_dir)).unwrap();
        assert!(cfg.contains("tiers:"));
        assert!(cfg.contains("agent: claude"));
        assert!(
            !cfg.contains("sandbox:"),
            "sandbox is yokai's concern: {cfg}"
        );

        assert!(!repo.join(".koi/sensors").exists());

        assert!(cfg.contains("build:"));
        assert!(
            !cfg.lines()
                .any(|l| l.trim_start().starts_with("max_iters:")),
            "unlimited Budget omits max_iters: {cfg}"
        );
        assert!(cfg.contains("recovery: true"), "{cfg}");
        assert!(
            !cfg.lines().any(|l| l.trim_start().starts_with("swarm:")),
            "swarm omitted (off) by default: {cfg}"
        );
        assert!(!run_dir.join("tengu.yml").exists());
        assert!(!run_dir.join("CONTEXT.md").exists());
        assert!(!run_dir.join("BACKLOG.md").exists());

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[tokio::test]
    async fn never_overwrites_an_existing_context() {
        let (repo, run_dir) = run_layout("ctx");
        std::fs::create_dir_all(&run_dir).unwrap();
        std::fs::write(run_dir.join("CONTEXT.md"), "# hand-written\n").unwrap();

        let mut o = opts(run_dir.clone());
        o.repo = repo.clone();
        super::run(o).await.unwrap();

        // CONTEXT untouched; config still written.
        assert_eq!(
            std::fs::read_to_string(run_dir.join("CONTEXT.md")).unwrap(),
            "# hand-written\n"
        );
        assert!(yokai::settings::durable_path(&run_dir).is_file());

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[tokio::test]
    async fn reconfigure_keeps_existing_values_as_defaults() {
        let (repo, run_dir) = run_layout("reconf");
        std::fs::create_dir_all(&run_dir).unwrap();
        // A live project (BACKLOG present) with a cursor config.
        std::fs::write(run_dir.join("BACKLOG.md"), "# live\n").unwrap();
        std::fs::write(yokai::settings::durable_path(&run_dir), "agent: cursor\n").unwrap();

        // Re-run with no overrides: existing agent survives.
        let mut o = opts(run_dir.clone());
        o.repo = repo.clone();
        super::run(o).await.unwrap();

        let cfg = std::fs::read_to_string(yokai::settings::durable_path(&run_dir)).unwrap();
        assert!(cfg.contains("agent: cursor"));

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[tokio::test]
    async fn init_persists_opencode_agent_choice() {
        let (repo, run_dir) = run_layout("opencode");

        let mut options = opts(run_dir.clone());
        options.repo = repo.clone();
        options.agent = Some("opencode".to_string());

        super::run(options).await.unwrap();

        let cfg = std::fs::read_to_string(yokai::settings::durable_path(&run_dir)).unwrap();
        assert!(cfg.contains("agent: opencode"));

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[tokio::test]
    async fn init_persists_codex_agent_choice() {
        let (repo, run_dir) = run_layout("codex");

        let mut options = opts(run_dir.clone());
        options.repo = repo.clone();
        options.agent = Some("codex".to_string());

        super::run(options).await.unwrap();

        let cfg = std::fs::read_to_string(yokai::settings::durable_path(&run_dir)).unwrap();
        assert!(cfg.contains("agent: codex"));

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[tokio::test]
    async fn init_never_touches_an_existing_sandbox_declaration() {
        let (repo, run_dir) = run_layout("sandbox-untouched");
        std::fs::create_dir_all(repo.join(".koi")).unwrap();
        std::fs::write(
            repo.join(".koi/yokai.yml"),
            "sandbox:\n  enabled: true\n  backend: apple\n  image: hand-picked\n",
        )
        .unwrap();

        let mut o = opts(run_dir.clone());
        o.repo = repo.clone();
        super::run(o).await.unwrap();

        // Durable declaration untouched byte-for-byte (ADR-0032: setup owns it).
        assert_eq!(
            config::load_sandbox(&repo.join(".koi"))
                .unwrap()
                .image
                .as_deref(),
            Some("hand-picked")
        );
        assert!(!repo.join(".koi/Dockerfile.sandbox").exists());

        let _ = std::fs::remove_dir_all(&repo);
    }

    fn resolved_for_render() -> Resolved {
        Resolved::for_tests("claude")
    }

    #[test]
    fn render_config_writes_swarm_when_enabled() {
        let mut r = resolved_for_render();
        r.swarm_enabled = true;
        r.swarm_max_workers = 4;
        let yml = render_config_yml(&r);
        assert!(yml.contains("swarm:"), "{yml}");
        assert!(yml.contains("  enabled: true"), "{yml}");
        assert!(yml.contains("  max_workers: 4"), "{yml}");
        assert!(!yml.contains("# swarm:"), "{yml}");
    }

    #[tokio::test]
    async fn reconfigure_keeps_existing_swarm() {
        let (repo, run_dir) = run_layout("reconf-swarm");
        std::fs::create_dir_all(&run_dir).unwrap();
        std::fs::write(run_dir.join("BACKLOG.md"), "# live\n").unwrap();
        std::fs::write(
            yokai::settings::durable_path(&run_dir),
            "agent: claude\nswarm:\n  enabled: true\n  max_workers: 3\n",
        )
        .unwrap();

        let mut o = opts(run_dir.clone());
        o.repo = repo.clone();
        super::run(o).await.unwrap();

        let cfg = std::fs::read_to_string(yokai::settings::durable_path(&run_dir)).unwrap();
        assert!(cfg.contains("enabled: true"), "{cfg}");
        assert!(cfg.contains("max_workers: 3"), "{cfg}");

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn human_tokens_compact() {
        assert_eq!(human_tokens(200_000), "200k");
        assert_eq!(human_tokens(1_000_000), "1M");
        assert_eq!(human_tokens(1_500_000), "1.5M");
        assert_eq!(human_tokens(512), "512");
    }

    #[test]
    fn model_choices_label_window_and_select_default() {
        let menu = tori::ModelMenu {
            current: Some("opus".to_string()),
            models: vec![
                tori::ModelInfo {
                    id: "opus".to_string(),
                    name: "Claude Opus".to_string(),
                    description: None,
                    context_window: Some(200_000),
                },
                tori::ModelInfo {
                    id: "sonnet".to_string(),
                    name: "Claude Sonnet".to_string(),
                    description: None,
                    context_window: None,
                },
            ],
        };
        // "(agent default)" + the two models.
        let (choices, start) = build_model_choices(&menu, Some("sonnet"));
        assert_eq!(choices.len(), 3);
        assert!(choices[0].id.is_none());
        // opus shows its window and a "(current)" tag.
        assert!(choices[1].label.contains("200k"));
        assert!(choices[1].label.contains("(current)"));
        // the cursor starts on the configured model (sonnet, index 2).
        assert_eq!(start, 2);
        assert_eq!(choices[2].id.as_deref(), Some("sonnet"));
        // an unknown configured model falls back to "(agent default)".
        let (_c, start0) = build_model_choices(&menu, Some("haiku"));
        assert_eq!(start0, 0);
    }

    #[tokio::test]
    async fn init_writes_a_repo_root_gitignore_for_tool_noise() {
        let repo = scratch("gi-new");
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();
        let mut o = opts(repo.join(".koi/run"));
        o.repo = repo.clone();

        super::run(o).await.unwrap();

        let gi = std::fs::read_to_string(repo.join(".gitignore")).unwrap();
        assert!(
            gi.contains(".cursor/"),
            "should ignore cursor droppings: {gi}"
        );

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[tokio::test]
    async fn init_gitignore_preserves_existing_and_is_idempotent() {
        let repo = scratch("gi-idem");
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::write(repo.join(".gitignore"), "target/\n").unwrap();

        // Two runs (init, then a reconfigure) must not duplicate the block.
        let mut first = opts(repo.join(".koi/run"));
        first.repo = repo.clone();
        super::run(first).await.unwrap();
        let mut second = opts(repo.join(".koi/run"));
        second.repo = repo.clone();
        super::run(second).await.unwrap();

        let gi = std::fs::read_to_string(repo.join(".gitignore")).unwrap();
        assert!(gi.contains("target/"), "preserves the user's entries: {gi}");
        assert_eq!(
            gi.matches(".cursor/").count(),
            1,
            "a reconfigure re-run must not duplicate the block: {gi}"
        );

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn toggle_model_appends_then_removes() {
        let mut list = Vec::new();
        toggle_model(&mut list, "claude", Some("haiku".into()), None);
        toggle_model(&mut list, "cursor", Some("composer".into()), None);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].agent, "claude");
        assert_eq!(list[1].agent, "cursor");
        toggle_model(&mut list, "claude", Some("haiku".into()), None);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].agent, "cursor");
    }

    #[test]
    fn move_candidate_reorders_preference() {
        let mut list = vec![
            stamp_candidate("a", None, None),
            stamp_candidate("b", None, None),
            stamp_candidate("c", None, None),
        ];
        move_candidate(&mut list, 2, -1);
        assert_eq!(list[1].agent, "c");
        assert_eq!(list[2].agent, "b");
        move_candidate(&mut list, 0, -1);
        assert_eq!(list[0].agent, "a");
    }

    #[test]
    fn format_candidate_shows_defaults_and_overlays() {
        let mut c = stamp_candidate("claude", Some("opus".into()), Some("high".into()));
        c.speed = Some("true".into());
        let s = format_candidate(&c);
        assert!(s.contains("claude / opus"), "{s}");
        assert!(s.contains("effort=high"), "{s}");
        assert!(s.contains("speed=true"), "{s}");
    }

    #[test]
    fn render_roles_writes_tier_lifts() {
        let mut r = Resolved::for_tests("claude");
        r.role_overrides_enabled = true;
        r.roles.judge = Some(RoleOverride {
            tier: Some(ModelTier::High),
        });
        let yml = render_config_yml(&r);
        assert!(yml.contains("roles:"), "{yml}");
        assert!(yml.contains("  judge:"), "{yml}");
        assert!(yml.contains("    tier: high"), "{yml}");
        assert!(!yml.contains("    agent:"), "{yml}");
    }

    #[test]
    fn restamp_and_cascade_stamps_all_bands_from_new_agent_when_none_dirty() {
        let mut draft = Resolved::for_tests("claude");
        draft.agent = "opencode".into();
        restamp_and_cascade(&mut draft, &[false; 4]);
        let want = vec![stamp_candidate("opencode", None, None)];
        assert_eq!(draft.low, want);
        assert_eq!(draft.medium, want);
        assert_eq!(draft.high, want);
        assert_eq!(draft.ultra, want);
    }

    #[test]
    fn restamp_and_cascade_keeps_dirty_medium_and_copies_it_onto_clean_later_bands() {
        let mut draft = Resolved::for_tests("claude");
        let medium = vec![stamp_candidate("cursor", Some("composer".into()), None)];
        draft.medium = medium.clone();
        draft.agent = "opencode".into();
        restamp_and_cascade(&mut draft, &[false, true, false, false]);
        assert_eq!(draft.low, vec![stamp_candidate("opencode", None, None)]);
        assert_eq!(draft.medium, medium);
        assert_eq!(draft.high, medium);
        assert_eq!(draft.ultra, medium);
    }

    #[test]
    fn restamp_and_cascade_leaves_file_loaded_bands_when_all_dirty() {
        let mut draft = Resolved::for_tests("claude");
        draft.tiers_from_file = true;
        draft.low = vec![stamp_candidate("claude", Some("haiku".into()), None)];
        draft.medium = vec![stamp_candidate("cursor", None, None)];
        draft.high = vec![stamp_candidate("opencode", Some("gpt".into()), None)];
        draft.ultra = vec![stamp_candidate("codex", None, None)];
        let before = [
            draft.low.clone(),
            draft.medium.clone(),
            draft.high.clone(),
            draft.ultra.clone(),
        ];
        draft.agent = "opencode".into();
        restamp_and_cascade(&mut draft, &[true; 4]);
        assert_eq!(draft.low, before[0]);
        assert_eq!(draft.medium, before[1]);
        assert_eq!(draft.high, before[2]);
        assert_eq!(draft.ultra, before[3]);
    }

    #[test]
    fn cascade_bands_copies_full_previous_list_without_restamping_low() {
        let mut draft = Resolved::for_tests("claude");
        draft.low = vec![
            stamp_candidate("claude", Some("haiku".into()), None),
            stamp_candidate("cursor", Some("composer".into()), Some("high".into())),
        ];
        draft.agent = "opencode".into();
        cascade_bands(&mut draft, &[false; 4]);
        assert_eq!(draft.low.len(), 2);
        assert_eq!(draft.low[0].model.as_deref(), Some("haiku"));
        assert_eq!(draft.medium, draft.low);
        assert_eq!(draft.high, draft.low);
        assert_eq!(draft.ultra, draft.low);
    }

    #[tokio::test]
    async fn yes_stamps_one_candidate_on_every_band() {
        let (repo, run_dir) = run_layout("yes-stamp");
        let mut o = opts(run_dir.clone());
        o.repo = repo.clone();
        o.agent = Some("cursor".into());
        o.model = Some("composer".into());
        o.effort = Some("high".into());
        super::run(o).await.unwrap();
        let cfg = std::fs::read_to_string(yokai::settings::durable_path(&run_dir)).unwrap();
        let n = cfg.matches("agent: cursor").count();
        assert_eq!(n, 4, "one candidate per band: {cfg}");
        assert_eq!(cfg.matches("model: composer").count(), 4, "{cfg}");
        assert_eq!(cfg.matches("effort: high").count(), 4, "{cfg}");
        let _ = std::fs::remove_dir_all(&repo);
    }
}
