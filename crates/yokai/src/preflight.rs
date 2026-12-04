//! Environment preflight for `yokai doctor` (and yokai's fail-fast startup). Checks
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

/// Where `agent` resolves from (PATH or a registry install), its version, verified or
/// not, and whether the cached registry has a newer version (ADR-0073). Fails with the
/// install command when it does not resolve.
pub fn agent_check(
    resolver: &crate::agent_launch::RegistryResolver,
    registry: Option<&koi_shared::registry::Registry>,
    agent: &str,
) -> Check {
    use koi_shared::acp_agents::Source;
    let label = format!("agent ({agent})");
    let r = match resolver.resolution(agent) {
        Ok(r) => r,
        // A verified agent that is missing fails fast; an unverified name only warns (it may
        // be a typo or not in the registry), and its first turn fails with the same message.
        Err(ref e @ koi_shared::acp_agents::NotInstalled::Missing(ref k)) if !k.verified() => {
            return Check::warn(label, e.to_string())
        }
        Err(e @ koi_shared::acp_agents::NotInstalled::UnknownName(_)) => {
            return Check::warn(label, e.to_string())
        }
        Err(e) => return Check::fail(label, e.to_string()),
    };
    let trust = if r.known.verified() {
        "verified".to_string()
    } else {
        "unverified: koi does not test this agent".to_string()
    };
    let mut level = if r.known.verified() {
        Level::Ok
    } else {
        Level::Warn
    };
    let detail = match &r.source {
        Source::Path => format!("{} · from PATH · {trust}", r.program.display()),
        Source::Registry(rec) => {
            let mut d = format!(
                "{} {} · registry install ({}) · {trust}",
                rec.id,
                rec.version,
                rec.kind.as_str()
            );
            if let Some(newer) =
                registry.and_then(|reg| koi_shared::acp_agents::update_available(reg, rec))
            {
                level = Level::Warn;
                d.push_str(&format!(
                    " · update available: {newer} — run `koi agents update {}`",
                    r.known.short()
                ));
            }
            d
        }
    };
    Check::at(level, label, detail)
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

    // Resolve every distinct agent in use (default + roles) — fail closed (ADR-0038):
    // PATH binary, else `koi agents install` record, else the install command
    // (ADR-0073). Update availability comes from the cached registry only: doctor
    // never goes online for it.
    let resolver = crate::agent_launch::resolver();
    let registry = koi_shared::acp_agents::cached_registry();
    for agent in cfg.agents_in_use() {
        checks.push(agent_check(&resolver, registry.as_ref(), &agent));
    }

    // Skills the agent uses to prepare work (junji) and helper operations (yokai).
    // Reported with the install command; yokai never installs them.
    checks.extend(skill_checks(cfg));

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
                "{} not found — prepare it with `/junji begin → plan → refine`",
                cfg.working_folder.display()
            ),
        ));
    }

    match crate::settings::load(&cfg.working_folder) {
        Ok(_)
            if crate::settings::durable_path(&cfg.working_folder).is_file()
                || crate::config::project_config_path(&cfg.working_folder).is_file() =>
        {
            checks.push(Check::ok(
                "config",
                "durable settings + optional effort overrides",
            ))
        }
        Ok(_) => checks.push(Check::fail(
            "config",
            "no saved settings — run interactive `yokai`",
        )),
        Err(e) => checks.push(Check::fail("config", e.to_string())),
    }

    let leftover = crate::config::leftover_tengu_yml(&cfg.working_folder);
    if leftover.is_file() {
        checks.push(Check::warn(
            "tengu.yml",
            format!(
                "{} is ignored; fold max_iters/judge/guides into yokai.yml `build:` and delete the file",
                leftover.display()
            ),
        ));
    }

    let backlog = cfg.backlog_path();
    let label = if crate::board::is_board(&backlog) {
        "board"
    } else {
        "backlog"
    };
    if backlog.is_file() {
        match crate::backlog::parse(&backlog) {
            Ok(ph) if ph.is_empty() => checks.push(Check::fail(
                label,
                "no phases — prepare the project with /junji plan → refine",
            )),
            Ok(ph) => {
                let runnable = ph
                    .iter()
                    .filter(|p| p.status.is_inflight() || p.status == PhaseStatus::Todo)
                    .count();
                checks.push(Check::ok(
                    label,
                    format!("{} phases, {runnable} runnable", ph.len()),
                ));
            }
            Err(e) => checks.push(Check::fail(label, format!("{e:#}"))),
        }
    } else {
        checks.push(Check::fail(
            label,
            format!("{} not found", backlog.display()),
        ));
    }

    // METHOD.md is what the per-phase prompt points the agent at.
    let hww = cfg.method_path();
    if hww.is_file() {
        checks.push(Check::ok("method", hww.display().to_string()));
    } else {
        checks.push(Check::fail(
            "method",
            format!("{} not found — the per-phase prompt points here; runs will be low-quality without it", hww.display()),
        ));
    }

    match crate::gate_review::check(cfg) {
        Ok(()) => checks.push(Check::ok(
            "gate review",
            "verification bar and sensors match the human-reviewed gate",
        )),
        Err(e) => checks.push(Check::fail(
            "gate review",
            format!("{e}; run interactive `yokai` to prepare/review"),
        )),
    }

    match crate::assessment::check(cfg) {
        Ok(()) => checks.push(Check::ok(
            "phase assessment",
            "unfinished phases have complete execution choices",
        )),
        Err(e) => checks.push(Check::fail(
            "phase assessment",
            format!("{e}; run interactive `yokai`"),
        )),
    }

    // Sandbox mode (ADR-0024 / ADR-0027): only required when enabled on the host launcher path.
    if cfg.sandbox.enabled && !crate::sandbox::is_inner() {
        let image = cfg.sandbox.resolved_image();
        if image.is_empty() {
            checks.push(Check::fail(
                "sandbox image",
                "sandbox.enabled requires `image` in .koi/yokai.yml sandbox: (ADR-0027)",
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
                        "not found — install Docker Sandboxes and `sbx login`, or set enabled: false in .koi/yokai.yml sandbox: / pass `--host`",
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

        checks.push(linux_yokai_check(&crate::sandbox::linux_resolver()));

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
                    "{} missing — `yokai` scaffolds it; build your agent into an image \
                     (ADR-0028) or ensure `image:` already includes the agent CLI",
                    dockerfile.display()
                ),
            ));
        }
    }

    checks
}

