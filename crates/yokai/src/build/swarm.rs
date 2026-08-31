//! Partition-and-merge fan-out inside one Build act (ADR-0045).

use super::items::{self, SwarmKind, WorkItem};
use super::prompts;
use super::{LoopEvent, LoopRequest, TurnRole};
use anyhow::{bail, Result};
use std::path::PathBuf;
use tokio::sync::mpsc::Sender;
use tori::{AgentConnector, PermissionMode, TurnRequest, TurnSummary};

use super::run_turn_collecting_text;
use super::run_turn_forwarding;
use super::{add_cost, add_tokens};

/// Running Build-loop cost/token totals (shared by split, workers, merge).
struct Spend<'a> {
    cost_usd: &'a mut Option<f64>,
    tokens: &'a mut Option<u64>,
}

impl Spend<'_> {
    fn halt(&self, swarm: &SwarmLoop) -> Option<String> {
        ceiling_halt(swarm, *self.cost_usd, *self.tokens)
    }
}

/// Settings when `swarm` is on. Absent on `LoopRequest` means off.
#[derive(Debug, Clone)]
pub struct SwarmLoop {
    pub max_workers: u32,
    pub split_agent: String,
    pub split_model: Option<String>,
    pub split_effort: Option<String>,
    pub max_cost: Option<f64>,
    pub max_tokens: Option<u64>,
    pub spent_cost: f64,
    pub spent_tokens: u64,
}

pub enum Fanout {
    /// Exactly one work item — caller runs today's single coder / judge.
    SkipToSingle,
    /// Workers finished and merge ran.
    Merged,
    /// Fail-fast miss (no merge).
    Miss(String),
}

pub async fn implement(
    req: &LoopRequest,
    swarm: &SwarmLoop,
    connector: &dyn AgentConnector,
    events: &Sender<LoopEvent>,
    iter: u32,
    cost_usd: &mut Option<f64>,
    tokens: &mut Option<u64>,
) -> Result<Fanout> {
    fan_out(
        req,
        swarm,
        connector,
        events,
        iter,
        &mut Spend { cost_usd, tokens },
        SwarmKind::Implement,
    )
    .await
}

/// Judge fan-out that returns the merge turn's parsed findings when Merged.
pub async fn judge_with_report(
    req: &LoopRequest,
    swarm: &SwarmLoop,
    connector: &dyn AgentConnector,
    events: &Sender<LoopEvent>,
    iter: u32,
    cost_usd: &mut Option<f64>,
    tokens: &mut Option<u64>,
) -> Result<(Fanout, Option<super::JudgeReport>)> {
    let spend = &mut Spend { cost_usd, tokens };
    if let Some(msg) = spend.halt(swarm) {
        anyhow::bail!("{msg}");
    }
    let _ = events
        .send(LoopEvent::SplitStarted {
            kind: SwarmKind::Judge,
        })
        .await;
    items::reset_kind_dir(&req.feedback_dir, SwarmKind::Judge)?;
    let items_abs = abs(&items::items_path(&req.feedback_dir, SwarmKind::Judge));
    let prompt = prompts::judge_split(&req.spec, &items_abs, swarm.max_workers);
    let split = sequential_turn(
        req,
        swarm,
        connector,
        events,
        prompt,
        PermissionMode::ApproveAll,
        true,
    )
    .await?;
    record_turn(events, iter, TurnRole::JudgeSplit, &split, spend, None).await;
    if split.is_error {
        return Ok((
            Fanout::Miss("judge split turn reported an error".into()),
            None,
        ));
    }
    let items = match items::load(&req.feedback_dir, SwarmKind::Judge, swarm.max_workers) {
        Ok(i) => i,
        Err(e) => return Ok((Fanout::Miss(format!("{e:#}")), None)),
    };
    if items.len() == 1 {
        items::remove_kind_dir(&req.feedback_dir, SwarmKind::Judge);
        return Ok((Fanout::SkipToSingle, None));
    }
    if let Some(msg) = spend.halt(swarm) {
        anyhow::bail!("{msg}");
    }
    let _ = events
        .send(LoopEvent::WorkersStarted {
            kind: SwarmKind::Judge,
            items: items.clone(),
        })
        .await;
    match run_workers(
        req,
        connector,
        events,
        iter,
        &items,
        SwarmKind::Judge,
        spend,
    )
    .await
    {
        Ok(()) => {}
        Err(e) => {
            let _ = events
                .send(LoopEvent::WorkersEnded {
                    kind: SwarmKind::Judge,
                })
                .await;
            return Ok((Fanout::Miss(format!("{e:#}")), None));
        }
    }
    let _ = events
        .send(LoopEvent::WorkersEnded {
            kind: SwarmKind::Judge,
        })
        .await;
    if let Some(msg) = spend.halt(swarm) {
        anyhow::bail!("{msg}");
    }
    let _ = events
        .send(LoopEvent::MergeStarted {
            kind: SwarmKind::Judge,
        })
        .await;
    let scratches = scratch_list(&req.feedback_dir, SwarmKind::Judge, &items);
    let prompt = prompts::judge_merge(&req.spec, &scratches);
    let (text, summary) =
        run_turn_collecting_text(connector, judge_merge_request(req, prompt), events).await?;
    record_turn(events, iter, TurnRole::JudgeMerge, &summary, spend, None).await;
    if summary.is_error {
        return Ok((
            Fanout::Miss("judge merge turn reported an error".into()),
            None,
        ));
    }
    let report = super::judge::parse_findings(&text);
    let _ = events
        .send(LoopEvent::JudgeReviewed {
            blocking: report.blocking_count(),
            nits: report.nit_count(),
        })
        .await;
    items::remove_kind_dir(&req.feedback_dir, SwarmKind::Judge);
    Ok((Fanout::Merged, Some(report)))
}

