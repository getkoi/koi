//! anubis — a configurable self-correction loop. Given a spec, a set of sensors,
//! guides, and a budget, it drives a coding agent to converge a working tree to
//! "green", then returns a verdict. Junji-agnostic and callable on any repo
//! (ADR-0006); it commits nothing and marks nothing — "done" is the caller's word.
//!
//! Like the junji supervisor, this crate is **thin**: all engineering intelligence
//! lives in the agent and the judge, never here. See CONTEXT.md.
//!
//! Sensing has two halves: deterministic **computational sensors** (a command,
//! exit 0 ⇒ pass) that *gate* convergence, and the inferential **judge** (a
//! read-only review turn) that can only *veto* it — blocking findings drive
//! another correction, but the judge can never flip a red gate green. Guide
//! injection (P4) is still a stub.

use acp_connector::{AgentConnector, PermissionMode, ProgressEvent, TurnRequest, TurnSummary};
use anyhow::Result;
use std::path::Path;
use std::path::PathBuf;
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

mod feedback;
mod guide;
mod judge;
mod sensor;
mod verdict;

pub use guide::Guide;
pub use judge::{Finding, Judge, JudgeReport, Severity};
pub use sensor::{ComputationalSensor, SensorOutcome};
pub use verdict::{Budget, Verdict};

/// Everything the loop needs for a run. The connector is injected separately so
/// the loop stays testable (a fake connector drives the unit tests).
#[derive(Debug, Clone)]
pub struct LoopRequest {
    /// Repo the agent works in — the cwd for coder/judge turns and sensors.
    pub repo: PathBuf,
    /// Directory the feedback thread (`FEEDBACK.md`) is written to. The coder reads
    /// it by absolute path, so it need not be `repo`; junji points it at the working
    /// folder (`.junji/`) so the thread lives with the rest of the project's memory.
    pub feedback_dir: PathBuf,
    /// Agent to drive (`claude` | `cursor`), passed through to the connector.
    pub agent: String,
    /// Desired model id (opaque); `None` ⇒ the agent's default.
    pub model: Option<String>,
    /// Desired effort/reasoning level (opaque); `None` ⇒ the agent's default.
    pub effort: Option<String>,
    /// The task to converge toward (caller-supplied, opaque to anubis).
    pub spec: String,
    /// Computational checks; authoritative ones gate convergence.
    pub sensors: Vec<ComputationalSensor>,
    /// The inferential judge, or `None` to skip review entirely.
    pub judge: Option<Judge>,
    /// Feedforward context (wired in P4; accepted now to fix the signature).
    pub guides: Vec<Guide>,
    /// The loop bound.
    pub budget: Budget,
}

/// Which turn within a Build iteration produced a summary — the coder (who edits)
/// or the advisory judge (read-only, often a different model). Each runs as its own
/// ACP session, so a consumer records them as separate sessions (ADR-0009).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnRole {
    Coder,
    Judge,
}

impl TurnRole {
    pub fn as_str(self) -> &'static str {
        match self {
            TurnRole::Coder => "coder",
            TurnRole::Judge => "judge",
        }
    }
}

/// What the loop streams to a consumer (the bin's printer, or junji's flow).
#[derive(Debug, Clone)]
pub enum LoopEvent {
    IterationStarted {
        n: u32,
        max: u32,
    },
    /// Forwarded from a coder or judge turn.
    Progress(ProgressEvent),
    SensorResult(SensorOutcome),
    JudgeReviewed {
        blocking: usize,
        nits: usize,
    },
    /// A coder or judge turn finished — carries the turn's summary (its own session
    /// id, model, tokens, context window, cost) so a consumer can record it as a
    /// session. Emitted once per coder turn and once per judge turn (ADR-0009).
    TurnCompleted {
        iter: u32,
        role: TurnRole,
        summary: TurnSummary,
    },
}