/// Installed skills are `koi doctor`'s report (framework ADR-0015). Yokai warns only when the
/// method skill is missing for an agent in use, and points there; execution reads repository
/// files and needs no installed skill.
fn skill_checks(cfg: &RunConfig) -> Vec<Check> {
    let Some(homes) = crate::agent_skills::Homes::from_env() else {
        return Vec::new();
    };
    let missing: Vec<String> = cfg
        .agents_in_use()
        .into_iter()
        .filter(|agent| {
            crate::agent_skills::missing(agent, &cfg.repo, &homes)
                .contains(&crate::agent_skills::JUNJI)
        })
        .collect();
    if missing.is_empty() {
        vec![Check::ok(
            "skills",
            "run `koi doctor` for installed skill versions",
        )]
    } else {
        vec![Check::warn(
            "skills",
            format!(
                "junji skill not found for {} — run `koi setup`; `koi doctor` shows every agent",
                missing.join(", ")
            ),
        )]
    }
}

/// Which Linux `yokai` the next sandbox launch copies into the VM (ADR-0064). No network.
fn linux_yokai_check(resolver: &crate::linux_artifact::Resolver) -> Check {
    use crate::linux_artifact::{asset_url, musl_target, Source, OVERRIDE_ENV};
    match resolver.local() {
        Ok(Some(Source::Override(p))) => {
            Check::ok("linux yokai", format!("{} ({OVERRIDE_ENV})", p.display()))
        }
        Ok(Some(source)) => Check::ok("linux yokai", source.path().display().to_string()),
        Ok(None) => match musl_target(&resolver.arch) {
            Ok(target) => Check::ok(
                "linux yokai",
                format!(
                    "downloaded on first sandbox launch from {} (sha256-verified){}",
                    asset_url(&resolver.version, target),
                    if resolver.local_build_path().is_file() {
                        format!(
                            "; falls back to local build {}",
                            resolver.local_build_path().display()
                        )
                    } else {
                        String::new()
                    }
                ),
            ),
            Err(e) => Check::warn("linux yokai", e.to_string()),
        },
        Err(e) => Check::fail("linux yokai", e.to_string()),
    }
}