async fn fan_out(
    req: &LoopRequest,
    swarm: &SwarmLoop,
    connector: &dyn AgentConnector,
    events: &Sender<LoopEvent>,
    iter: u32,
    spend: &mut Spend<'_>,
    kind: SwarmKind,
) -> Result<Fanout> {
    if let Some(msg) = spend.halt(swarm) {
        anyhow::bail!("{msg}");
    }
    let _ = events.send(LoopEvent::SplitStarted { kind }).await;
    items::reset_kind_dir(&req.feedback_dir, kind)?;
    let items_abs = abs(&items::items_path(&req.feedback_dir, kind));
    let prompt = match kind {
        SwarmKind::Implement => prompts::split(&req.spec, &items_abs, swarm.max_workers),
        SwarmKind::Judge => prompts::judge_split(&req.spec, &items_abs, swarm.max_workers),
    };
    let split = sequential_turn(
        req,
        swarm,
        connector,
        events,
        prompt,
        PermissionMode::ApproveAll,
        true,
    )
    .await?;
    let role = match kind {
        SwarmKind::Implement => TurnRole::Split,
        SwarmKind::Judge => TurnRole::JudgeSplit,
    };
    record_turn(events, iter, role, &split, spend, None).await;
    if split.is_error {
        return Ok(Fanout::Miss("split turn reported an error".into()));
    }
    let items = match items::load(&req.feedback_dir, kind, swarm.max_workers) {
        Ok(i) => i,
        Err(e) => return Ok(Fanout::Miss(format!("{e:#}"))),
    };
    if items.len() == 1 {
        items::remove_kind_dir(&req.feedback_dir, kind);
        return Ok(Fanout::SkipToSingle);
    }
    if let Some(msg) = spend.halt(swarm) {
        anyhow::bail!("{msg}");
    }
    let _ = events
        .send(LoopEvent::WorkersStarted {
            kind,
            items: items.clone(),
        })
        .await;
    if let Err(e) = run_workers(req, connector, events, iter, &items, kind, spend).await {
        let _ = events.send(LoopEvent::WorkersEnded { kind }).await;
        return Ok(Fanout::Miss(format!("{e:#}")));
    }
    let _ = events.send(LoopEvent::WorkersEnded { kind }).await;
    if let Some(msg) = spend.halt(swarm) {
        anyhow::bail!("{msg}");
    }
    let _ = events.send(LoopEvent::MergeStarted { kind }).await;
    let scratches = scratch_list(&req.feedback_dir, kind, &items);
    let prompt = match kind {
        SwarmKind::Implement => {
            let feedback_abs = abs(&req.feedback_dir.join(super::feedback::FILENAME));
            prompts::merge(&req.spec, &feedback_abs, &req.guides, &scratches)
        }
        SwarmKind::Judge => prompts::judge_merge(&req.spec, &scratches),
    };
    let perm = match kind {
        SwarmKind::Implement => PermissionMode::ApproveAll,
        SwarmKind::Judge => PermissionMode::ApproveReads,
    };
    let merge = sequential_turn(req, swarm, connector, events, prompt, perm, true).await?;
    let role = match kind {
        SwarmKind::Implement => TurnRole::Merge,
        SwarmKind::Judge => TurnRole::JudgeMerge,
    };
    record_turn(events, iter, role, &merge, spend, None).await;
    if merge.is_error {
        return Ok(Fanout::Miss("merge turn reported an error".into()));
    }
    items::remove_kind_dir(&req.feedback_dir, kind);
    Ok(Fanout::Merged)
}

