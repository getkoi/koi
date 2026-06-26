//! anubis — a configurable self-correction loop. Given a spec, a set of sensors,
//! guides, and a budget, it drives a coding agent to converge a working tree to
//! "green", then returns a verdict. Junji-agnostic and callable on any repo
//! (ADR-0006); it commits nothing and marks nothing — "done" is the caller's word.
//!
//! Like the junji supervisor, this crate is **thin**: all engineering intelligence
//! lives in the agent (and, from P3, the judge), never here. See CONTEXT.md.
//!
//! P2 scope: the loop + computational sensors. The judge (P3) and guide injection
//! (P4) land later; their seams (`Sensor`'s enum, the `guides` parameter) are in
//! place so this signature does not churn.

use acp_connector::{AgentConnector, PermissionMode, ProgressEvent, TurnRequest};
use anyhow::Result;
use std::path::Path;
use std::path::PathBuf;
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

mod feedback;
mod guide;
mod sensor;
mod verdict;

pub use guide::Guide;
pub use sensor::{ComputationalSensor, Sensor, SensorOutcome};
pub use verdict::{Budget, Verdict};

/// Everything the loop needs for a run. The connector is injected separately so
/// the loop stays testable (a fake connector drives the unit tests).
#[derive(Debug, Clone)]
pub struct LoopRequest {
    /// Repo the agent works in (also where `FEEDBACK.md` is written).
    pub repo: PathBuf,
    /// Agent to drive (`claude` | `cursor`), passed through to the connector.
    pub agent: String,
    /// Desired model id (opaque); `None` ⇒ the agent's default.
    pub model: Option<String>,
    /// The task to converge toward (caller-supplied, opaque to anubis).
    pub spec: String,
    /// Checks run after each iteration; authoritative ones gate convergence.
    pub sensors: Vec<Sensor>,
    /// Feedforward context (wired in P4; accepted now to fix the signature).
    pub guides: Vec<Guide>,
    /// The loop bound.
    pub budget: Budget,
}

/// What the loop streams to a consumer (the bin's printer, or — in P5 — junji).
#[derive(Debug, Clone)]
pub enum LoopEvent {
    IterationStarted {
        n: u32,
        max: u32,
    },
    /// Forwarded from the coder turn.
    Progress(ProgressEvent),
    SensorResult(SensorOutcome),
}

/// Run the loop: coder turn → sense → (if not green) record feedback → repeat,
/// until all authoritative sensors pass (`converged`) or the budget is spent
/// (`not-converged`). Anubis writes only `FEEDBACK.md`; it makes no commit and
/// marks nothing.
pub async fn run(
    req: LoopRequest,
    connector: &dyn AgentConnector,
    events: UnboundedSender<LoopEvent>,
) -> Result<Verdict> {
    let feedback_path = req.repo.join(feedback::FILENAME);
    feedback::init(&feedback_path)?;
    // Absolute path for the prompt: the agent runs with cwd = repo, which may
    // differ from ours, and the file already exists so canonicalize resolves.
    let feedback_abs =
        std::fs::canonicalize(&feedback_path).unwrap_or_else(|_| feedback_path.clone());

    let mut last: Vec<SensorOutcome> = Vec::new();
    let mut ran = 0u32;

    for n in 1..=req.budget.max_iters {
        ran = n;
        let _ = events.send(LoopEvent::IterationStarted {
            n,
            max: req.budget.max_iters,
        });

        // Coder turn — a fresh agent that rehydrates from the tree + spec +
        // FEEDBACK.md. ApproveAll: it must be free to edit files unattended.
        let prompt = build_coder_prompt(&req.spec, &feedback_abs, &req.guides);
        let turn = TurnRequest {
            repo: req.repo.clone(),
            agent: req.agent.clone(),
            model: req.model.clone(),
            prompt,
            permission: PermissionMode::ApproveAll,
        };
        let (ptx, mut prx) = unbounded_channel::<ProgressEvent>();
        let fwd = {
            let events = events.clone();
            tokio::spawn(async move {
                while let Some(ev) = prx.recv().await {
                    let _ = events.send(LoopEvent::Progress(ev));
                }
            })
        };
        connector.run_turn(turn, ptx).await?;
        let _ = fwd.await;

        // Sense — run every sensor against the tree.
        let mut outcomes = Vec::with_capacity(req.sensors.len());
        for s in &req.sensors {
            let outcome = match s {
                Sensor::Computational(c) => c.sense(&req.repo).await?,
            };
            let _ = events.send(LoopEvent::SensorResult(outcome.clone()));
            outcomes.push(outcome);
        }

        if is_converged(&outcomes) {
            return Ok(Verdict {
                converged: true,
                iterations: n,
                sensors: outcomes,
            });
        }

        // Not converged — record failing checks for the next iteration's coder.
        let failing: Vec<&SensorOutcome> = outcomes.iter().filter(|o| !o.passed).collect();
        feedback::append_iteration(&feedback_path, n, &failing)?;
        last = outcomes;
    }

    Ok(Verdict {
        converged: false,
        iterations: ran,
        sensors: last,
    })
}

