//! Interactive preparation before the supervisor. Never called by headless or sandbox re-entry.

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposal {
    rationale: String,
    scripts: BTreeMap<String, String>,
}

fn parse_proposal(text: &str) -> Result<Proposal> {
    let text = text.trim();
    let json = if let Some(fenced) = text
        .strip_prefix("```json")
        .or_else(|| text.strip_prefix("```"))
    {
        fenced.trim().strip_suffix("```").unwrap_or(fenced).trim()
    } else {
        text
    };
    serde_json::from_str(json)
        .context("agent must return a JSON gate proposal; no sensors were changed")
}

/// Read-only agent turn: propose exact scripts, then let the human approve before any writes.
pub(crate) async fn prepare_gate(cfg: &RunConfig, connector: &dyn AgentConnector) -> Result<bool> {
    prepare_gate_with_confirmation(cfg, connector, confirm).await
}

async fn prepare_gate_with_confirmation(
    cfg: &RunConfig,
    connector: &dyn AgentConnector,
    mut confirm: impl FnMut(&str) -> Result<bool>,
) -> Result<bool> {
    if !confirm("Ask the configured agent to propose checks from CONTEXT and existing project checks? This uses an agent turn.")? { return Ok(false); }
    let context = std::fs::read_to_string(cfg.context_path())?;
    let bar = gate_review::verification_bar(&context)?;
    let existing = yokai::sensors::discover(&cfg.sensors_dir())?;
    let mut scripts = BTreeMap::new();
    for script in existing {
        scripts.insert(
            format!("{}.sh", script.name),
            std::fs::read_to_string(script.path)?,
        );
    }
    let original_scripts = scripts.clone();
    let candidate = cfg
        .preferred_candidate(yokai::config::RoleKind::Plan, yokai::ModelTier::Medium)
        .context("no configured candidate for gate preparation")?;
    let prompt = format!(
        "Prepare a verification gate proposal, not implementation work. Read {} and {} and project checks in {}. \
         Respect standing directives and human gates. Do not change files, execute gated actions, run tests, or commit. \
         Read the Verification bar below and inspect real project tools/configuration. Reuse existing sensors where appropriate. \
         Each script must check one concern, run from the repository root with bash, and fail on check failure. \
         Do not weaken failing checks or invent always-pass checks. Existing sensors cannot be deleted by this proposal. \
         Return ONLY JSON: {{\"rationale\":\"explain coverage and any existing failing checks\",\"scripts\":{{\"10-test.sh\":\"#!/usr/bin/env bash\\nset -euo pipefail\\n...\\n\"}}}}. \
         Scripts are direct children of {}. Human review happens before writing or executing them.\n\nVerification bar:\n{}\n\nExisting sensors:\n{}",
        cfg.context_path().display(), cfg.method_path().display(), cfg.repo.display(), cfg.sensors_dir().display(), bar, serde_json::to_string(&scripts)?
    );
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
        bail!(
            "gate preparation failed: {}",
            result.error.unwrap_or_default()
        );
    }
    let proposal = parse_proposal(&output)?;
    println!("\nProposed verification gate:\n{}", proposal.rationale);
    // Keep omitted existing checks. An agent proposal cannot remove a failing check.
    scripts.extend(proposal.scripts);
    let review = gate_review::Review {
        verification_bar: bar,
        scripts,
    };
    gate_review::validate(&review).await?;
    println!("\n{}", review.verification_bar);
    for (name, content) in &review.scripts {
        println!("\n── {name} ──\n{content}");
    }
    if !confirm("Approve these exact scripts as the executable verification bar? (This does not approve gated phases.)")? { return Ok(false); }
    // A user or another process may have edited CONTEXT during the agent turn.
    if gate_review::verification_bar(&std::fs::read_to_string(cfg.context_path())?)?
        != review.verification_bar
    {
        bail!("Verification bar changed during preparation; review again");
    }
    let mut current_scripts = BTreeMap::new();
    for script in yokai::sensors::discover(&cfg.sensors_dir())? {
        current_scripts.insert(
            format!("{}.sh", script.name),
            std::fs::read_to_string(script.path)?,
        );
    }
    if current_scripts != original_scripts {
        bail!("Sensor scripts changed during preparation; review again");
    }
    // Validate all replacement destinations before the first write.
    for (name, content) in &review.scripts {
        let path = cfg.sensors_dir().join(name);
        if original_scripts.get(name).is_some_and(|old| old != content) {
            if std::fs::symlink_metadata(&path)?.file_type().is_symlink() {
                bail!(
                    "{} is a symlink; reconcile its target explicitly before review",
                    path.display()
                );
            }
            if path.with_extension("sh.before-review").try_exists()? {
                bail!(
                    "preserve existing backup {} before reviewing another replacement",
                    path.with_extension("sh.before-review").display()
                );
            }
        }
    }
    std::fs::create_dir_all(cfg.sensors_dir())?;
    for (name, content) in &review.scripts {
        let path = cfg.sensors_dir().join(name);
        if original_scripts.get(name).is_some_and(|old| old == content) {
            continue;
        }
        if let Some(original) = original_scripts.get(name) {
            if original != content {
                let backup = path.with_extension("sh.before-review");
                // Never overwrite an earlier recovery copy.
                let mut file = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&backup)
                    .with_context(|| {
                        format!(
                            "preserve existing backup {} before reviewing another replacement",
                            backup.display()
                        )
                    })?;
                file.write_all(original.as_bytes())?;
            }
        }
        let mut temp = tempfile::NamedTempFile::new_in(cfg.sensors_dir())?;
        temp.write_all(content.as_bytes())?;
        temp.as_file().sync_all()?;
        temp.persist(&path)?;
    }
    gate_review::record(cfg, &review)?;
    println!("✓ gate review saved; failing checks will remain visible");
    Ok(true)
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

    struct Proposer;
    #[async_trait::async_trait]
    impl AgentConnector for Proposer {
        async fn run_turn(
            &self,
            req: TurnRequest,
            tx: tokio::sync::mpsc::Sender<ProgressEvent>,
        ) -> Result<tori::TurnSummary> {
            assert!(matches!(req.permission, PermissionMode::ApproveReads));
            assert!(req.prompt.contains("standing directives and human gates"));
            tx.send(ProgressEvent::AgentText(
                r#"{"rationale":"Reuse the project check", "scripts":{"10-test.sh":"exit 1\n"}}"#
                    .into(),
            ))
            .await?;
            Ok(tori::TurnSummary::default())
        }
        fn for_parallel(&self) -> Box<dyn AgentConnector> {
            Box::new(Self)
        }
    }

    fn fixture() -> (tempfile::TempDir, RunConfig) {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = RunConfig::for_tests("claude");
        cfg.repo = dir.path().into();
        cfg.working_folder = dir.path().join(".koi/run");
        std::fs::create_dir_all(&cfg.working_folder).unwrap();
        std::fs::write(cfg.context_path(), "## Verification bar\nbash check.sh\n").unwrap();
        std::fs::write(cfg.method_path(), "Human gates remain binding\n").unwrap();
        (dir, cfg)
    }

    #[tokio::test]
    async fn rejected_proposal_does_not_author_sensors_or_review() {
        let (_dir, cfg) = fixture();
        let mut questions = 0;
        let result = prepare_gate_with_confirmation(&cfg, &Proposer, |_| {
            questions += 1;
            Ok(questions == 1)
        })
        .await
        .unwrap();
        assert!(!result);
        assert!(!cfg.sensors_dir().exists());
        assert!(!gate_review::path(&cfg).exists());
    }

    #[tokio::test]
    async fn approved_failing_check_is_recorded_and_never_weakened() {
        let (_dir, cfg) = fixture();
        assert!(
            prepare_gate_with_confirmation(&cfg, &Proposer, |_| Ok(true))
                .await
                .unwrap()
        );
        gate_review::check(&cfg).unwrap();
        assert!(
            !yokai::sensors::run(&cfg.repo, &cfg.sensors_dir(), None)
                .await
                .unwrap()
                .passed
        );
        assert_eq!(
            std::fs::read_to_string(cfg.sensors_dir().join("10-test.sh")).unwrap(),
            "exit 1\n"
        );
    }

    #[test]
    fn raw_goals_and_unpopulated_backlogs_are_not_prepared_projects() {
        let (_dir, cfg) = fixture();
        std::fs::write(cfg.backlog_path(), "Build my app\n").unwrap();
        assert!(require_prepared(&cfg.working_folder).is_err());
        std::fs::write(
            cfg.backlog_path(),
            "### [gated] [todo] P0 - Human decision\n",
        )
        .unwrap();
        require_prepared(&cfg.working_folder).unwrap();
    }
}