fn judge_merge_request(req: &LoopRequest, prompt: String) -> TurnRequest {
    let j = req.judge.as_ref();
    TurnRequest {
        repo: req.repo.clone(),
        agent: j
            .and_then(|j| j.agent.clone())
            .unwrap_or_else(|| req.agent.clone()),
        model: j
            .and_then(|j| j.model.clone())
            .or_else(|| req.model.clone()),
        effort: j
            .and_then(|j| j.effort.clone())
            .or_else(|| req.effort.clone()),
        session_options: req.session_options.clone(),
        timeout: req.turn_timeout,
        prompt,
        permission: PermissionMode::ApproveReads,
        live_session_path: None,
        resume_session_id: None,
    }
    .bind_live_session(req.live_session_path.as_deref())
}

async fn sequential_turn(
    req: &LoopRequest,
    swarm: &SwarmLoop,
    connector: &dyn AgentConnector,
    events: &Sender<LoopEvent>,
    prompt: String,
    permission: PermissionMode,
    live: bool,
) -> Result<TurnSummary> {
    let mut turn = TurnRequest {
        repo: req.repo.clone(),
        agent: swarm.split_agent.clone(),
        model: swarm.split_model.clone(),
        effort: swarm.split_effort.clone(),
        session_options: req.session_options.clone(),
        timeout: req.turn_timeout,
        prompt,
        permission,
        live_session_path: None,
        resume_session_id: None,
    };
    if live {
        turn = turn.bind_live_session(req.live_session_path.as_deref());
    }
    // Split uses the plan profile on SwarmLoop. Merge implement uses coder;
    // merge judge uses the judge profile.
    if turn.prompt.contains("SWARM-MERGE-IMPLEMENT") {
        turn.agent = req.agent.clone();
        turn.model = req.model.clone();
        turn.effort = req.effort.clone();
    }
    if turn.prompt.contains("SWARM-MERGE-JUDGE") {
        if let Some(j) = &req.judge {
            turn.agent = j.agent.clone().unwrap_or_else(|| req.agent.clone());
            turn.model = j.model.clone().or_else(|| req.model.clone());
            turn.effort = j.effort.clone().or_else(|| req.effort.clone());
        }
    }
    run_turn_forwarding(connector, turn, events, None).await
}