/// In-VM probes for `yokai doctor --probe` (ADR-0027).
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
                format!("sandbox `{name}` not created yet — run `yokai` once to create from the configured sandbox image"),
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

    for agent in cfg.agents_in_use() {
        let probe = match agent.as_str() {
            "claude" => "command -v claude-agent-acp",
            "codex" => "command -v codex-acp",
            "cursor" => "command -v cursor-agent",
            "opencode" => "command -v opencode",
            other => {
                checks.push(Check::warn(
                    format!("agent adapter ({other})"),
                    format!("no in-VM probe for agent `{other}`"),
                ));
                continue;
            }
        };
        match crate::sandbox::exec_bash_capture(backend, &name, probe) {
            Ok(_) => checks.push(Check::ok(
                format!("agent adapter ({agent})"),
                format!("{agent} reachable in-VM (image must include it — ADR-0027 / ADR-0038)"),
            )),
            Err(e) => checks.push(Check::fail(
                format!("agent adapter ({agent})"),
                format!(
                    "{e} — bake `{agent}` into your sandbox image or install via .koi/sandbox-setup.sh"
                ),
            )),
        }
    }
    checks
}

/// Structural auth hint — what we can say without spending a turn. One summary
/// covering every distinct agent in use (ADR-0038).
pub fn auth_hint(cfg: &RunConfig) -> Check {
    let agents = cfg.agents_in_use();
    if agents.len() == 1 {
        return auth_hint_for(&agents[0]);
    }
    let mut details = Vec::new();
    let mut worst = Level::Ok;
    for a in &agents {
        let c = auth_hint_for(a);
        if c.level == Level::Fail {
            worst = Level::Fail;
        } else if c.level == Level::Warn && worst != Level::Fail {
            worst = Level::Warn;
        }
        details.push(format!("{a}: {}", c.detail));
    }
    Check::at(
        worst,
        "auth",
        format!("multi-agent — {}", details.join(" · ")),
    )
}

/// How a user logs in to `agent` with the agent's own CLI — what yokai says when
/// a run stops on a login error and the agent advertises no login method
/// (Claude's adapter advertises none). Tori and yokai never log in themselves.
pub fn login_hint(agent: &str) -> String {
    match agent {
        "claude" => "run `claude auth login` (or set ANTHROPIC_API_KEY)".into(),
        "cursor" => "run `cursor-agent login`".into(),
        "codex" => "run `codex login` (or set CODEX_API_KEY / OPENAI_API_KEY)".into(),
        "opencode" => "run `opencode auth login` (or `opencode`, then `/connect`)".into(),
        "antigravity" | "antigravity-acp" => {
            "sign in to Google Antigravity with one of the login methods `yokai doctor` lists"
                .into()
        }
        other => format!("log in with `{other}`'s own CLI"),
    }
}

fn env_nonempty(key: &str) -> bool {
    std::env::var(key)
        .map(|value| !value.is_empty())
        .unwrap_or(false)
}

fn auth_hint_for(agent: &str) -> Check {
    match agent {
        "claude" if env_nonempty("ANTHROPIC_API_KEY") => Check::ok(
            "auth",
            "ANTHROPIC_API_KEY set (the Claude adapter will use it)",
        ),
        "claude" => Check::warn(
            "auth",
            "no ANTHROPIC_API_KEY — log in with `claude auth login`. Confirm end-to-end with `yokai doctor --probe`",
        ),
        "opencode" => Check::warn(
            "auth",
            "configure an OpenCode provider with `opencode` then `/connect`. Confirm end-to-end with `yokai doctor --probe`",
        ),
        "codex" if env_nonempty("CODEX_API_KEY") || env_nonempty("OPENAI_API_KEY") => Check::ok(
            "auth",
            "CODEX_API_KEY or OPENAI_API_KEY set (the Codex adapter will use it)",
        ),
        "codex" => Check::warn(
            "auth",
            "no CODEX_API_KEY / OPENAI_API_KEY — log in with Codex ChatGPT or set an API key. Confirm end-to-end with `yokai doctor --probe`",
        ),
        agent => Check::warn(
            "auth",
            format!(
                "the connector reuses {agent}'s own login. Confirm end-to-end with `yokai doctor --probe`"
            ),
        ),
    }
}

