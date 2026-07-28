//! Environment preflight for `koi doctor` (and yokai's fail-fast startup). Checks
//! the things a run needs *before* spending a single agent turn: the external agent
//! tool, git, that the repo is a git repo, that the working folder has its files,
//! and that the gate exists. Auth is the one thing that can't be proven structurally
//! — `--probe` does a tiny live round-trip through the connector.
//!
//! `doctor` exists because the first thing that bites a new user is "agent not
//! installed / not logged in" — both invisible until the first phase fails.

use crate::config::RunConfig;
use crate::domain::PhaseStatus;
use tokio::process::Command;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Ok,
    Warn,
    Fail,
}

/// One diagnostic line: a level, a short label, and an actionable detail.
pub struct Check {
    pub level: Level,
    pub label: String,
    pub detail: String,
}

impl Check {
    fn at(level: Level, label: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            level,
            label: label.into(),
            detail: detail.into(),
        }
    }
    fn ok(label: impl Into<String>, detail: impl Into<String>) -> Self {
        Self::at(Level::Ok, label, detail)
    }
    fn warn(label: impl Into<String>, detail: impl Into<String>) -> Self {
        Self::at(Level::Warn, label, detail)
    }
    fn fail(label: impl Into<String>, detail: impl Into<String>) -> Self {
        Self::at(Level::Fail, label, detail)
    }
}

/// Run `program args…`; return the first trimmed stdout line on exit 0, else None.
async fn probe_version(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().await.ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout);
    let line = s.lines().next().unwrap_or("").trim().to_string();
    Some(if line.is_empty() { "ok".into() } else { line })
}