/// Run the loop: coder turn → sense (computational sensors + the judge) → if not
/// converged, record the failures + findings to `FEEDBACK.md` → repeat. Stops on
/// convergence (every authoritative sensor green and no blocking judge finding) or
/// when the budget is spent. Anubis writes only `FEEDBACK.md`; it makes no commit.
pub async fn run(
    req: LoopRequest,
    connector: &dyn AgentConnector,
    events: UnboundedSender<LoopEvent>,
) -> Result<Verdict> {
    let feedback_path = req.feedback_dir.join(feedback::FILENAME);
    feedback::init(&feedback_path)?;
    // Absolute path for the prompt: the agent runs with cwd = repo, which may
    // differ from ours, and the file already exists so canonicalize resolves.
    let feedback_abs =
        std::fs::canonicalize(&feedback_path).unwrap_or_else(|_| feedback_path.clone());

    let mut last: Vec<SensorOutcome> = Vec::new();
    let mut last_judge: Option<JudgeReport> = None;
    let mut ran = 0u32;
    // Summed across every coder + judge turn, so the verdict carries the run's cost
    // even when it doesn't converge (junji records it in the ledger).
    let mut cost_usd: Option<f64> = None;
    let mut tokens: Option<u64> = None;

    for n in 1..=req.budget.max_iters {
        ran = n;
        let _ = events.send(LoopEvent::IterationStarted {
            n,
            max: req.budget.max_iters,
        });

        // Coder turn — a fresh agent that rehydrates from the tree + spec +
        // FEEDBACK.md. ApproveAll: it must be free to edit files unattended.
        let prompt = build_coder_prompt(&req.spec, &feedback_abs, &req.guides);
        let coder = TurnRequest {
            repo: req.repo.clone(),
            agent: req.agent.clone(),
            model: req.model.clone(),
            effort: req.effort.clone(),
            prompt,
            permission: PermissionMode::ApproveAll,
        };
        let coder_summary = run_turn_forwarding(connector, coder, &events).await?;
        add_cost(&mut cost_usd, coder_summary.cost_usd);
        add_tokens(&mut tokens, coder_summary.tokens);
        let _ = events.send(LoopEvent::TurnCompleted {
            iter: n,
            role: TurnRole::Coder,
            summary: coder_summary,
        });

        // Sense — computational sensors against the tree.
        let mut outcomes = Vec::with_capacity(req.sensors.len());
        for c in &req.sensors {
            let outcome = c.sense(&req.repo).await?;
            let _ = events.send(LoopEvent::SensorResult(outcome.clone()));
            outcomes.push(outcome);
        }

        // Sense — the judge (inferential, read-only), if configured.
        let judge_report = match &req.judge {
            Some(j) => {
                let (report, judge_summary) = run_judge(connector, j, &req, &events).await?;
                add_cost(&mut cost_usd, judge_summary.cost_usd);
                add_tokens(&mut tokens, judge_summary.tokens);
                let _ = events.send(LoopEvent::TurnCompleted {
                    iter: n,
                    role: TurnRole::Judge,
                    summary: judge_summary,
                });
                Some(report)
            }
            None => None,
        };

        if converged(&outcomes, judge_report.as_ref()) {
            return Ok(Verdict {
                converged: true,
                iterations: n,
                sensors: outcomes,
                judge: judge_report,
                cost_usd,
                tokens,
            });
        }

        // Not converged — record failing checks + findings for the next coder.
        let failing: Vec<&SensorOutcome> = outcomes.iter().filter(|o| !o.passed).collect();
        feedback::append_iteration(&feedback_path, n, &failing, judge_report.as_ref())?;
        last = outcomes;
        last_judge = judge_report;
    }

    Ok(Verdict {
        converged: false,
        iterations: ran,
        sensors: last,
        judge: last_judge,
        cost_usd,
        tokens,
    })
}

/// Converged ⇔ every authoritative computational sensor passed AND the judge has
/// no blocking findings. The judge can only veto — never grant — convergence;
/// advisory sensors and judge nits are informational.
fn converged(outcomes: &[SensorOutcome], judge: Option<&JudgeReport>) -> bool {
    let sensors_ok = outcomes
        .iter()
        .filter(|o| o.authoritative)
        .all(|o| o.passed);
    let judge_ok = judge.map(|r| !r.has_blocking()).unwrap_or(true);
    sensors_ok && judge_ok
}

/// Run a turn, forwarding its progress to `events` as `LoopEvent::Progress`.
async fn run_turn_forwarding(
    connector: &dyn AgentConnector,
    turn: TurnRequest,
    events: &UnboundedSender<LoopEvent>,
) -> Result<TurnSummary> {
    let (ptx, mut prx) = unbounded_channel::<ProgressEvent>();
    let fwd = {
        let events = events.clone();
        tokio::spawn(async move {
            while let Some(ev) = prx.recv().await {
                let _ = events.send(LoopEvent::Progress(ev));
            }
        })
    };
    let summary = connector.run_turn(turn, ptx).await?;
    let _ = fwd.await;
    Ok(summary)
}