/// What to do about a startup failure of `agent`, by its typed kind — so a
/// missing adapter, a crash at startup, a protocol mismatch and a timeout each
/// read differently in doctor, preflight and the tier walk.
pub fn startup_advice(agent: &str, kind: Option<tori::TurnErrorKind>) -> String {
    use tori::TurnErrorKind as K;
    match kind {
        Some(K::AgentNotFound) => format!(
            "not installed — run `{}` (or put the agent's own ACP binary on PATH)",
            koi_shared::acp_agents::install_command(agent)
        ),
        Some(K::StartFailed) => {
            format!("adapter failed to start — check that `{agent}`'s adapter runs on its own")
        }
        Some(K::ExitedDuringStartup) => format!(
            "adapter exited during startup — run `{agent}`'s CLI once by hand; a missing login or a broken install usually shows there"
        ),
        Some(K::UnsupportedProtocolVersion) => format!(
            "unsupported ACP protocol version — update `{agent}`'s adapter (yokai speaks ACP v1)"
        ),
        Some(K::Timeout) => {
            format!("timed out starting — `{agent}`'s adapter did not answer in time; retry, or check its network and install")
        }
        Some(K::AuthRequired) => format!("needs a login — {}", login_hint(agent)),
        _ => "could not run".into(),
    }
}

/// `initialize`-only handshake with every distinct agent in use: protocol,
/// agent version, login methods — no session, no prompt, nothing charged.
/// A failure names its typed cause ([`startup_advice`]). `acp_log` records the
/// handshakes' traffic when `--acp-log` is on (ADR-0072).
pub async fn handshake_check(cfg: &RunConfig, acp_log: Option<&tori::AcpLog>) -> Check {
    let mut details = Vec::new();
    let mut worst = Level::Ok;
    let resolver = crate::agent_launch::shared();
    for agent in cfg.agents_in_use() {
        match tori::preflight::handshake(resolver.as_ref(), &agent, acp_log).await {
            Ok(h) => {
                let version = match (&h.agent_name, &h.agent_version) {
                    (Some(n), Some(v)) => format!(" · {n} {v}"),
                    (None, Some(v)) => format!(" · {v}"),
                    (Some(n), None) => format!(" · {n}"),
                    (None, None) => String::new(),
                };
                let login = if h.auth_methods.is_empty() {
                    format!("login: none advertised ({})", login_hint(&agent))
                } else {
                    format!(
                        "login: {}",
                        crate::turn_policy::describe_methods(&h.auth_methods)
                    )
                };
                details.push(format!(
                    "{agent}: ACP v{}{version} · {login}",
                    h.protocol_version
                ));
            }
            Err(e) => {
                worst = Level::Fail;
                let kind = e.downcast_ref::<tori::ToriError>().map(|t| t.kind);
                details.push(format!(
                    "{agent}: {} ({})",
                    startup_advice(&agent, kind),
                    tori::redact(&e.to_string())
                ));
            }
        }
    }
    Check::at(worst, "agent handshake", details.join(" · "))
}

