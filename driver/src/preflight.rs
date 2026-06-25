//! Environment preflight for the `doctor` subcommand. Checks the things a run
//! needs *before* spending a single agent turn: the external tools (node, acpx,
//! git), that the repo is a git repo, that the working folder has its files, and
//! that the gate exists. Auth is the one thing that can't be proven structurally
//! — `--probe` does a tiny live round-trip through the connector to confirm it.
//!
//! `doctor` exists because the first thing that bites a new user is "acpx not
//! installed / agent not logged in" — both invisible until the first phase fails.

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

    // node — acpx's per-agent adapters run on Node.
    match probe_version("node", &["--version"]).await {
        Some(v) => checks.push(Check::ok("node", v)),
        None => checks.push(Check::fail(
            "node",
            "not found — install Node.js 18+ (acpx's agent adapters run on it)",
        )),
    }

    // acpx — global is best; npx can run it but re-resolves each phase.
    if let Some(v) = probe_version("acpx", &["--version"]).await {
        checks.push(Check::ok("acpx", v));
    } else if probe_version("npx", &["--version"]).await.is_some() {
        checks.push(Check::warn(
            "acpx",
            "not on PATH — install once with `npm i -g acpx` (npx could run it, but re-resolves every phase)",
        ));
    } else {
        checks.push(Check::fail(
            "acpx",
            "not found, and no npx either — install Node, then `npm i -g acpx`",
        ));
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
                "{} is not a git repo — `git init` it or pass --repo",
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
                "{} not found — scaffold it with the junji skill (`/junji bootstrap`)",
                cfg.working_folder.display()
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

    checks
}

/// Structural auth hint — what we can say without spending a turn.
pub fn auth_hint(cfg: &RunConfig) -> Check {
    if std::env::var("ANTHROPIC_API_KEY")
        .map(|v| !v.is_empty())
        .unwrap_or(false)
    {
        Check::ok(
            "auth",
            "ANTHROPIC_API_KEY set (acpx's claude adapter will use it)",
        )
    } else {
        Check::warn(
            "auth",
            format!(
                "no ANTHROPIC_API_KEY — acpx reuses {}'s own login (e.g. `claude auth login`). Confirm end-to-end with `doctor --probe`",
                cfg.agent
            ),
        )
    }
}

/// Live auth round-trip: one tiny capped phase through the real connector. Costs
/// a fraction of a cent. The only honest way to prove auth, since credentials
/// live inside the agent's adapter, not anywhere we can read.
pub async fn auth_probe(cfg: &RunConfig) -> Check {
    use crate::connector::{AcpxConnector, AgentConnector, PermissionMode, PhaseRequest};
    use tokio::sync::mpsc::unbounded_channel;

    let connector = AcpxConnector {
        program: "acpx".to_string(),
        max_turns: Some(2),
    };
    let (tx, _rx) = unbounded_channel();
    let req = PhaseRequest {
        repo: cfg.repo.clone(),
        agent: cfg.agent.clone(),
        prompt: "Reply with the single word READY and do nothing else.".to_string(),
        // A probe only reads/replies; approving all keeps it from stalling.
        permission: PermissionMode::ApproveAll,
    };
    match connector.run_phase(req, tx).await {
        Ok(s) if !s.is_error => {
            let cost = s.cost_usd.map(|c| format!(" (~${c:.4})")).unwrap_or_default();
            Check::ok("auth probe", format!("{} responded{cost}", cfg.agent))
        }
        Ok(_) => Check::fail(
            "auth probe",
            format!(
                "acpx ran but {} reported an error — log in (`claude auth login`) or set ANTHROPIC_API_KEY",
                cfg.agent
            ),
        ),
        Err(e) => Check::fail("auth probe", format!("could not run acpx: {e}")),
    }
}