/// Run the read-only judge turn: forward its progress, capture its text, parse the
/// findings, and emit a `JudgeReviewed` summary. The judge writes nothing.
async fn run_judge(
    connector: &dyn AgentConnector,
    judge: &Judge,
    req: &LoopRequest,
    events: &UnboundedSender<LoopEvent>,
) -> Result<(JudgeReport, TurnSummary)> {
    let turn = TurnRequest {
        repo: req.repo.clone(),
        agent: req.agent.clone(),
        model: judge.model.clone().or_else(|| req.model.clone()),
        effort: req.effort.clone(),
        prompt: judge::judge_prompt(&req.spec),
        permission: PermissionMode::ApproveReads,
    };
    let (ptx, mut prx) = unbounded_channel::<ProgressEvent>();
    let collector = {
        let events = events.clone();
        tokio::spawn(async move {
            let mut text = String::new();
            while let Some(ev) = prx.recv().await {
                if let ProgressEvent::AgentText(t) = &ev {
                    text.push_str(t);
                }
                let _ = events.send(LoopEvent::Progress(ev));
            }
            text
        })
    };
    let summary = connector.run_turn(turn, ptx).await?;
    let text = collector.await.unwrap_or_default();

    let report = judge::parse_findings(&text);
    let _ = events.send(LoopEvent::JudgeReviewed {
        blocking: report.blocking_count(),
        nits: report.nit_count(),
    });
    Ok((report, summary))
}

/// Fold an optional turn cost into a running total. `None` + `None` stays `None`
/// so "nothing reported" is never recorded as a real `$0`.
fn add_cost(acc: &mut Option<f64>, v: Option<f64>) {
    if let Some(x) = v {
        *acc = Some(acc.unwrap_or(0.0) + x);
    }
}

/// Fold an optional token count into a running total.
fn add_tokens(acc: &mut Option<u64>, v: Option<u64>) {
    if let Some(x) = v {
        *acc = Some(acc.unwrap_or(0) + x);
    }
}

