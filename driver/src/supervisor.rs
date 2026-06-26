//! The supervisor — the §9 control loop, factored so both the headless runner
//! and the TUI drive the same per-phase logic (`step_once`) at their own pace.
//!
//! `step_once` runs exactly one pending phase and verifies the on-disk contract
//! (phase ✅ + new commit + gate green). Pacing, the auto/step toggle, and gated
//! approval are the *caller's* job — `run` (headless) and `drive` (interactive).
//!
//! The supervisor carries NO knowledge of what the code should be. The connector
//! runs the agent; git + the gate decide "done".

use crate::config::RunConfig;
use crate::connector::{AgentConnector, PhaseRequest, ProgressEvent};
use crate::domain::RunRecord;
use crate::{gate, ledger, vcs, worklog};
use anyhow::Result;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

/// Terminal result of a whole run.
#[derive(Debug, Clone)]
pub enum Outcome {
    Complete,
    Halt(String),
    Advanced(String),
}

/// Events streamed to a consumer (headless printer or the TUI).
#[derive(Debug, Clone)]
pub enum SupervisorEvent {
    Log(String),
    ModeChanged {
        auto: bool,
    },
    AwaitingAdvance,
    AwaitingGated {
        id: String,
        title: String,
    },
    PhaseStarted {
        id: String,
        title: String,
    },
    Progress(ProgressEvent),
    PhaseVerified {
        id: String,
        gate_passed: bool,
        advanced: bool,
        commit_made: bool,
        cost_usd: Option<f64>,
        tokens: Option<u64>,
    },
    Halted(String),
    Completed,
}

/// Commands from a consumer (the TUI) into the interactive `drive` loop.
#[derive(Debug, Clone)]
pub enum Control {
    /// Run one phase (step mode).
    Proceed,
    /// Flip between auto and step.
    ToggleAuto,
    /// Run the pending gated phase (human go-ahead).
    ApproveGated,
    /// Kill the in-flight phase; leave it pending (a fresh run can retry it).
    Abort,
    Quit,
}

/// State threaded across `step_once` calls (the liveness/stall guard).
#[derive(Default)]
pub struct LoopState {
    stalled_phase: Option<String>,
}

/// Result of one `step_once`.
pub enum StepResult {
    Advanced(String),
    /// Not marked done, but retryable once in a fresh run.
    Retry,
    /// Next pending phase is 🔒 gated and `allow_gated` was false.
    GatedPending {
        id: String,
        title: String,
    },
    /// No pending phases remain.
    Complete,
    /// Broken contract or exhausted retry — needs a human.
    Halt(String),
}

pub struct Supervisor {
    pub cfg: RunConfig,
    pub connector: Box<dyn AgentConnector>,
}

impl Supervisor {
    pub fn new(cfg: RunConfig, connector: Box<dyn AgentConnector>) -> Self {
        Self { cfg, connector }
    }

