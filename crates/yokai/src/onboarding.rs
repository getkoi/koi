//! Interactive preparation before the supervisor. Never called by headless or sandbox re-entry.

use anyhow::{bail, Context, Result};
use std::path::Path;
use yokai::{config::RunConfig, gate_review, preflight};

pub(crate) fn require_prepared(working_folder: &Path) -> Result<()> {
    for name in ["CONTEXT.md", "METHOD.md"] {
        let text = std::fs::read_to_string(working_folder.join(name))
            .with_context(|| format!("missing or unreadable {name} — prepare the project with /junji begin → plan → refine first"))?;
        if text.trim().is_empty() {
            bail!("{name} is empty — prepare the project with Junji first");
        }
        if name == "CONTEXT.md" {
            gate_review::verification_bar(&text)?;
        }
    }
    let path = yokai::board::progress_path(working_folder);
    let phases = yokai::backlog::parse(&path)?;
    if phases.is_empty() {
        bail!(
            "{} has no phases — use /junji plan and /junji refine first",
            path.display()
        );
    }
    yokai::backlog::first_runnable(&phases)?;
    Ok(())
}

/// Run readiness in the same environment that will execute the phases.
pub(crate) async fn check_readiness(cfg: &RunConfig) -> Result<()> {
    let fails = preflight::fail_fast(cfg).await;
    if !fails.is_empty() {
        for check in fails {
            eprintln!("✗ {}: {}", check.label, check.detail);
        }
        bail!("setup saved; readiness checks failed — fix the reported issues before running");
    }
    let gate = yokai::sensors::run(&cfg.repo, &cfg.sensors_dir(), cfg.sensor_timeout).await?;
    println!("{}", gate.output_tail);
    if !gate.passed {
        bail!("verification check failed; sensors were kept intact. Fix the failure and run yokai again");
    }
    Ok(())
}

pub(crate) async fn doctor(
    cfg: &RunConfig,
    probe: bool,
    acp_log: Option<&tori::AcpLog>,
) -> Result<()> {
    let mut checks = preflight::structural(cfg).await;
    checks.push(preflight::auth_hint(cfg));
    // initialize only: login methods and typed startup errors, nothing charged.
    checks.push(preflight::handshake_check(cfg, acp_log).await);
    for warning in yokai::config::removed_settings_warnings(&cfg.working_folder) {
        checks.push(preflight::Check {
            label: "settings".into(),
            level: preflight::Level::Warn,
            detail: warning.into(),
        });
    }
    if probe {
        checks.push(preflight::auth_probe(cfg, acp_log).await);
        checks.extend(preflight::sandbox_probe(cfg).await);
    }
    for check in &checks {
        let mark = match check.level {
            preflight::Level::Ok => "✓",
            preflight::Level::Warn => "⚠",
            preflight::Level::Fail => "✗",
        };
        println!("{mark} {}: {}", check.label, check.detail);
    }
    println!("! {}", yokai::config::AUTONOMY_NOTICE);
    if checks.iter().any(|c| c.level == preflight::Level::Fail) {
        bail!("not ready — fix the reported issues; run `yokai setup` in a terminal");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_goals_and_unpopulated_backlogs_are_not_prepared_projects() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("METHOD.md"), "Human gates remain binding").unwrap();
        std::fs::write(
            dir.path().join("CONTEXT.md"),
            "## Verification bar\nbash check.sh\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("BACKLOG.md"), "Build my app\n").unwrap();
        assert!(require_prepared(dir.path()).is_err());
        std::fs::write(
            dir.path().join("BACKLOG.md"),
            "### [gated] [todo] P0 - Human decision\n",
        )
        .unwrap();
        require_prepared(dir.path()).unwrap();
    }
}
