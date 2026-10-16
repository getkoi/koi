//! Host-owned optional publication. Network failures never change execution verdicts.

use crate::{board, config::RunConfig, supervisor::StepResult};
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

fn publisher_settings(cfg: &RunConfig) -> Result<koi_board::visibility::agent::Settings> {
    let profile = koi_board::visibility::load_profile(&cfg.project_home())?;
    koi_board::visibility::agent::Settings::from_profile(Some(&profile))
}

/// Cancel the active host turn and release its local lease before a final flush.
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
    Ok(Some(Publisher(tokio::spawn(async move {
        loop {
            match koi_board::visibility::commands::run_once(&wf, false).await {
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
    let settings = match publisher_settings(cfg) {
        Ok(settings) => settings,
        Err(error) => {
            eprintln!("Jira sync pending: {error}");
            return;
        }
    };
    match tokio::time::timeout(
        std::time::Duration::from_secs(settings.timeout_secs.saturating_mul(2)),
        koi_board::visibility::commands::run_once(&cfg.working_folder, true),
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn saved_profile(cfg: &RunConfig, publisher: Value) {
        let profile = json!({"schema_version":1,"cloud_id":"cloud","board_id":2,"project_key":"KAN",
            "parent_type":"Epic","child_type":"Task","reviewed":true,"efforts":[],
            "states":{"todo":{"target":"1"},"active":{"target":"2"},"done":{"target":"3"}},
            "publisher":publisher});
        board::atomic_write(
            &cfg.project_home().join("adapters/jira.json"),
            &serde_json::to_vec(&profile).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn coding_agent_pins_and_model_tiers_do_not_override_the_connected_publisher() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = RunConfig::for_tests("different-coding-agent");
        cfg.repo = dir.path().to_owned();
        cfg.working_folder = dir.path().join(".koi/run");
        cfg.model = Some("coding-model".into());
        cfg.pin = Some(crate::domain::Candidate {
            agent: "codex".into(),
            model: Some("coding-model".into()),
            effort: None,
            speed: None,
        });
        let publisher =
            json!({"agent":"claude","mcp_server":"team-jira","model":"publishing-model"});
        saved_profile(&cfg, publisher);
        let settings = publisher_settings(&cfg).unwrap();
        assert_eq!(settings.agent, "claude");
        assert_eq!(settings.mcp_server, "team-jira");
        assert_eq!(settings.model.as_deref(), Some("publishing-model"));
    }

    #[test]
    fn legacy_unpinned_connection_needs_reconnect_without_changing_its_profile() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = RunConfig::for_tests("codex");
        cfg.repo = dir.path().to_owned();
        cfg.working_folder = dir.path().join(".koi/run");
        saved_profile(&cfg, json!({"agent":"claude"}));
        let path = cfg.project_home().join("adapters/jira.json");
        let before = std::fs::read(&path).unwrap();
        assert!(publisher_settings(&cfg)
            .unwrap_err()
            .to_string()
            .contains("reconnect"));
        assert_eq!(before, std::fs::read(path).unwrap());
    }
}
