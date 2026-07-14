//! Environment preflight for `mugen doctor` (and yokai's fail-fast startup). Checks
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
                "{} not found — create it with `mugen init`, then scaffold with `/junji begin`",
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
                "{} not found — `mugen init` writes it; built-in defaults apply (agent={})",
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

    // The gate fails closed when absent, so flag a missing one loudly.
    let gate = cfg.gate_script();
    if gate.is_file() {
        checks.push(Check::ok("gate", gate.display().to_string()));
    } else {
        checks.push(Check::warn(
            "gate",
            format!("{} not found — the gate fails closed, so every phase halts red until you add it (exit 0 ⇒ pass)", gate.display()),
        ));
    }

    // Sandbox mode (ADR-0020 / ADR-0024): only required when enabled on the host launcher path.
    if cfg.sandbox.enabled && !crate::sandbox::is_inner() {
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
                        "not found — install Docker Sandboxes and `sbx login`, or set sandbox.enabled: false / pass `--host`",
                    )),
                }

                match crate::sandbox::resolve_kit_dir(&cfg.agent) {
                    Ok(kit) => checks.push(Check::ok("sandbox kit", kit.display().to_string())),
                    Err(e) => checks.push(Check::fail("sandbox kit", e.to_string())),
                }

                for pin in &cfg.sandbox.tools {
                    match crate::sandbox::resolve_kit_named(&pin.kit_name()) {
                        Ok(kit) => checks.push(Check::ok(
                            format!("toolchain {}", pin.id),
                            format!("{} ({})", pin.as_spec(), kit.display()),
                        )),
                        Err(e) => {
                            checks.push(Check::fail(format!("toolchain {}", pin.id), e.to_string()))
                        }
                    }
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
                    "sandbox image",
                    cfg.sandbox.resolved_image().to_string(),
                ));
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
    }

    checks
}

/// In-VM probes for `mugen doctor --probe` (ADR-0021 / ADR-0024).
/// Docker: toolchain pins. Apple: named container + agent adapter on PATH.
pub async fn toolchain_probe(cfg: &RunConfig) -> Vec<Check> {
    if !cfg.sandbox.enabled || crate::sandbox::is_inner() {
        return Vec::new();
    }
    match cfg.sandbox.backend {
        crate::config::SandboxBackend::Docker if cfg.sandbox.tools.is_empty() => Vec::new(),
        crate::config::SandboxBackend::Docker => {
            tokio::task::spawn_blocking({
                let cfg = cfg.clone();
                move || toolchain_probe_docker(&cfg)
            })
            .await
            .unwrap_or_else(|e| {
                vec![Check::fail(
                    "toolchain probe",
                    format!("probe task failed: {e}"),
                )]
            })
        }
        crate::config::SandboxBackend::Apple => {
            tokio::task::spawn_blocking({
                let cfg = cfg.clone();
                move || apple_sandbox_probe(&cfg)
            })
            .await
            .unwrap_or_else(|e| {
                vec![Check::fail(
                    "apple sandbox probe",
                    format!("probe task failed: {e}"),
                )]
            })
        }
    }
}

fn toolchain_probe_docker(cfg: &RunConfig) -> Vec<Check> {
    let mut checks = Vec::new();
    let name = crate::sandbox::resolved_sandbox_name(cfg);
    match crate::sandbox::sandbox_is_present(crate::config::SandboxBackend::Docker, &name) {
        Ok(false) => {
            checks.push(Check::warn(
                "toolchain probe",
                format!(
                    "sandbox `{name}` not created yet — run `yokai` once to provision toolchains"
                ),
            ));
            return checks;
        }
        Err(e) => {
            checks.push(Check::fail("toolchain probe", e.to_string()));
            return checks;
        }
        Ok(true) => {}
    }

    for pin in &cfg.sandbox.tools {
        let label = format!("probe {}", pin.as_spec());
        match crate::toolchain::probe_shell_command(pin) {
            Ok(script) => {
                match crate::sandbox::exec_bash_capture(
                    crate::config::SandboxBackend::Docker,
                    &name,
                    &script,
                ) {
                    Ok(out) => {
                        let detail = out.lines().next().unwrap_or("ok").to_string();
                        checks.push(Check::ok(label, detail));
                    }
                    Err(e) => checks.push(Check::fail(
                        label,
                        format!(
                            "{e} — fix sandbox.tools or recreate the sandbox; extras → .mugen/sandbox-setup.sh"
                        ),
                    )),
                }
            }
            Err(e) => checks.push(Check::fail(label, e.to_string())),
        }
    }
    checks
}

fn apple_sandbox_probe(cfg: &RunConfig) -> Vec<Check> {
    let mut checks = Vec::new();
    let name = crate::sandbox::resolved_sandbox_name(cfg);
    match crate::sandbox::sandbox_is_present(crate::config::SandboxBackend::Apple, &name) {
        Ok(false) => {
            checks.push(Check::warn(
                "apple sandbox",
                format!(
                    "container `{name}` not created yet — run `yokai` once; \
                     then auth the agent inside the VM (ADR-0024)"
                ),
            ));
            return checks;
        }
        Err(e) => {
            checks.push(Check::fail("apple sandbox", e.to_string()));
            return checks;
        }
        Ok(true) => {
            checks.push(Check::ok("apple sandbox", format!("container `{name}` present")));
        }
    }

    // Adapter presence: Claude needs Node/npx; cursor/opencode are CLIs on PATH.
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
    match crate::sandbox::exec_bash_capture(crate::config::SandboxBackend::Apple, &name, probe) {
        Ok(_) => checks.push(Check::ok(
            "agent adapter",
            format!("{} reachable in-VM (auth is separate — login inside the container)", cfg.agent),
        )),
        Err(e) => checks.push(Check::fail(
            "agent adapter",
            format!(
                "{e} — install the agent inside the Apple Container \
                 (image / .mugen/sandbox-setup.sh), then auth in-VM"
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
            "no ANTHROPIC_API_KEY — log in with `claude auth login`. Confirm end-to-end with `mugen doctor --probe`",
        ),
        "opencode" => Check::warn(
            "auth",
            "configure an OpenCode provider with `opencode` then `/connect`. Confirm end-to-end with `mugen doctor --probe`",
        ),
        agent => Check::warn(
            "auth",
            format!(
                "the connector reuses {agent}'s own login. Confirm end-to-end with `mugen doctor --probe`"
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
                "the agent ran but {} reported an error — configure the agent's own credentials, then retry `mugen doctor --probe`",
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