    /// Run the next pending phase once and verify it. Emits per-phase events
    /// (`PhaseStarted` / `Progress` / `PhaseVerified`) on `tx`; lifecycle events
    /// are the caller's responsibility.
    pub async fn step_once(
        &self,
        st: &mut LoopState,
        allow_gated: bool,
        tx: &UnboundedSender<SupervisorEvent>,
    ) -> Result<StepResult> {
        let phases = worklog::parse(&self.cfg.worklog_path())?;
        let Some(next) = worklog::first_pending(&phases).cloned() else {
            return Ok(StepResult::Complete);
        };

        if next.gated && !allow_gated {
            return Ok(StepResult::GatedPending {
                id: next.id,
                title: next.title,
            });
        }

        let head_before = vcs::head(&self.cfg.repo).await?;
        let _ = tx.send(SupervisorEvent::PhaseStarted {
            id: next.id.clone(),
            title: next.title.clone(),
        });

        // Run the phase, forwarding ProgressEvents to the consumer.
        let summary = {
            let (ptx, mut prx) = unbounded_channel::<ProgressEvent>();
            let fwd = {
                let tx = tx.clone();
                tokio::spawn(async move {
                    while let Some(ev) = prx.recv().await {
                        let _ = tx.send(SupervisorEvent::Progress(ev));
                    }
                })
            };
            let req = PhaseRequest {
                repo: self.cfg.repo.clone(),
                agent: self.cfg.agent.clone(),
                model: self.cfg.model.clone(),
                prompt: self.cfg.next_task_prompt(),
                permission: self.cfg.permission.clone(),
            };
            let summary = self.connector.run_phase(req, ptx).await?;
            let _ = fwd.await;
            summary
        };

        if summary.is_error {
            return Ok(StepResult::Halt(format!(
                "agent run for {} reported an error",
                next.id
            )));
        }

        // Verify the contract on disk — never trust the agent's self-report.
        let after = worklog::parse(&self.cfg.worklog_path())?;
        let advanced = worklog::is_done(&after, &next.id);
        let head_after = vcs::head(&self.cfg.repo).await?;
        let commit_made = head_after != head_before;
        let gate_outcome = gate::run(&self.cfg.repo, &self.cfg.gate_script()).await?;

        ledger::append(
            &self.cfg.ledger_path(),
            &RunRecord {
                phase: next.id.clone(),
                agent: self.cfg.agent.clone(),
                model: summary.model.clone(),
                session_id: summary.session_id.clone(),
                tokens: summary.tokens,
                cost_usd: summary.cost_usd,
                gate_passed: gate_outcome.passed,
                advanced,
                commit_made,
                head_before,
                head_after,
                ended_at_unix: ledger::now_unix(),
            },
        )?;

        let _ = tx.send(SupervisorEvent::PhaseVerified {
            id: next.id.clone(),
            gate_passed: gate_outcome.passed,
            advanced,
            commit_made,
            cost_usd: summary.cost_usd,
            tokens: summary.tokens,
        });

        if !advanced {
            // Liveness guard: one retry in a fresh run, then halt.
            if st.stalled_phase.as_deref() == Some(next.id.as_str()) {
                return Ok(StepResult::Halt(format!(
                    "phase {} made no progress in 2 runs",
                    next.id
                )));
            }
            st.stalled_phase = Some(next.id.clone());
            let _ = tx.send(SupervisorEvent::Log(format!(
                "phase {} not marked done; retrying once in a fresh run",
                next.id
            )));
            return Ok(StepResult::Retry);
        }
        st.stalled_phase = None;

        if !commit_made {
            return Ok(StepResult::Halt(format!(
                "phase {} marked done but produced no commit",
                next.id
            )));
        }
        if !gate_outcome.passed {
            let last = gate_outcome
                .output_tail
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("");
            return Ok(StepResult::Halt(format!(
                "gate red after phase {} (exit {:?}): {last}",
                next.id, gate_outcome.code
            )));
        }

        Ok(StepResult::Advanced(next.id))
    }

    /// Headless runner. In step mode (`cfg.auto == false`) returns after the
    /// first advanced phase; in auto mode loops until halt/complete.
    pub async fn run(&self, tx: UnboundedSender<SupervisorEvent>) -> Result<Outcome> {
        let mut st = LoopState::default();
        loop {
            match self.step_once(&mut st, false, &tx).await? {
                StepResult::Complete => {
                    let _ = tx.send(SupervisorEvent::Log(consolidate_hint(&self.cfg)));
                    let _ = tx.send(SupervisorEvent::Completed);
                    return Ok(Outcome::Complete);
                }
                StepResult::GatedPending { id, .. } => {
                    let msg = format!("phase {id} is 🔒 gated — needs a human");
                    let _ = tx.send(SupervisorEvent::Halted(msg.clone()));
                    return Ok(Outcome::Halt(msg));
                }
                StepResult::Halt(msg) => {
                    let _ = tx.send(SupervisorEvent::Halted(msg.clone()));
                    return Ok(Outcome::Halt(msg));
                }
                StepResult::Retry => continue,
                StepResult::Advanced(id) => {
                    if !self.cfg.auto {
                        return Ok(Outcome::Advanced(id));
                    }
                }
            }
        }
    }

