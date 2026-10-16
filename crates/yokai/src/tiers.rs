//! Candidate walk at turn open (ADR-0049).

use crate::config::{RoleKind, RoleTiers, RunConfig, TiersConfig};
use crate::domain::{Candidate, LedgerKind, ModelTier, RunRecord, SkipReason};
use crate::ledger;
use anyhow::Result;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tokio::sync::mpsc::Sender;
use tori::{AgentConnector, ProgressEvent, TurnRequest, TurnSummary};

/// Inputs the walk needs besides the prompt/permission/live-session on the request.
#[derive(Clone, Debug)]
pub struct WalkCtx {
    pub token_savings: bool,
    pub phase_id: String,
    pub phase_tier: ModelTier,
    pub ledger_path: PathBuf,
    pub retry_after_secs: u64,
    pub tiers: TiersConfig,
    pub roles: RoleTiers,
    pub pin: Option<Candidate>,
    pub session_options: BTreeMap<String, String>,
}

impl WalkCtx {
    pub fn from_run(cfg: &RunConfig, phase_id: &str, phase_tier: ModelTier) -> Self {
        Self {
            token_savings: cfg.token_savings,
            phase_id: phase_id.to_string(),
            phase_tier,
            ledger_path: cfg.ledger_path(),
            retry_after_secs: cfg.tiers.retry_after_secs,
            tiers: cfg.tiers.clone(),
            roles: cfg.roles.clone(),
            pin: cfg.pin.clone(),
            session_options: cfg.session_options.clone(),
        }
    }

    fn resolved_tier(&self, kind: RoleKind) -> ModelTier {
        self.roles.get(kind).unwrap_or(if kind.omits_to_ultra() {
            ModelTier::Ultra
        } else {
            self.phase_tier
        })
    }
}

/// Classify a session-open error. Quota/rate-limit → limited; timeout/crash →
/// unstable; everything else → unreachable.
pub fn classify_skip(msg: &str) -> SkipReason {
    let m = msg.to_ascii_lowercase();
    if m.contains("429")
        || m.contains("rate limit")
        || m.contains("rate-limit")
        || m.contains("quota")
        || m.contains("usage limit")
        || m.contains("too many requests")
        || m.contains("resource exhausted")
    {
        SkipReason::Limited
    } else if m.contains("timed out")
        || m.contains("timeout")
        || m.contains("adapter death")
        || m.contains("crashed")
        || m.contains("connection reset")
    {
        SkipReason::Unstable
    } else {
        SkipReason::Unreachable
    }
}

/// Run one turn, walking the resolved band at session open.
pub async fn run_turn(
    connector: &dyn AgentConnector,
    ctx: &WalkCtx,
    role: RoleKind,
    mut req: TurnRequest,
    events: Sender<ProgressEvent>,
) -> Result<TurnSummary> {
    if let Some(wf) = ctx.ledger_path.parent() {
        let home = crate::config::project_home_of(wf);
        let instructions = format!("\n\nExecution storage: {} is authoritative. BACKLOG.md is a generated read-only summary, never execution input. For authorized method changes, use yokai --working-folder {} board show, then apply/status with the exact current --revision. This does not authorize additional writes for read-only roles. Preserve unrelated board fields and human gates. During Yokai execution never publish external progress from agent turns; the supervisor owns verified publication.", home.join("board.json").display(), wf.display());
        req.prompt.push_str(&instructions);
        if let Some(prompt) = &mut req.continuation_prompt {
            prompt.push_str(&instructions);
        }
    }

    if ctx.token_savings {
        return crate::session_reuse::run_turn(connector, ctx, role, req, events).await;
    }
    run_fresh_turn(connector, ctx, role, req, events).await
}

