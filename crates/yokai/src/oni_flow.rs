//! The 2-act oni flow: Plan → Implement. Each act is one `oni::run` Turn.
//! Prompts live in the oni crate; yokai only orchestrates and verifies the contract.

use crate::config::{Flow, RunConfig};
use crate::domain::{Act, Phase};
use crate::sessions;
use crate::supervisor::SupervisorEvent;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use tori::{AgentConnector, ProgressEvent, TurnSummary};

/// Run Plan → Implement for `phase`. Returns the Implement turn's summary with
/// Plan cost folded in for the ledger.
pub(crate) async fn run(
    cfg: &RunConfig,
    connector: &dyn AgentConnector,
    phase: &Phase,
    tx: &UnboundedSender<SupervisorEvent>,
) -> Result<TurnSummary> {
    let _ = tx.send(SupervisorEvent::ActStarted { act: Act::Plan });
    let plan_summary = plan_turn(cfg, connector, tx).await?;
    sessions::record(
        &cfg.sessions_path(),
        tx,
        &phase.id,
        Flow::Oni,
        &cfg.agent,
        Some(Act::Plan),
        None,
        None,
        &plan_summary,
    );

    let plan_path = locate_phase_plan(cfg, phase)?;

    let _ = tx.send(SupervisorEvent::ActStarted {
        act: Act::Implement,
    });
    let impl_summary = implement_turn(cfg, connector, &plan_path, tx).await?;
    sessions::record(
        &cfg.sessions_path(),
        tx,
        &phase.id,
        Flow::Oni,
        &cfg.agent,
        Some(Act::Implement),
        None,
        None,
        &impl_summary,
    );

    Ok(TurnSummary {
        session_id: impl_summary.session_id.clone(),
        model: impl_summary.model.clone().or_else(|| cfg.model.clone()),
        tokens: sum_u64(plan_summary.tokens, impl_summary.tokens),
        context_size: impl_summary.context_size.or(plan_summary.context_size),
        cost_usd: sum_f64(plan_summary.cost_usd, impl_summary.cost_usd),
        is_error: plan_summary.is_error || impl_summary.is_error,
    })
}

async fn plan_turn(
    cfg: &RunConfig,
    connector: &dyn AgentConnector,
    tx: &UnboundedSender<SupervisorEvent>,
) -> Result<TurnSummary> {
    let hww = abs(cfg.how_we_work_path());
    let prompt = oni::prompts::plan(&hww.display().to_string(), cfg.allow_gated);
    oni_run(cfg, connector, prompt, tx).await
}

async fn implement_turn(
    cfg: &RunConfig,
    connector: &dyn AgentConnector,
    plan_path: &Path,
    tx: &UnboundedSender<SupervisorEvent>,
) -> Result<TurnSummary> {
    let hww = abs(cfg.how_we_work_path());
    let plan_abs = abs(plan_path.to_path_buf());
    let wf = cfg.working_folder.display().to_string();
    let prompt = oni::prompts::implement(
        &hww.display().to_string(),
        &plan_abs.display().to_string(),
        &wf,
        cfg.allow_gated,
    );
    oni_run(cfg, connector, prompt, tx).await
}

async fn oni_run(
    cfg: &RunConfig,
    connector: &dyn AgentConnector,
    task: String,
    tx: &UnboundedSender<SupervisorEvent>,
) -> Result<TurnSummary> {
    let (ptx, mut prx) = unbounded_channel::<ProgressEvent>();
    let fwd = {
        let tx = tx.clone();
        tokio::spawn(async move {
            while let Some(ev) = prx.recv().await {
                let _ = tx.send(SupervisorEvent::Progress(ev));
            }
        })
    };
    let req = oni::RunRequest {
        repo: cfg.repo.clone(),
        agent: cfg.agent.clone(),
        model: cfg.model.clone(),
        effort: cfg.effort.clone(),
        task,
        permission: cfg.permission.clone(),
    };
    let summary = oni::run(req, connector, ptx).await?;
    let _ = fwd.await;
    Ok(summary)
}

/// Find the `phases/phase-NN-*.md` the Plan act wrote for this phase.
pub(crate) fn locate_phase_plan(cfg: &RunConfig, phase: &Phase) -> Result<PathBuf> {
    let num = phase_number(&phase.id)
        .with_context(|| format!("phase id `{}` has no numeric part", phase.id))?;
    let dir = cfg.working_folder.join("phases");
    let mut matches: Vec<PathBuf> = Vec::new();
    for entry in std::fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if phase_plan_number(name) == Some(num) {
            matches.push(path);
        }
    }
    match matches.len() {
        1 => Ok(matches.pop().unwrap()),
        0 => anyhow::bail!(
            "Plan act wrote no phases/phase-{num:02}-*.md for {} — cannot implement",
            phase.id
        ),
        _ => anyhow::bail!(
            "{} phase plans match {} ({:?}) — expected exactly one",
            matches.len(),
            phase.id,
            matches
        ),
    }
}

fn phase_number(id: &str) -> Option<u32> {
    id.strip_prefix('P').and_then(|s| s.parse().ok())
}

fn phase_plan_number(filename: &str) -> Option<u32> {
    let digits: String = filename
        .strip_prefix("phase-")?
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn abs(p: PathBuf) -> PathBuf {
    std::fs::canonicalize(&p).unwrap_or(p)
}

fn sum_u64(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    match (a, b) {
        (None, None) => None,
        _ => Some(a.unwrap_or(0) + b.unwrap_or(0)),
    }
}

fn sum_f64(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (None, None) => None,
        _ => Some(a.unwrap_or(0.0) + b.unwrap_or(0.0)),
    }
}