/// All checks that don't cost an agent turn. Ordered tools → repo → working folder.
pub async fn structural(cfg: &RunConfig) -> Vec<Check> {
    let mut checks = Vec::new();

    // The connector spawns the agent's own ACP adapter; it owns the knowledge of
    // which PATH tool each adapter needs (claude → node; cursor → cursor-agent;
    // opencode → opencode).
    match tori::preflight::adapter_tool(&cfg.agent) {
        Some(t) => match probe_version(t.program, t.version_args).await {
            Some(v) => checks.push(Check::ok(t.program, v)),
            None => checks.push(Check::fail(t.program, t.install_hint)),
        },
        None => checks.push(Check::warn(
            "agent",
            format!(
                "`{}` is unsupported — claude, cursor, and opencode have adapter recipes (ADR-0003)",
                cfg.agent
            ),
        )),
    }

    // git — the supervisor proves commits via HEAD before/after.
    match probe_version("git", &["--version"]).await {
        Some(v) => checks.push(Check::ok("git", v)),
        None => checks.push(Check::fail("git", "not found — required to verify commits")),
    }

    // repo is actually a git repo.
    let is_git = Command::new("git")
        .args(["rev-parse", "--git-dir"])
        .current_dir(&cfg.repo)
        .output()
        .await
        .map(|o| o.status.success())
        .unwrap_or(false);
    if is_git {
        checks.push(Check::ok("git repo", cfg.repo.display().to_string()));
    } else {
        checks.push(Check::fail(
            "git repo",
            format!(
                "{} is not a git repo — run from inside your repo, or `git init` it",
                cfg.repo.display()
            ),
        ));
    }

    // Working folder + its files.
    if cfg.working_folder.is_dir() {
        checks.push(Check::ok(
            "working folder",
            cfg.working_folder.display().to_string(),
        ));
    } else {
        checks.push(Check::fail(
            "working folder",
            format!(
                "{} not found — create it with `koi init`, then scaffold with `/junji begin`",
                cfg.working_folder.display()
            ),
        ));
    }

    // Driver config (optional). Present + parseable ⇒ ok; absent ⇒ a soft note
    // (defaults apply); unparseable ⇒ fail, since a real run would error on it.
    let cfg_path = crate::config::project_config_path(&cfg.working_folder);
    if cfg_path.is_file() {
        match crate::config::load_project(&cfg.working_folder) {
            Ok(_) => checks.push(Check::ok(
                "config",
                format!("{} (agent={})", cfg_path.display(), cfg.agent),
            )),
            Err(e) => checks.push(Check::fail(
                "config",
                format!("{} unparseable: {e}", cfg_path.display()),
            )),
        }
    } else {
        checks.push(Check::warn(
            "config",
            format!(
                "{} not found — `koi init` writes it; built-in defaults apply (agent={})",
                cfg_path.display(),
                cfg.agent
            ),
        ));
    }

    let worklog = cfg.worklog_path();
    if worklog.is_file() {
        match crate::worklog::parse(&worklog) {
            Ok(ph) => {
                let pending = ph
                    .iter()
                    .filter(|p| p.status == PhaseStatus::Pending)
                    .count();
                checks.push(Check::ok(
                    "worklog",
                    format!("{} phases, {pending} pending", ph.len()),
                ));
            }
            Err(e) => checks.push(Check::fail("worklog", format!("unreadable: {e}"))),
        }
    } else {
        checks.push(Check::fail(
            "worklog",
            format!("{} not found", worklog.display()),
        ));
    }

    // HOW-WE-WORK.md is what the per-phase prompt points the agent at.
    let hww = cfg.how_we_work_path();
    if hww.is_file() {
        checks.push(Check::ok("how-we-work", hww.display().to_string()));
    } else {
        checks.push(Check::warn(
            "how-we-work",
            format!("{} not found — the per-phase prompt points here; runs will be low-quality without it", hww.display()),
        ));
    }

    // The gate fails closed when no sensors exist, so flag that loudly.
    let sensors_dir = cfg.sensors_dir();
    if crate::sensors::has_sensors(&sensors_dir) {
        let n = crate::sensors::discover(&sensors_dir)
            .map(|s| s.len())
            .unwrap_or(0);
        checks.push(Check::ok(
            "sensors",
            format!("{} ({} script(s))", sensors_dir.display(), n),
        ));
    } else {
        checks.push(Check::warn(
            "sensors",
            format!(
                "{} has no *.sh — the gate fails closed, so every phase halts red until you add sensors (exit 0 ⇒ pass); `koi setup` scaffolds the folder, the yokai skill / `/junji plan` author them",
                sensors_dir.display()
            ),
        ));
    }

    // Sandbox mode (ADR-0024 / ADR-0027): only required when enabled on the host launcher path.
    if cfg.sandbox.enabled && !crate::sandbox::is_inner() {
        let image = cfg.sandbox.resolved_image();
        if image.is_empty() {
            checks.push(Check::fail(
                "sandbox image",
                "sandbox.enabled requires `image` in .koi/sandbox.yml (ADR-0027)",
            ));
        } else {
            checks.push(Check::ok("sandbox image", image.to_string()));
        }

        match cfg.sandbox.backend {
            crate::config::SandboxBackend::Docker => {
                match tokio::process::Command::new("sbx")
                    .arg("version")
                    .output()
                    .await
                {
                    Ok(o) if o.status.success() => {
                        let v = String::from_utf8_lossy(&o.stdout);
                        let line = v.lines().next().unwrap_or("ok").trim();
                        checks.push(Check::ok("sbx", line.to_string()));
                    }
                    _ => checks.push(Check::fail(
                        "sbx",
                        "not found — install Docker Sandboxes and `sbx login`, or set enabled: false in sandbox.yml / pass `--host`",
                    )),
                }
            }
            crate::config::SandboxBackend::Apple => {
                match tokio::process::Command::new("container")
                    .args(["system", "version"])
                    .output()
                    .await
                {
                    Ok(o) if o.status.success() => {
                        let v = String::from_utf8_lossy(&o.stdout);
                        let line = v.lines().next().unwrap_or("ok").trim();
                        checks.push(Check::ok("container", line.to_string()));
                    }
                    _ => checks.push(Check::fail(
                        "container",
                        "not found — install Apple Container (macOS 26 + Apple silicon), \
                         run `container system start`, or set backend: docker / pass `--host`",
                    )),
                }

                match tokio::process::Command::new("container")
                    .args(["system", "status"])
                    .output()
                    .await
                {
                    Ok(o) if o.status.success() => {
                        checks.push(Check::ok("container system", "running"));
                    }
                    _ => checks.push(Check::warn(
                        "container system",
                        "not running — `container system start` before yokai",
                    )),
                }

                checks.push(Check::ok(
                    "sandbox auth",
                    "in-VM (login inside the named container once — ADR-0024)",
                ));
            }
        }

        let yokai_linux = crate::sandbox::linux_artifact_path("yokai");
        if yokai_linux.is_file() {
            checks.push(Check::ok("linux yokai", yokai_linux.display().to_string()));
        } else {
            checks.push(Check::warn(
                "linux yokai",
                format!(
                    "{} missing — ./install.sh or the first `yokai` run builds it via \
                     docker / sbx / container (scripts/build-linux-artifacts.sh)",
                    yokai_linux.display()
                ),
            ));
        }

        let setup = cfg.sandbox_setup_script();
        if setup.is_file() {
            checks.push(Check::ok("sandbox setup", setup.display().to_string()));
        }

        let dockerfile = cfg.sandbox_dockerfile();
        if dockerfile.is_file() {
            checks.push(Check::ok(
                "sandbox Dockerfile",
                dockerfile.display().to_string(),
            ));
        } else {
            checks.push(Check::warn(
                "sandbox Dockerfile",
                format!(
                    "{} missing — `koi setup` scaffolds it; build your agent into an image \
                     (ADR-0028) or ensure `image:` already includes the agent CLI",
                    dockerfile.display()
                ),
            ));
        }
    }

    checks
}