pub(crate) async fn run_fresh_turn(
    connector: &dyn AgentConnector,
    ctx: &WalkCtx,
    role: RoleKind,
    mut req: TurnRequest,
    events: Sender<ProgressEvent>,
) -> Result<TurnSummary> {
    let candidates = candidates_to_try(ctx, role);
    if candidates.is_empty() {
        anyhow::bail!(
            "no candidates in the {} band for {} — re-run `yokai`",
            ctx.resolved_tier(role).as_str(),
            role.as_str()
        );
    }
    let preferred = candidates[0].clone();
    let now = ledger::now_unix();
    let mut last_err = String::from("all candidates skipped");
    let mut attempted = 0usize;
    for (i, cand) in candidates.iter().enumerate() {
        if in_cooldown(&ctx.ledger_path, cand, now, ctx.retry_after_secs) {
            let _ = events
                .send(ProgressEvent::Notice(format!(
                    "skip {} {} (cooldown)",
                    cand.agent,
                    cand.model.as_deref().unwrap_or("(default)")
                )))
                .await;
            continue;
        }
        attempted += 1;
        apply_candidate(&mut req, cand, &ctx.session_options);
        if i > 0 || cand != &preferred {
            let _ = events
                .send(ProgressEvent::Notice(format!(
                    "fallback {} {} (preferred {} {})",
                    cand.agent,
                    cand.model.as_deref().unwrap_or("(default)"),
                    preferred.agent,
                    preferred.model.as_deref().unwrap_or("(default)")
                )))
                .await;
        }
        match connector.run_turn(req.clone(), events.clone()).await {
            Ok(mut summary) if !summary.is_error => {
                if summary.agent.is_none() {
                    summary.agent = Some(cand.agent.clone());
                }
                return Ok(summary);
            }
            Ok(mut summary) if summary.session_id.is_some() => {
                // Mid-turn death — interrupt/reattach, not a walk.
                if summary.agent.is_none() {
                    summary.agent = Some(cand.agent.clone());
                }
                return Ok(summary);
            }
            Ok(summary) => {
                let msg = summary
                    .error
                    .clone()
                    .unwrap_or_else(|| "session did not open".into());
                let reason = classify_skip(&msg);
                record_skip(ctx, role, cand, reason)?;
                last_err = format!("{}: {msg}", reason.as_str());
                let _ = events
                    .send(ProgressEvent::Notice(format!(
                        "skip {} {} ({})",
                        cand.agent,
                        cand.model.as_deref().unwrap_or("(default)"),
                        reason.as_str()
                    )))
                    .await;
            }
            Err(e) => {
                if e.is::<crate::session_reuse::PersistenceError>() {
                    return Err(e);
                }
                let msg = e.to_string();
                let reason = classify_skip(&msg);
                record_skip(ctx, role, cand, reason)?;
                last_err = format!("{}: {msg}", reason.as_str());
                let _ = events
                    .send(ProgressEvent::Notice(format!(
                        "skip {} {} ({})",
                        cand.agent,
                        cand.model.as_deref().unwrap_or("(default)"),
                        reason.as_str()
                    )))
                    .await;
            }
        }
    }
    if attempted == 0 {
        anyhow::bail!(
            "every candidate in the {} band is in cooldown — wait or re-run `yokai`",
            ctx.resolved_tier(role).as_str()
        );
    }
    anyhow::bail!(
        "all candidates in the {} band failed ({last_err})",
        ctx.resolved_tier(role).as_str()
    )
}

fn candidates_to_try(ctx: &WalkCtx, role: RoleKind) -> Vec<Candidate> {
    if let Some(p) = &ctx.pin {
        return vec![p.clone()];
    }
    ctx.tiers.list(ctx.resolved_tier(role)).to_vec()
}

fn apply_candidate(req: &mut TurnRequest, cand: &Candidate, run_opts: &BTreeMap<String, String>) {
    req.agent = cand.agent.clone();
    req.model = cand.model.clone();
    req.effort = cand.effort.clone();
    let mut opts = run_opts.clone();
    if let Some(speed) = &cand.speed {
        opts.insert("fast".into(), speed.clone());
    }
    req.session_options = opts;
}

fn candidate_key(c: &Candidate) -> (String, Option<String>, Option<String>, Option<String>) {
    (
        c.agent.clone(),
        c.model.clone(),
        c.effort.clone(),
        c.speed.clone(),
    )
}

fn in_cooldown(ledger_path: &Path, cand: &Candidate, now: u64, retry_after: u64) -> bool {
    last_skip_at(ledger_path, cand).is_some_and(|t| now.saturating_sub(t) < retry_after)
}

/// Latest skip timestamp for this candidate tuple.
pub fn last_skip_at(ledger_path: &Path, cand: &Candidate) -> Option<u64> {
    let want = candidate_key(cand);
    ledger::read(ledger_path)
        .into_iter()
        .rev()
        .filter(|r| r.kind == LedgerKind::Skip)
        .find(|r| {
            candidate_key(&Candidate {
                agent: r.agent.clone(),
                model: r.model.clone(),
                effort: r.effort.clone(),
                speed: r.speed.clone(),
            }) == want
        })
        .map(|r| r.ended_at_unix)
}

