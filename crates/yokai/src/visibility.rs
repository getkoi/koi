//! Host-owned optional publication. Network failures never change execution verdicts.

use crate::{
    board,
    config::{RoleKind, RunConfig},
    domain::ModelTier,
    supervisor::StepResult,
};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::{fs::OpenOptions, io::Write};

pub fn enabled(cfg: &RunConfig) -> bool {
    cfg.project_home().join("adapters/jira.json").is_file()
}

pub struct Publisher(tokio::task::JoinHandle<()>);
impl Drop for Publisher {
    fn drop(&mut self) {
        self.0.abort();
    }
}

fn publisher_settings(cfg: &RunConfig) -> koi_board::visibility::agent::Settings {
    let mut settings = koi_board::visibility::agent::Settings {
        agent: cfg.agent.clone(),
        model: cfg.model.clone(),
        effort: cfg.effort.clone(),
        session_options: cfg.session_options.clone(),
        ..Default::default()
    };
    if let Some(candidate) = cfg.preferred_candidate(RoleKind::Plan, ModelTier::Medium) {
        settings.agent.clone_from(&candidate.agent);
        settings.model.clone_from(&candidate.model);
        settings.effort.clone_from(&candidate.effort);
        settings.session_options.clone_from(&cfg.session_options);
        if let Some(speed) = &candidate.speed {
            settings
                .session_options
                .insert("fast".into(), speed.to_string());
        }
    }
    if let Some(timeout) = cfg.agent_timeout {
        settings.timeout_secs = timeout.as_secs().clamp(1, 1800);
    }
    settings
}

/// Revoke the active turn and wait for its local lease to be released before a final flush.
pub async fn stop(publisher: Option<Publisher>) {
    if let Some(mut publisher) = publisher {
        publisher.0.abort();
        let _ = (&mut publisher.0).await;
    }
}

/// Run the shared publishing agent on the host, never inside coding sessions.
pub fn start(cfg: &RunConfig) -> Result<Option<Publisher>> {
    if !enabled(cfg) || crate::sandbox::is_inner() {
        return Ok(None);
    }
    let log = cfg.project_home().join("visibility/publisher.log");
    std::fs::create_dir_all(log.parent().context("publisher log parent")?)?;
    let mut out = OpenOptions::new().append(true).create(true).open(log)?;
    let wf = cfg.working_folder.clone();
    let settings = publisher_settings(cfg);
    Ok(Some(Publisher(tokio::spawn(async move {
        loop {
            match koi_board::visibility::commands::run_once_with_settings(
                &wf,
                false,
                Some(&settings),
            )
            .await
            {
                Ok(state) => {
                    let _ = writeln!(out, "Jira sync: {} bindings", state.bindings.len());
                }
                Err(e) => {
                    let _ = writeln!(out, "Jira sync pending: {e:#}");
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(15)).await;
        }
    }))))
}

pub async fn flush(cfg: &RunConfig) {
    if !enabled(cfg) || crate::sandbox::is_inner() {
        return;
    }
    let settings = publisher_settings(cfg);
    match tokio::time::timeout(
        std::time::Duration::from_secs(settings.timeout_secs.saturating_mul(2)),
        koi_board::visibility::commands::run_once_with_settings(
            &cfg.working_folder,
            true,
            Some(&settings),
        ),
    )
    .await
    {
        Ok(Ok(_)) => {}
        Ok(Err(e)) => eprintln!("Jira sync pending: {e:#}"),
        Err(_) => {
            eprintln!("Jira sync pending; final attempt timed out (use yokai visibility sync)")
        }
    }
}

pub fn invalidate(cfg: &RunConfig, phase: &str) -> Result<()> {
    let b = board::read(&cfg.board_path())?;
    let card = b
        .active()?
        .cards
        .iter()
        .find(|c| c.phase_id == phase)
        .context("unknown card")?;
    match std::fs::remove_file(koi_board::visibility::proof_path(
        &cfg.project_home(),
        &b.project_id,
        &card.id,
    )) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

pub async fn record(cfg: &RunConfig, result: &StepResult) -> Result<()> {
    if let StepResult::Advanced(id) = result {
        let record = crate::ledger::read(&cfg.ledger_path())
            .into_iter()
            .rev()
            .find(|record| record.phase == *id)
            .context("verified phase has no audit record")?;
        if !record.advanced || !record.commit_made || !record.gate_passed {
            bail!("phase audit does not establish verified completion");
        }
        let commit = record
            .head_after
            .context("phase audit has no verified commit")?;
        let board_path = cfg.board_path();
        let relative = board_path.strip_prefix(&cfg.repo)?;
        let output = tokio::process::Command::new("git")
            .args(["show", &format!("{commit}:{}", relative.display())])
            .current_dir(&cfg.repo)
            .output()
            .await?;
        if !output.status.success() {
            bail!("verified commit does not contain the board");
        }
        let committed: board::Board = serde_json::from_slice(&output.stdout)?;
        committed.validate()?;
        if !committed
            .active()?
            .cards
            .iter()
            .any(|card| card.phase_id == *id && card.status == crate::domain::PhaseStatus::Done)
        {
            bail!("verified completion claim is not committed on the board");
        }
        koi_board::visibility::record_proof(&cfg.project_home(), &committed, id, &commit)?;
    } else if let StepResult::Halt(reason) | StepResult::Interrupted(reason) = result {
        let dir = cfg.project_home().join("visibility");
        std::fs::create_dir_all(&dir)?;
        let b = board::read(&cfg.board_path())?;
        let card = b
            .active()?
            .cards
            .iter()
            .find(|c| c.status.is_inflight())
            .or_else(|| {
                b.active()
                    .ok()?
                    .cards
                    .iter()
                    .find(|c| c.status == crate::domain::PhaseStatus::Todo)
            });
        let event = json!({"effort":b.active_effort,"card":card.map(|c| c.id.as_str()),"reason":reason,"revision":b.revision});
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("halts.jsonl"))?;
        writeln!(file, "{event}")?;
    }
    Ok(())
}

pub fn status(cfg: &RunConfig) -> String {
    if !enabled(cfg) {
        return "Jira: off".into();
    }
    let path = cfg.project_home().join("visibility/jira-state.json");
    match std::fs::read(path)
        .ok()
        .and_then(|data| serde_json::from_slice::<Value>(&data).ok())
    {
        Some(v) => {
            let ops = v["operations"].as_object();
            let pending = ops.map_or(0, |o| {
                o.values().filter(|v| v["status"] == "pending").count()
            });
            let review = v["creation"].as_object().map_or(0, |c| c.len())
                + ops.map_or(0, |o| {
                    o.values().filter(|v| v["status"] == "review").count()
                });
            format!("Jira: {pending} pending, {review} need review")
        }
        None => "Jira: awaiting sync — see visibility/publisher.log".into(),
    }
}