/// Live auth round-trip for every distinct agent in use (ADR-0038). Fail closed if
/// any agent fails. A login error shows the agent's login methods and how to log
/// in; a startup failure names its typed cause. `acp_log` records the probe
/// turns' traffic when `--acp-log` is on (ADR-0072).
pub async fn auth_probe(cfg: &RunConfig, acp_log: Option<&tori::AcpLog>) -> Check {
    let agents = cfg.agents_in_use();
    let mut details = Vec::new();
    let mut all_ok = true;
    for agent in &agents {
        let p =
            tori::preflight::auth_probe(crate::agent_launch::shared(), agent, &cfg.repo, acp_log)
                .await;
        details.push(describe_probe(agent, &p));
        all_ok &= p.responded;
    }
    if all_ok {
        Check::ok("auth probe", details.join(" · "))
    } else {
        Check::fail("auth probe", details.join(" · "))
    }
}

/// One agent's auth-probe outcome, by typed cause.
fn describe_probe(agent: &str, p: &tori::preflight::AuthProbe) -> String {
    use tori::TurnErrorKind as K;
    if p.responded {
        let cost = p
            .cost_usd
            .map(|c| format!(" (~${c:.4})"))
            .unwrap_or_default();
        return format!("{agent}: ok{cost}");
    }
    match p.error_kind {
        Some(K::AuthRequired) => {
            let methods = if p.auth_methods.is_empty() {
                String::new()
            } else {
                format!(
                    " (login methods: {})",
                    crate::turn_policy::describe_methods(&p.auth_methods)
                )
            };
            format!("{agent}: needs a login{methods} — {}", login_hint(agent))
        }
        Some(
            kind @ (K::AgentNotFound
            | K::StartFailed
            | K::ExitedDuringStartup
            | K::UnsupportedProtocolVersion
            | K::Timeout),
        ) => format!("{agent}: {}", startup_advice(agent, Some(kind))),
        _ if p.stop_reason == Some(tori::StopReason::Refusal) => {
            format!(
                "{agent}: answered with a refusal — the agent works, but declined the probe prompt"
            )
        }
        _ if p.agent_error => format!(
            "{agent}: ran but reported an error — {}; configure credentials ({}), then retry",
            p.error.as_deref().unwrap_or("no detail"),
            login_hint(agent)
        ),
        _ => format!(
            "{agent}: could not run — {}",
            p.error.as_deref().unwrap_or("no detail")
        ),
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

#[cfg(test)]
mod tests {
    use super::*;
    use tori::preflight::AuthProbe;
    use tori::TurnErrorKind as K;

    fn failed(kind: Option<K>, agent_error: bool) -> AuthProbe {
        AuthProbe {
            responded: false,
            agent_error,
            cost_usd: None,
            error: Some("boom".into()),
            error_kind: kind,
            stop_reason: None,
            auth_methods: Vec::new(),
        }
    }

    #[test]
    fn each_startup_failure_reads_differently() {
        let kinds = [
            K::AgentNotFound,
            K::StartFailed,
            K::ExitedDuringStartup,
            K::UnsupportedProtocolVersion,
            K::Timeout,
            K::AuthRequired,
        ];
        let texts: Vec<String> = kinds
            .iter()
            .map(|k| startup_advice("cursor", Some(*k)))
            .collect();
        for (i, a) in texts.iter().enumerate() {
            for b in &texts[i + 1..] {
                assert_ne!(a, b);
            }
        }
        assert!(texts[0].contains("not installed"));
        assert!(texts[3].contains("ACP v1"));
        assert!(texts[5].contains("cursor-agent login"));
    }

    #[test]
    fn the_auth_probe_names_the_login_and_its_methods() {
        let mut p = failed(Some(K::AuthRequired), true);
        p.auth_methods = vec![tori::AuthMethodInfo {
            id: "cursor_login".into(),
            name: "Cursor login".into(),
            description: None,
            kind: tori::AuthMethodKind::Agent,
        }];
        let text = describe_probe("cursor", &p);
        assert!(text.contains("needs a login"), "{text}");
        assert!(text.contains("Cursor login (cursor_login)"), "{text}");
        assert!(text.contains("cursor-agent login"), "{text}");
        let text = describe_probe("cursor", &failed(Some(K::AgentNotFound), false));
        assert!(text.contains("not installed"), "{text}");
        let text = describe_probe("codex", &failed(None, true));
        assert!(
            text.contains("boom") && text.contains("codex login"),
            "{text}"
        );
    }
}