/// The coder prompt: guides (feedforward) first, then the spec, then a pointer to
/// the feedback thread, and the two invariants anubis enforces by instruction (it
/// commits nothing; it is the sole writer of FEEDBACK.md).
fn build_coder_prompt(spec: &str, feedback_abs: &Path, guides: &[Guide]) -> String {
    let guides_block = guide::render(guides);
    let guides_block = if guides_block.is_empty() {
        String::new()
    } else {
        format!("{guides_block}\n")
    };
    format!(
        "You are converging a working tree to pass a set of automated checks.\n\n\
         {guides_block}\
         ## Task\n{spec}\n\n\
         ## Feedback from previous attempts\n\
         A feedback file is maintained at {fb}. Read it FIRST: it lists the checks \
         that failed on earlier attempts, with their output — address every \
         unresolved item on this attempt. If it lists no iterations, this is the \
         first attempt.\n\n\
         Make the necessary code changes now. Do NOT git commit. Do NOT edit the \
         feedback file.",
        spec = spec.trim(),
        fb = feedback_abs.display(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use acp_connector::TurnSummary;
    use async_trait::async_trait;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;
    use tokio::task::JoinHandle;

    /// A connector that runs no real agent. Coder turns optionally write a
    /// `marker` file (so a sensor can flip green); judge turns emit a canned JSON
    /// response per call. Coder vs judge is told apart by the prompt.
    const COST_PER_TURN: f64 = 0.01;
    const TOK_PER_TURN: u64 = 100;

    struct FakeConnector {
        coder_calls: Arc<AtomicU32>,
        judge_calls: Arc<AtomicU32>,
        marker_on_coder_call: Option<u32>,
        judge_responses: Vec<String>,
    }

    #[async_trait]
    impl AgentConnector for FakeConnector {
        async fn run_turn(
            &self,
            req: TurnRequest,
            events: UnboundedSender<ProgressEvent>,
        ) -> Result<TurnSummary> {
            if req.prompt.contains("code reviewer") {
                let idx = self.judge_calls.fetch_add(1, Ordering::SeqCst) as usize;
                let resp = self
                    .judge_responses
                    .get(idx)
                    .or_else(|| self.judge_responses.last())
                    .cloned()
                    .unwrap_or_else(|| "[]".to_string());
                let _ = events.send(ProgressEvent::AgentText(resp));
            } else {
                let t = self.coder_calls.fetch_add(1, Ordering::SeqCst) + 1;
                if Some(t) == self.marker_on_coder_call {
                    std::fs::write(req.repo.join("marker"), "ok")?;
                }
            }
            Ok(TurnSummary {
                cost_usd: Some(COST_PER_TURN),
                tokens: Some(TOK_PER_TURN),
                ..Default::default()
            })
        }
    }

    fn fake(marker_on_coder_call: Option<u32>, judge_responses: Vec<&str>) -> FakeConnector {
        FakeConnector {
            coder_calls: Arc::new(AtomicU32::new(0)),
            judge_calls: Arc::new(AtomicU32::new(0)),
            marker_on_coder_call,
            judge_responses: judge_responses.into_iter().map(String::from).collect(),
        }
    }

    fn comp(command: &str, authoritative: bool) -> ComputationalSensor {
        ComputationalSensor {
            name: command.into(),
            command: command.into(),
            authoritative,
        }
    }

    fn outcome(name: &str, authoritative: bool, passed: bool) -> SensorOutcome {
        SensorOutcome {
            name: name.into(),
            authoritative,
            passed,
            code: Some(if passed { 0 } else { 1 }),
            output_tail: String::new(),
        }
    }

    fn request(
        repo: PathBuf,
        sensors: Vec<ComputationalSensor>,
        max_iters: u32,
        judge: Option<Judge>,
    ) -> LoopRequest {
        LoopRequest {
            feedback_dir: repo.clone(),
            repo,
            agent: "fake".into(),
            model: None,
            effort: None,
            spec: "do the task".into(),
            sensors,
            judge,
            guides: vec![],
            budget: Budget { max_iters },
        }
    }

    /// Drain LoopEvents into a vec so the channel stays open for the whole run.
    fn drain() -> (UnboundedSender<LoopEvent>, JoinHandle<Vec<LoopEvent>>) {
        let (tx, mut rx) = unbounded_channel::<LoopEvent>();
        let h = tokio::spawn(async move {
            let mut v = Vec::new();
            while let Some(e) = rx.recv().await {
                v.push(e);
            }
            v
        });
        (tx, h)
    }

    fn read_feedback(dir: &Path) -> String {
        std::fs::read_to_string(dir.join("FEEDBACK.md")).unwrap()
    }

    #[tokio::test]
    async fn converges_immediately_when_sensor_green() {
        let dir = tempfile::tempdir().unwrap();
        let (tx, h) = drain();
        let req = request(dir.path().to_path_buf(), vec![comp("true", true)], 3, None);
        let v = run(req, &fake(None, vec![]), tx).await.unwrap();
        let _ = h.await;

        assert!(v.converged);
        assert_eq!(v.iterations, 1);
        let fb = read_feedback(dir.path());
        assert!(fb.contains("anubis feedback"));
        assert!(!fb.contains("## Iteration")); // nothing failed, nothing recorded
    }

    #[tokio::test]
    async fn exhausts_budget_when_sensor_stays_red() {
        let dir = tempfile::tempdir().unwrap();
        let (tx, h) = drain();
        let req = request(dir.path().to_path_buf(), vec![comp("false", true)], 2, None);
        let v = run(req, &fake(None, vec![]), tx).await.unwrap();
        let _ = h.await;

        assert!(!v.converged);
        assert_eq!(v.iterations, 2);
        let fb = read_feedback(dir.path());
        assert!(fb.contains("## Iteration 1"));
        assert!(fb.contains("## Iteration 2"));
    }

    #[tokio::test]
    async fn verdict_aggregates_cost_and_tokens_across_turns() {
        let dir = tempfile::tempdir().unwrap();
        let (tx, h) = drain();
        // Sensor never green, no judge → exactly one coder turn per iteration.
        let req = request(dir.path().to_path_buf(), vec![comp("false", true)], 3, None);
        let v = run(req, &fake(None, vec![]), tx).await.unwrap();
        let _ = h.await;

        assert_eq!(v.iterations, 3);
        // 3 coder turns, each reporting TOK_PER_TURN — exact, so no float compare.
        assert_eq!(v.tokens, Some(3 * TOK_PER_TURN));
        assert!(v.cost_usd.is_some());
    }

    #[tokio::test]
    async fn converges_after_correction() {
        let dir = tempfile::tempdir().unwrap();
        let (tx, h) = drain();
        // Sensor passes once `marker` exists; the fake creates it on coder call 2.
        let req = request(
            dir.path().to_path_buf(),
            vec![comp("test -f marker", true)],
            5,
            None,
        );
        let v = run(req, &fake(Some(2), vec![]), tx).await.unwrap();
        let _ = h.await;

        assert!(v.converged);
        assert_eq!(v.iterations, 2);
        let fb = read_feedback(dir.path());
        assert!(fb.contains("## Iteration 1")); // iter 1 failed → recorded
        assert!(!fb.contains("## Iteration 2")); // iter 2 converged → not recorded
    }

    #[tokio::test]
    async fn judge_blocking_finding_vetoes_then_clears() {
        let dir = tempfile::tempdir().unwrap();
        let (tx, h) = drain();
        // Gate is green throughout; the judge blocks on iteration 1, clears on 2.
        let req = request(
            dir.path().to_path_buf(),
            vec![comp("true", true)],
            3,
            Some(Judge::default()),
        );
        let responses = vec![
            "[{\"severity\":\"blocking\",\"message\":\"fix the edge case\"}]",
            "[]",
        ];
        let v = run(req, &fake(None, responses), tx).await.unwrap();
        let _ = h.await;

        assert!(v.converged);
        assert_eq!(v.iterations, 2); // gate green, but the veto cost one more pass
        let fb = read_feedback(dir.path());
        assert!(fb.contains("Judge findings"));
        assert!(fb.contains("fix the edge case"));
    }

    #[tokio::test]
    async fn judge_veto_can_exhaust_budget() {
        let dir = tempfile::tempdir().unwrap();
        let (tx, h) = drain();
        let req = request(
            dir.path().to_path_buf(),
            vec![comp("true", true)],
            2,
            Some(Judge::default()),
        );
        // One response, reused every call: the judge never relents.
        let v = run(
            req,
            &fake(
                None,
                vec!["[{\"severity\":\"blocking\",\"message\":\"nope\"}]"],
            ),
            tx,
        )
        .await
        .unwrap();
        let _ = h.await;

        assert!(!v.converged);
        assert_eq!(v.iterations, 2);
        assert!(v.judge.unwrap().has_blocking());
    }

    #[tokio::test]
    async fn judge_nits_do_not_block() {
        let dir = tempfile::tempdir().unwrap();
        let (tx, h) = drain();
        let req = request(
            dir.path().to_path_buf(),
            vec![comp("true", true)],
            3,
            Some(Judge::default()),
        );
        let v = run(
            req,
            &fake(
                None,
                vec!["[{\"severity\":\"nit\",\"message\":\"rename this\"}]"],
            ),
            tx,
        )
        .await
        .unwrap();
        let _ = h.await;

        assert!(v.converged);
        assert_eq!(v.iterations, 1); // nits are advisory — they don't veto
        let judge = v.judge.unwrap();
        assert_eq!(judge.nit_count(), 1);
        assert!(!judge.has_blocking());
    }

    #[test]
    fn convergence_rule() {
        let pass_auth = outcome("a", true, true);
        let fail_auth = outcome("c", true, false);
        let fail_adv = outcome("b", false, false);

        // Authoritative green, advisory red, no judge → converged.
        assert!(converged(&[pass_auth.clone(), fail_adv], None));
        // A failing authoritative sensor → not converged.
        assert!(!converged(&[pass_auth.clone(), fail_auth], None));

        let blocking = JudgeReport {
            findings: vec![Finding {
                severity: Severity::Blocking,
                file: None,
                line: None,
                message: "x".into(),
            }],
            parse_error: None,
        };
        let nit = JudgeReport {
            findings: vec![Finding {
                severity: Severity::Nit,
                file: None,
                line: None,
                message: "y".into(),
            }],
            parse_error: None,
        };
        // Green gate but a blocking finding → vetoed.
        assert!(!converged(
            std::slice::from_ref(&pass_auth),
            Some(&blocking)
        ));
        // Green gate + only nits → converged.
        assert!(converged(std::slice::from_ref(&pass_auth), Some(&nit)));
    }

    #[test]
    fn prompt_carries_spec_and_guards() {
        let p = build_coder_prompt("SPECTEXT", Path::new("/tmp/FEEDBACK.md"), &[]);
        assert!(p.contains("SPECTEXT"));
        assert!(p.contains("FEEDBACK.md"));
        assert!(p.contains("Do NOT git commit"));
    }

    #[test]
    fn prompt_prepends_guides_before_the_spec() {
        let guides = vec![Guide::Inline("use snake_case".into())];
        let p = build_coder_prompt("SPECTEXT", Path::new("/tmp/FEEDBACK.md"), &guides);
        assert!(p.contains("use snake_case"));
        // Feedforward: guides land ahead of the task.
        assert!(p.find("use snake_case").unwrap() < p.find("SPECTEXT").unwrap());
    }
}