fn record_skip(ctx: &WalkCtx, role: RoleKind, cand: &Candidate, reason: SkipReason) -> Result<()> {
    ledger::append(
        &ctx.ledger_path,
        &RunRecord {
            kind: LedgerKind::Skip,
            phase: ctx.phase_id.clone(),
            agent: cand.agent.clone(),
            model: cand.model.clone(),
            effort: cand.effort.clone(),
            speed: cand.speed.clone(),
            role: Some(role.as_str().into()),
            skip_reason: Some(reason),
            session_id: None,
            tokens: None,
            context_size: None,
            cost_usd: None,
            gate_passed: false,
            advanced: false,
            commit_made: false,
            head_before: None,
            head_after: None,
            recovery: None,
            ended_at_unix: ledger::now_unix(),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_limited_from_quota_copy() {
        assert_eq!(classify_skip("HTTP 429 rate limit"), SkipReason::Limited);
        assert_eq!(classify_skip("quota exceeded"), SkipReason::Limited);
    }

    #[test]
    fn classify_unstable_from_timeout() {
        assert_eq!(
            classify_skip("agent turn timed out after 30m"),
            SkipReason::Unstable
        );
    }

    #[test]
    fn classify_unreachable_default() {
        assert_eq!(
            classify_skip("spawning cursor-agent: no such file"),
            SkipReason::Unreachable
        );
    }

    struct FailThenOk {
        calls: std::sync::atomic::AtomicUsize,
        fail_agent: String,
    }

    #[async_trait::async_trait]
    impl AgentConnector for FailThenOk {
        async fn run_turn(
            &self,
            req: TurnRequest,
            _events: tokio::sync::mpsc::Sender<ProgressEvent>,
        ) -> Result<TurnSummary> {
            self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if req.agent == self.fail_agent {
                anyhow::bail!("spawning {}: no such file", req.agent);
            }
            Ok(TurnSummary {
                session_id: Some("ok".into()),
                agent: Some(req.agent),
                ..TurnSummary::default()
            })
        }

        fn for_parallel(&self) -> Box<dyn AgentConnector> {
            Box::new(Self {
                calls: std::sync::atomic::AtomicUsize::new(0),
                fail_agent: self.fail_agent.clone(),
            })
        }
    }

    fn walk_ctx(dir: &std::path::Path, pin: Option<Candidate>) -> WalkCtx {
        let mut tiers = crate::config::TiersConfig::uniform("claude", None, None);
        tiers.medium = vec![Candidate::new("down"), Candidate::new("claude")];
        WalkCtx {
            token_savings: false,
            phase_id: "P0".into(),
            phase_tier: ModelTier::Medium,
            ledger_path: dir.join("ledger.jsonl"),
            retry_after_secs: 3600,
            tiers,
            roles: crate::config::RoleTiers::default(),
            pin,
            session_options: Default::default(),
        }
    }

    #[tokio::test]
    async fn walk_tries_next_after_unreachable() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = walk_ctx(dir.path(), None);
        let (tx, mut rx) = tori::progress_channel();
        tokio::spawn(async move { while rx.recv().await.is_some() {} });
        let conn = FailThenOk {
            calls: std::sync::atomic::AtomicUsize::new(0),
            fail_agent: "down".into(),
        };
        let req = TurnRequest {
            mcp_servers: Vec::new(),
            repo: dir.path().to_path_buf(),
            agent: "down".into(),
            model: None,
            effort: None,
            session_options: Default::default(),
            timeout: None,
            prompt: "hi".into(),
            permission: tori::PermissionMode::ApproveAll,
            live_session_path: None,
            resume_session_id: None,
            continuation_prompt: None,
        };
        let summary = run_turn(&conn, &ctx, crate::config::RoleKind::Coder, req, tx)
            .await
            .unwrap();
        assert_eq!(summary.agent.as_deref(), Some("claude"));
        assert_eq!(conn.calls.load(std::sync::atomic::Ordering::SeqCst), 2);
        let skips: Vec<_> = ledger::read(&ctx.ledger_path)
            .into_iter()
            .filter(|r| r.kind == LedgerKind::Skip)
            .collect();
        assert_eq!(skips.len(), 1);
        assert_eq!(skips[0].skip_reason, Some(SkipReason::Unreachable));
    }

    #[tokio::test]
    async fn walk_honors_cooldown_from_skip_rows() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = walk_ctx(dir.path(), None);
        record_skip(
            &ctx,
            crate::config::RoleKind::Coder,
            &Candidate::new("down"),
            SkipReason::Limited,
        )
        .unwrap();
        assert!(in_cooldown(
            &ctx.ledger_path,
            &Candidate::new("down"),
            ledger::now_unix(),
            3600
        ));
        assert!(!in_cooldown(
            &ctx.ledger_path,
            &Candidate::new("claude"),
            ledger::now_unix(),
            3600
        ));
    }

    #[tokio::test]
    async fn pin_skips_the_walk() {
        let dir = tempfile::tempdir().unwrap();
        let pin = Candidate::new("pinned");
        let ctx = walk_ctx(dir.path(), Some(pin.clone()));
        let (tx, mut rx) = tori::progress_channel();
        tokio::spawn(async move { while rx.recv().await.is_some() {} });
        let conn = FailThenOk {
            calls: std::sync::atomic::AtomicUsize::new(0),
            fail_agent: "down".into(),
        };
        let req = TurnRequest {
            mcp_servers: Vec::new(),
            repo: dir.path().to_path_buf(),
            agent: "x".into(),
            model: None,
            effort: None,
            session_options: Default::default(),
            timeout: None,
            prompt: "hi".into(),
            permission: tori::PermissionMode::ApproveAll,
            live_session_path: None,
            resume_session_id: None,
            continuation_prompt: None,
        };
        let summary = run_turn(&conn, &ctx, crate::config::RoleKind::Coder, req, tx)
            .await
            .unwrap();
        assert_eq!(summary.agent.as_deref(), Some("pinned"));
        assert_eq!(conn.calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    }
}
