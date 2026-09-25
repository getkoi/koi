//! Interactive preparation before the supervisor. Never called by headless or sandbox re-entry.

use anyhow::{bail, Context, Result};
use std::io::Write;
use std::path::Path;
use tori::{AgentConnector, PermissionMode, ProgressEvent, TurnRequest};
use yokai::{config::RunConfig, gate_review, preflight};

pub(crate) fn confirm(question: &str) -> Result<bool> {
    print!("{question} [y/N] ");
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    Ok(matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}

pub(crate) fn require_prepared(working_folder: &Path) -> Result<()> {
    for name in ["CONTEXT.md", "METHOD.md", "BACKLOG.md"] {
        let text = std::fs::read_to_string(working_folder.join(name))
            .with_context(|| format!("missing or unreadable {name} — prepare the project with /junji begin → plan → refine first"))?;
        if text.trim().is_empty() {
            bail!("{name} is empty — prepare the project with Junji first");
        }
        if name == "CONTEXT.md" {
            gate_review::verification_bar(&text)?;
        }
        if name == "BACKLOG.md" {
            let phases = yokai::backlog::parse_str(&text);
            if phases.is_empty() {
                bail!("BACKLOG.md has no phases — use /junji plan and /junji refine first");
            }
            yokai::backlog::first_runnable(&phases)?;
        }
    }
    Ok(())
}

pub(crate) async fn configure(repo: &Path, working_folder: &Path) -> Result<bool> {
    // These are durable defaults. Effort overrides are deliberately not folded into them.
    if !crate::init::run(crate::init::InitOptions {
        repo: repo.into(),
        working_folder: working_folder.into(),
        yes: false,
        agent: None,
        model: None,
        effort: None,
        permission: None,
        max_iters: None,
    })
    .await?
    {
        return Ok(false);
    }
    crate::setup::run(crate::setup::SetupOptions {
        project_home: yokai::project_home_of(working_folder),
        repo: repo.into(),
        yes: false,
        sandbox: None,
        backend: None,
        image: None,
        agents: Vec::new(),
    })
    .await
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

/// Shared read-only connector entry for bundled sensor and assessment policies.
pub(crate) async fn propose<T: serde::de::DeserializeOwned>(
    cfg: &RunConfig,
    connector: &dyn AgentConnector,
    prompt: String,
) -> Result<T> {
    let candidate = cfg
        .preferred_candidate(yokai::config::RoleKind::Plan, yokai::ModelTier::Medium)
        .context("no configured candidate for preparation")?;
    let (tx, mut rx) = tori::progress_channel();
    let reader = tokio::spawn(async move {
        let mut text = String::new();
        while let Some(event) = rx.recv().await {
            match event {
                ProgressEvent::AgentText(chunk) => text.push_str(&chunk),
                ProgressEvent::TurnRestarted => text.clear(),
                ProgressEvent::ToolCall { name, .. } => println!("  reading: {name}"),
                _ => {}
            }
        }
        text
    });
    let mut options = cfg.session_options.clone();
    if let Some(speed) = &candidate.speed {
        options.insert("fast".into(), speed.clone());
    }
    let result = connector
        .run_turn(
            TurnRequest {
                continuation_prompt: None,
                repo: cfg.repo.clone(),
                agent: candidate.agent.clone(),
                model: candidate.model.clone(),
                effort: candidate.effort.clone(),
                session_options: options,
                timeout: cfg.agent_timeout,
                prompt,
                permission: PermissionMode::ApproveReads,
                live_session_path: None,
                resume_session_id: None,
            },
            tx,
        )
        .await;
    let output = reader.await?;
    let result = result?;
    if result.is_error {
        bail!("preparation failed: {}", result.error.unwrap_or_default());
    }
    let text = output.trim();
    let json = text
        .strip_prefix("```json")
        .or_else(|| text.strip_prefix("```"))
        .map(|text| text.trim().strip_suffix("```").unwrap_or(text).trim())
        .unwrap_or(text);
    serde_json::from_str(json)
        .context("agent must return the requested JSON proposal; no preparation was saved")
}

pub(crate) async fn doctor(cfg: &RunConfig, probe: bool) -> Result<()> {
    let mut checks = preflight::structural(cfg).await;
    checks.push(preflight::auth_hint(cfg));
    if probe {
        checks.push(preflight::auth_probe(cfg).await);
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
    if checks.iter().any(|c| c.level == preflight::Level::Fail) {
        bail!("not ready — fix the reported issues; run interactive `yokai` for setup");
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