/// In-VM probes for `koi doctor --probe` (ADR-0027).
/// Verifies the named sandbox exists and the configured agent binary is on PATH.
pub async fn sandbox_probe(cfg: &RunConfig) -> Vec<Check> {
    if !cfg.sandbox.enabled || crate::sandbox::is_inner() {
        return Vec::new();
    }
    tokio::task::spawn_blocking({
        let cfg = cfg.clone();
        move || sandbox_agent_probe(&cfg)
    })
    .await
    .unwrap_or_else(|e| {
        vec![Check::fail(
            "sandbox probe",
            format!("probe task failed: {e}"),
        )]
    })
}

fn sandbox_agent_probe(cfg: &RunConfig) -> Vec<Check> {
    let mut checks = Vec::new();
    let name = crate::sandbox::resolved_sandbox_name(cfg);
    let backend = cfg.sandbox.backend;
    let label = match backend {
        crate::config::SandboxBackend::Docker => "docker sandbox",
        crate::config::SandboxBackend::Apple => "apple sandbox",
    };
    match crate::sandbox::sandbox_is_present(backend, &name) {
        Ok(false) => {
            checks.push(Check::warn(
                label,
                format!("sandbox `{name}` not created yet — run `yokai` once to create from sandbox.yml image"),
            ));
            return checks;
        }
        Err(e) => {
            checks.push(Check::fail(label, e.to_string()));
            return checks;
        }
        Ok(true) => {
            checks.push(Check::ok(label, format!("`{name}` present")));
        }
    }

    let probe = match cfg.agent.as_str() {
        "claude" => "command -v node && command -v npx",
        "cursor" => "command -v cursor-agent",
        "opencode" => "command -v opencode",
        other => {
            checks.push(Check::warn(
                "agent adapter",
                format!("no in-VM probe for agent `{other}`"),
            ));
            return checks;
        }
    };
    match crate::sandbox::exec_bash_capture(backend, &name, probe) {
        Ok(_) => checks.push(Check::ok(
            "agent adapter",
            format!(
                "{} reachable in-VM (image must include it — ADR-0027)",
                cfg.agent
            ),
        )),
        Err(e) => checks.push(Check::fail(
            "agent adapter",
            format!(
                "{e} — bake the agent into your sandbox image or install via .koi/sandbox-setup.sh"
            ),
        )),
    }
    checks
}

/// Structural auth hint — what we can say without spending a turn.
pub fn auth_hint(cfg: &RunConfig) -> Check {
    match cfg.agent.as_str() {
        "claude" if std::env::var("ANTHROPIC_API_KEY")
            .map(|value| !value.is_empty())
            .unwrap_or(false) =>
        {
            Check::ok(
                "auth",
                "ANTHROPIC_API_KEY set (the Claude adapter will use it)",
            )
        }
        "claude" => Check::warn(
            "auth",
            "no ANTHROPIC_API_KEY — log in with `claude auth login`. Confirm end-to-end with `koi doctor --probe`",
        ),
        "opencode" => Check::warn(
            "auth",
            "configure an OpenCode provider with `opencode` then `/connect`. Confirm end-to-end with `koi doctor --probe`",
        ),
        agent => Check::warn(
            "auth",
            format!(
                "the connector reuses {agent}'s own login. Confirm end-to-end with `koi doctor --probe`"
            ),
        ),
    }
}

/// Live auth round-trip: one tiny capped turn through the real connector. Costs
/// a fraction of a cent. The only honest way to prove auth, since credentials
/// live inside the agent's adapter, not anywhere we can read.
pub async fn auth_probe(cfg: &RunConfig) -> Check {
    let p = tori::preflight::auth_probe(&cfg.agent, &cfg.repo).await;
    if p.responded {
        let cost = p
            .cost_usd
            .map(|c| format!(" (~${c:.4})"))
            .unwrap_or_default();
        Check::ok("auth probe", format!("{} responded{cost}", cfg.agent))
    } else if p.agent_error {
        Check::fail(
            "auth probe",
            format!(
                "the agent ran but {} reported an error — configure the agent's own credentials, then retry `koi doctor --probe`",
                cfg.agent
            ),
        )
    } else {
        Check::fail(
            "auth probe",
            format!("could not run the agent: {}", p.error.unwrap_or_default()),
        )
    }
}

/// Fail-fast subset for bare `yokai`: any structural Fail means the runner should
/// exit before spending a turn. Returns the failing checks (empty ⇒ ready enough).
pub async fn fail_fast(cfg: &RunConfig) -> Vec<Check> {
    structural(cfg)
        .await
        .into_iter()
        .filter(|c| c.level == Level::Fail)
        .collect()
}