async fn run_workers(
    req: &LoopRequest,
    connector: &dyn AgentConnector,
    events: &Sender<LoopEvent>,
    iter: u32,
    items: &[WorkItem],
    kind: SwarmKind,
    spend: &mut Spend<'_>,
) -> Result<()> {
    let mut set = tokio::task::JoinSet::new();
    for item in items {
        let c = connector.for_parallel();
        let events = events.clone();
        let turn = worker_turn(req, item, kind);
        let role = match kind {
            SwarmKind::Implement => TurnRole::Worker,
            SwarmKind::Judge => TurnRole::JudgeWorker,
        };
        let item_id = item.id.clone();
        let item_title = item.title.clone();
        set.spawn(async move {
            let summary =
                run_turn_forwarding(c.as_ref(), turn, &events, Some(item_id.clone())).await;
            (item_id, item_title, role, summary)
        });
    }
    while let Some(joined) = set.join_next().await {
        let (id, title, role, summary) = match joined {
            Ok(t) => t,
            Err(e) => {
                set.abort_all();
                bail!("worker join failed: {e}");
            }
        };
        let summary = match summary {
            Ok(s) => s,
            Err(e) => {
                set.abort_all();
                bail!("worker `{id}` failed: {e}");
            }
        };
        record_turn(events, iter, role, &summary, spend, Some((&id, &title))).await;
        if summary.is_error {
            set.abort_all();
            bail!("worker `{id}` reported an error");
        }
    }
    Ok(())
}

fn worker_turn(req: &LoopRequest, item: &WorkItem, kind: SwarmKind) -> TurnRequest {
    let scratch = abs(&items::scratch_dir(&req.feedback_dir, kind, &item.id));
    let prompt = match kind {
        SwarmKind::Implement => prompts::worker(&req.spec, &item.id, &item.title, &scratch),
        SwarmKind::Judge => prompts::judge_worker(&req.spec, &item.id, &item.title, &scratch),
    };
    let (agent, model, effort, permission) = match kind {
        SwarmKind::Implement => (
            req.agent.clone(),
            req.model.clone(),
            req.effort.clone(),
            PermissionMode::ApproveAll,
        ),
        SwarmKind::Judge => {
            let j = req.judge.as_ref();
            (
                j.and_then(|j| j.agent.clone())
                    .unwrap_or_else(|| req.agent.clone()),
                j.and_then(|j| j.model.clone())
                    .or_else(|| req.model.clone()),
                j.and_then(|j| j.effort.clone())
                    .or_else(|| req.effort.clone()),
                PermissionMode::ApproveAll,
            )
        }
    };
    TurnRequest {
        repo: req.repo.clone(),
        agent,
        model,
        effort,
        session_options: req.session_options.clone(),
        timeout: req.turn_timeout,
        prompt,
        permission,
        live_session_path: None,
        resume_session_id: None,
    }
}

fn scratch_list(working_folder: &std::path::Path, kind: SwarmKind, items: &[WorkItem]) -> String {
    items
        .iter()
        .map(|i| {
            format!(
                "- {} — {}",
                items::scratch_dir(working_folder, kind, &i.id).display(),
                i.title
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn abs(p: &std::path::Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

async fn record_turn(
    events: &Sender<LoopEvent>,
    iter: u32,
    role: TurnRole,
    summary: &TurnSummary,
    spend: &mut Spend<'_>,
    item: Option<(&str, &str)>,
) {
    add_cost(spend.cost_usd, summary.cost_usd);
    add_tokens(spend.tokens, summary.tokens);
    let _ = events
        .send(LoopEvent::TurnCompleted {
            iter,
            role,
            summary: summary.clone(),
            work_item: item.map(|(id, _)| id.to_string()),
            work_title: item.map(|(_, title)| title.to_string()),
        })
        .await;
}

fn ceiling_halt(
    swarm: &SwarmLoop,
    loop_cost: Option<f64>,
    loop_tokens: Option<u64>,
) -> Option<String> {
    let spent_cost = swarm.spent_cost + loop_cost.unwrap_or(0.0);
    let spent_tokens = swarm.spent_tokens + loop_tokens.unwrap_or(0);
    if let Some(limit) = swarm.max_cost {
        if spent_cost >= limit {
            return Some(format!(
                "cost ceiling reached — the run has spent ${spent_cost:.2}, at or above the --max-cost \
                 ${limit:.2} ceiling"
            ));
        }
    }
    if let Some(limit) = swarm.max_tokens {
        if spent_tokens >= limit {
            return Some(format!(
                "token ceiling reached — the run has spent {spent_tokens} tokens, at or above the \
                 --max-tokens {limit} ceiling"
            ));
        }
    }
    None
}