/// Converged ⇔ every authoritative sensor passed. Advisory sensors drive
/// correction (their failures land in FEEDBACK.md) but do not gate convergence.
fn is_converged(outcomes: &[SensorOutcome]) -> bool {
    outcomes
        .iter()
        .filter(|o| o.authoritative)
        .all(|o| o.passed)
}

/// The coder prompt: the spec, a pointer to the feedback thread, and the two
/// invariants anubis enforces by instruction (it commits nothing; it is the sole
/// writer of FEEDBACK.md). Guides are prepended in P4.
fn build_coder_prompt(spec: &str, feedback_abs: &Path, guides: &[Guide]) -> String {
    // Feedforward guides are injected here in P4; accepted now to fix the API.
    let _ = guides;
    format!(
        "You are converging a working tree to pass a set of automated checks.\n\n\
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

    /// A connector that runs no real agent. Counts turns and, optionally, writes a
    /// `marker` file on a chosen turn so a sensor can flip from red to green.
    struct FakeConnector {
        turns: Arc<AtomicU32>,
        marker_on_turn: Option<u32>,
    }

    #[async_trait]
    impl AgentConnector for FakeConnector {
        async fn run_turn(
            &self,
            req: TurnRequest,
            _events: UnboundedSender<ProgressEvent>,
        ) -> Result<TurnSummary> {
            let t = self.turns.fetch_add(1, Ordering::SeqCst) + 1;
            if Some(t) == self.marker_on_turn {
                std::fs::write(req.repo.join("marker"), "ok")?;
            }
            Ok(TurnSummary::default())
        }
    }

    fn fake(marker_on_turn: Option<u32>) -> FakeConnector {
        FakeConnector {
            turns: Arc::new(AtomicU32::new(0)),
            marker_on_turn,
        }
    }

    fn comp(command: &str, authoritative: bool) -> Sensor {
        Sensor::Computational(ComputationalSensor {
            name: command.into(),
            command: command.into(),
            authoritative,
        })
    }

    fn request(repo: PathBuf, sensors: Vec<Sensor>, max_iters: u32) -> LoopRequest {
        LoopRequest {
            repo,
            agent: "fake".into(),
            model: None,
            spec: "do the task".into(),
            sensors,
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

    #[tokio::test]
    async fn converges_immediately_when_sensor_green() {
        let dir = tempfile::tempdir().unwrap();
        let (tx, h) = drain();
        let req = request(dir.path().to_path_buf(), vec![comp("true", true)], 3);
        let v = run(req, &fake(None), tx).await.unwrap();
        let _ = h.await;

        assert!(v.converged);
        assert_eq!(v.iterations, 1);
        let fb = std::fs::read_to_string(dir.path().join("FEEDBACK.md")).unwrap();
        assert!(fb.contains("anubis feedback"));
        assert!(!fb.contains("## Iteration")); // nothing failed, nothing recorded
    }

    #[tokio::test]
    async fn exhausts_budget_when_sensor_stays_red() {
        let dir = tempfile::tempdir().unwrap();
        let (tx, h) = drain();
        let req = request(dir.path().to_path_buf(), vec![comp("false", true)], 2);
        let v = run(req, &fake(None), tx).await.unwrap();
        let _ = h.await;

        assert!(!v.converged);
        assert_eq!(v.iterations, 2);
        let fb = std::fs::read_to_string(dir.path().join("FEEDBACK.md")).unwrap();
        assert!(fb.contains("## Iteration 1"));
        assert!(fb.contains("## Iteration 2"));
    }

    #[tokio::test]
    async fn converges_after_correction() {
        let dir = tempfile::tempdir().unwrap();
        let (tx, h) = drain();
        // Sensor passes once `marker` exists; the fake creates it on turn 2.
        let req = request(
            dir.path().to_path_buf(),
            vec![comp("test -f marker", true)],
            5,
        );
        let v = run(req, &fake(Some(2)), tx).await.unwrap();
        let _ = h.await;

        assert!(v.converged);
        assert_eq!(v.iterations, 2);
        let fb = std::fs::read_to_string(dir.path().join("FEEDBACK.md")).unwrap();
        assert!(fb.contains("## Iteration 1")); // iter 1 failed → recorded
        assert!(!fb.contains("## Iteration 2")); // iter 2 converged → not recorded
    }

    #[test]
    fn convergence_ignores_advisory_sensors() {
        let pass_auth = SensorOutcome {
            name: "a".into(),
            authoritative: true,
            passed: true,
            code: Some(0),
            output_tail: String::new(),
        };
        let fail_adv = SensorOutcome {
            name: "b".into(),
            authoritative: false,
            passed: false,
            code: Some(1),
            output_tail: String::new(),
        };
        let fail_auth = SensorOutcome {
            authoritative: true,
            ..fail_adv.clone()
        };
        assert!(is_converged(&[pass_auth.clone(), fail_adv]));
        assert!(!is_converged(&[pass_auth, fail_auth]));
    }

    #[test]
    fn prompt_carries_spec_and_guards() {
        let p = build_coder_prompt("SPECTEXT", Path::new("/tmp/FEEDBACK.md"), &[]);
        assert!(p.contains("SPECTEXT"));
        assert!(p.contains("FEEDBACK.md"));
        assert!(p.contains("Do NOT git commit"));
    }
}