    /// Interactive runner for the TUI. Consumes `Control` messages to pace the
    /// loop and approve gated phases; emits lifecycle events on `tx`.
    pub async fn drive(
        self,
        mut ctrl_rx: UnboundedReceiver<Control>,
        tx: UnboundedSender<SupervisorEvent>,
        start_auto: bool,
    ) {
        let mut auto = start_auto;
        let mut st = LoopState::default();
        let mut approve_gated = false;
        let mut force_step = false;
        let _ = tx.send(SupervisorEvent::ModeChanged { auto });

        loop {
            if !auto && !force_step {
                let _ = tx.send(SupervisorEvent::AwaitingAdvance);
                // Block until a control that means "go", or quit.
                loop {
                    match ctrl_rx.recv().await {
                        None | Some(Control::Quit) => return,
                        Some(Control::ToggleAuto) => {
                            auto = !auto;
                            let _ = tx.send(SupervisorEvent::ModeChanged { auto });
                            if auto {
                                break;
                            }
                        }
                        Some(Control::ApproveGated) => {
                            approve_gated = true;
                            break;
                        }
                        Some(Control::Proceed) => break,
                        Some(Control::Abort) => {} // nothing running to abort
                    }
                }
            } else if auto {
                // Drain pending controls without blocking.
                loop {
                    match ctrl_rx.try_recv() {
                        Ok(Control::Quit) => return,
                        Ok(Control::ToggleAuto) => {
                            auto = false;
                            let _ = tx.send(SupervisorEvent::ModeChanged { auto });
                        }
                        Ok(Control::ApproveGated) => approve_gated = true,
                        Ok(Control::Proceed) => {}
                        Ok(Control::Abort) => {} // nothing running to abort
                        Err(_) => break,
                    }
                }
                if !auto {
                    continue;
                }
            }
            force_step = false;

            // Run one phase, but stay responsive to abort/quit/toggle while it runs.
            // Dropping the `step` future cancels `run_phase`, whose child is spawned
            // with `kill_on_drop`, so the agent process is actually killed.
            let step = self.step_once(&mut st, approve_gated, &tx);
            tokio::pin!(step);
            let res = loop {
                tokio::select! {
                    done = &mut step => break Some(done),
                    ctrl = ctrl_rx.recv() => match ctrl {
                        None | Some(Control::Quit) => return, // drop `step` ⇒ kill the agent
                        Some(Control::Abort) => break None,   // same kill; leave the phase pending
                        Some(Control::ToggleAuto) => {
                            auto = !auto;
                            let _ = tx.send(SupervisorEvent::ModeChanged { auto });
                        }
                        Some(Control::Proceed) | Some(Control::ApproveGated) => {} // no-op mid-run
                    },
                }
            };
            approve_gated = false;

            let Some(res) = res else {
                let _ = tx.send(SupervisorEvent::Log(
                    "aborted — phase left pending; [space] re-runs it fresh".to_string(),
                ));
                auto = false;
                continue;
            };

            match res {
                Err(e) => {
                    let _ = tx.send(SupervisorEvent::Halted(format!("error: {e}")));
                    auto = false;
                }
                Ok(StepResult::Complete) => {
                    let _ = tx.send(SupervisorEvent::Log(consolidate_hint(&self.cfg)));
                    let _ = tx.send(SupervisorEvent::Completed);
                    return;
                }
                Ok(StepResult::Halt(m)) => {
                    let _ = tx.send(SupervisorEvent::Halted(m));
                    auto = false;
                }
                Ok(StepResult::Retry) => force_step = true,
                Ok(StepResult::GatedPending { id, title }) => {
                    let _ = tx.send(SupervisorEvent::AwaitingGated { id, title });
                    auto = false;
                }
                Ok(StepResult::Advanced(_)) => {}
            }
        }
    }
}

/// The actionable next step once every phase is done. `consolidate` is now
/// destructive (it removes the working folder), so we surface the command for a
/// human instead of auto-running it.
fn consolidate_hint(cfg: &RunConfig) -> String {
    format!(
        "all phases ✅ — finalize with `/junji consolidate` on {} \
         (collapses the working folder into the deliverable spec and removes it; \
         git history is the archive)",
        cfg.working_folder.display()
    )
}
