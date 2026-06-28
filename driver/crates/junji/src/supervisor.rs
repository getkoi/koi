//! The supervisor — the §9 control loop, factored so both the headless runner
//! and the TUI drive the same per-phase logic (`step_once`).
//!
//! `step_once` runs exactly one pending phase and verifies the on-disk contract
//! (phase ✅ + new commit + gate green + a clean tree). The run is autonomous: `run` (headless)
//! and `drive` (the TUI) both loop it until a halt condition. Whether to stop
//! after one phase (`--once`) and whether to proceed through 🔒 gated phases
//! (`--allow-gated`) come from the config; the only live controls are the abort
//! and quit escape hatches.
//!
//! The supervisor carries NO knowledge of what the code should be. The connector
//! runs the agent; git + the gate decide "done".

use crate::config::RunConfig;
use crate::domain::{Act, RunRecord, SessionRecord};
use crate::{anubis_flow, gate, ledger, sessions, vcs, worklog};
use acp_connector::{AgentConnector, ProgressEvent, TurnRequest, TurnSummary};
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
///
/// Two layers share this channel. **Lifecycle** events mark where the run is —
/// `PhaseStarted`, `ActStarted`, `IterationStarted`, `SensorResult`,
/// `JudgeReviewed`, `PhaseVerified` — and let a consumer attribute everything else
/// to its phase → act → iteration context (ADR-0008). `Progress` carries the
/// connector's normalized agent output (text, tool calls, file edits) — a
/// *progress event*, deliberately distinct from a lifecycle event.
#[derive(Debug, Clone)]
pub enum SupervisorEvent {
    Log(String),
    PhaseStarted {
        id: String,
        title: String,
    },
    /// A new anubis act began (Plan / Build / Seal). Only the anubis flow emits these.
    ActStarted {
        act: Act,
    },
    /// A new anubis Build iteration began (`n` of `max`). Build act only.
    IterationStarted {
        n: u32,
        max: u32,
    },
    /// One anubis sensor's verdict for the current iteration (the gate, the judge…).
    SensorResult {
        name: String,
        passed: bool,
    },
    /// The anubis judge reviewed this iteration: `blocking` vetoes, `nits` advisory.
    JudgeReviewed {
        blocking: usize,
        nits: usize,
    },
    /// A turn finished and was recorded as a session — Plan / Seal / single-turn, or a
    /// Build coder/judge turn. Carries the durable `SessionRecord` (already appended to
    /// `sessions.jsonl`) so the TUI's sessions view shows every turn live (ADR-0009).
    SessionRecorded(SessionRecord),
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

/// Commands from a consumer (the TUI) into the `drive` loop. Both are escape
/// hatches — there is no pacing to control.
#[derive(Debug, Clone)]
pub enum Control {
    /// Kill the in-flight phase and halt the run for inspection.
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
            return Ok(StepResult::GatedPending { id: next.id });
        }

        // The gate is the authoritative sensor and a precondition for every phase:
        // when its script is absent `bash` exits 127, the gate fails closed, and no
        // agent turn can make it green — the coder cannot infer the project's
        // verification bar. Halt before spending a turn (and, under `flow: anubis`,
        // before the Build loop burns its whole budget logging exit-127 each pass)
        // rather than discovering it after. Mirrors `doctor`'s gate check.
        if let Some(reason) = missing_gate_halt(&self.cfg) {
            return Ok(StepResult::Halt(reason));
        }

        let head_before = vcs::head(&self.cfg.repo).await?;
        let _ = tx.send(SupervisorEvent::PhaseStarted {
            id: next.id.clone(),
            title: next.title.clone(),
        });

        // Produce the work: the anubis 3-act flow (flow: anubis) or a single turn.
        let summary = if let Some(anubis) = &self.cfg.anubis {
            match anubis_flow::run(&self.cfg, self.connector.as_ref(), &next, anubis, tx).await? {
                anubis_flow::ActsOutcome::Sealed(summary) => summary,
                anubis_flow::ActsOutcome::BuildHalted { reason, summary } => {
                    // Record what the non-converging build spent before halting. This
                    // path returns before the ledger append below, so without it the
                    // cost (often several turns) would vanish. The contract is broken
                    // by definition — not advanced, no commit, gate not green — and
                    // re-running the gate here would only repeat anubis's own sense.
                    let after = worklog::parse(&self.cfg.worklog_path())?;
                    let advanced = worklog::is_done(&after, &next.id);
                    let head_after = vcs::head(&self.cfg.repo).await?;
                    let commit_made = head_after != head_before;
                    self.append_ledger(
                        &next.id,
                        &summary,
                        false,
                        advanced,
                        commit_made,
                        head_before,
                        head_after,
                    )?;
                    return Ok(StepResult::Halt(reason));
                }
            }
        } else {
            // Single agent turn, forwarding ProgressEvents to the consumer.
            let (ptx, mut prx) = unbounded_channel::<ProgressEvent>();
            let fwd = {
                let tx = tx.clone();
                tokio::spawn(async move {
                    while let Some(ev) = prx.recv().await {
                        let _ = tx.send(SupervisorEvent::Progress(ev));
                    }
                })
            };
            let req = TurnRequest {
                repo: self.cfg.repo.clone(),
                agent: self.cfg.agent.clone(),
                model: self.cfg.model.clone(),
                effort: self.cfg.effort.clone(),
                prompt: self.cfg.next_task_prompt(),
                permission: self.cfg.permission.clone(),
            };
            let summary = self.connector.run_turn(req, ptx).await?;
            let _ = fwd.await;
            // The single-turn flow: the phase is one turn, so one session (no act).
            sessions::record(
                &self.cfg.sessions_path(),
                tx,
                &next.id,
                &self.cfg.agent,
                None,
                None,
                None,
                &summary,
            );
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

        self.append_ledger(
            &next.id,
            &summary,
            gate_outcome.passed,
            advanced,
            commit_made,
            head_before,
            head_after,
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

        // The deliverable must be *committed*, not merely present in the working
        // tree — otherwise a commit that omits it still satisfies commit_made and a
        // green gate (the gate reads the tree). Exclude the driver's own ledger,
        // which is appended above and is not the agent's to commit.
        let ledger_rel = ledger_rel_to_repo(&self.cfg);
        let dirty: Vec<String> = vcs::dirty_paths(&self.cfg.repo)
            .await?
            .into_iter()
            .filter(|p| ledger_rel.as_deref() != Some(p.as_str()))
            .collect();
        if !dirty.is_empty() {
            return Ok(StepResult::Halt(format!(
                "phase {} left uncommitted changes ({}) — the work must be committed, \
                 not left in the working tree",
                next.id,
                dirty.join(", ")
            )));
        }

        Ok(StepResult::Advanced(next.id))
    }

    /// Append one phase's ledger row — the durable audit line (cost, tokens, gate,
    /// commit). Called from both the normal verify path and the anubis build-halt
    /// path, so a halted phase's cost is recorded too, never silently dropped.
    #[allow(clippy::too_many_arguments)]
    fn append_ledger(
        &self,
        phase_id: &str,
        summary: &TurnSummary,
        gate_passed: bool,
        advanced: bool,
        commit_made: bool,
        head_before: Option<String>,
        head_after: Option<String>,
    ) -> Result<()> {
        ledger::append(
            &self.cfg.ledger_path(),
            &RunRecord {
                phase: phase_id.to_string(),
                agent: self.cfg.agent.clone(),
                model: summary.model.clone(),
                session_id: summary.session_id.clone(),
                tokens: summary.tokens,
                context_size: summary.context_size,
                cost_usd: summary.cost_usd,
                gate_passed,
                advanced,
                commit_made,
                head_before,
                head_after,
                ended_at_unix: ledger::now_unix(),
            },
        )
    }

    /// Headless runner. Loops until a halt/complete condition; with `--once`
    /// (`cfg.run_once`) returns after the first advanced phase instead.
    pub async fn run(&self, tx: UnboundedSender<SupervisorEvent>) -> Result<Outcome> {
        let mut st = LoopState::default();
        loop {
            match self.step_once(&mut st, self.cfg.allow_gated, &tx).await? {
                StepResult::Complete => {
                    let _ = tx.send(SupervisorEvent::Log(consolidate_hint(&self.cfg)));
                    let _ = tx.send(SupervisorEvent::Completed);
                    return Ok(Outcome::Complete);
                }
                StepResult::GatedPending { id } => {
                    let msg =
                        format!("phase {id} is 🔒 gated — relaunch with --allow-gated to run it");
                    let _ = tx.send(SupervisorEvent::Halted(msg.clone()));
                    return Ok(Outcome::Halt(msg));
                }
                StepResult::Halt(msg) => {
                    let _ = tx.send(SupervisorEvent::Halted(msg.clone()));
                    return Ok(Outcome::Halt(msg));
                }
                StepResult::Retry => continue,
                StepResult::Advanced(id) => {
                    if self.cfg.run_once {
                        return Ok(Outcome::Advanced(id));
                    }
                }
            }
        }
    }

    /// Interactive runner for the TUI. Runs phases back to back with no pacing,
    /// staying responsive to abort/quit while a phase is in flight. Returns on
    /// the first terminal result (complete / halt / gated-without-`--allow-gated`
    /// / abort), leaving the TUI open for inspection; emits lifecycle events on
    /// `tx`.
    pub async fn drive(
        self,
        mut ctrl_rx: UnboundedReceiver<Control>,
        tx: UnboundedSender<SupervisorEvent>,
    ) {
        let mut st = LoopState::default();

        loop {
            // Run one phase, staying responsive to abort/quit while it runs.
            // Dropping the `step` future cancels `run_turn`, whose child is spawned
            // with `kill_on_drop`, so the agent process is actually killed.
            let step = self.step_once(&mut st, self.cfg.allow_gated, &tx);
            tokio::pin!(step);
            let res = tokio::select! {
                done = &mut step => Some(done),
                ctrl = ctrl_rx.recv() => match ctrl {
                    None | Some(Control::Quit) => return, // drop `step` ⇒ kill the agent
                    Some(Control::Abort) => None,         // same kill; then halt below
                },
            };

            let Some(res) = res else {
                let _ = tx.send(SupervisorEvent::Halted(
                    "aborted — in-flight phase killed; [q] to quit".to_string(),
                ));
                return;
            };

            match res {
                Err(e) => {
                    let _ = tx.send(SupervisorEvent::Halted(format!("error: {e}")));
                    return;
                }
                Ok(StepResult::Complete) => {
                    let _ = tx.send(SupervisorEvent::Log(consolidate_hint(&self.cfg)));
                    let _ = tx.send(SupervisorEvent::Completed);
                    return;
                }
                Ok(StepResult::Halt(m)) => {
                    let _ = tx.send(SupervisorEvent::Halted(m));
                    return;
                }
                Ok(StepResult::GatedPending { id }) => {
                    let _ = tx.send(SupervisorEvent::Halted(format!(
                        "phase {id} is 🔒 gated — relaunch with --allow-gated to run it"
                    )));
                    return;
                }
                Ok(StepResult::Retry) => continue,
                Ok(StepResult::Advanced(id)) => {
                    if self.cfg.run_once {
                        let _ = tx.send(SupervisorEvent::Log(format!(
                            "ran one phase ({id}); stopping (--once) — [q] to quit"
                        )));
                        return;
                    }
                }
            }
        }
    }
}

/// Precondition for running any phase: the gate script must exist. It's the
/// authoritative sensor (the verification bar — commands that exit 0 ⇒ pass) and
/// fails closed when absent, so no phase could pass anyway. Returns the halt
/// reason when it's missing, else `None`.
fn missing_gate_halt(cfg: &RunConfig) -> Option<String> {
    let gate = cfg.gate_script();
    (!gate.is_file()).then(|| {
        format!(
            "no gate script at {} — create it before running: it's the verification bar \
             (the commands that must all exit 0 ⇒ pass) and the authoritative check every phase \
             must clear. Absent, it fails closed: no phase can pass and no agent turn can infer it.",
            gate.display()
        )
    })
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

/// The ledger's path relative to the repo root (forward-slashed), so the
/// "uncommitted changes" check can exclude the driver's own append. `None` when it
/// can't be resolved or lives outside the repo (git won't report it then anyway).
fn ledger_rel_to_repo(cfg: &RunConfig) -> Option<String> {
    let repo = std::fs::canonicalize(&cfg.repo).ok()?;
    let ledger = std::fs::canonicalize(cfg.ledger_path()).ok()?;
    ledger
        .strip_prefix(&repo)
        .ok()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use acp_connector::PermissionMode;
    use std::path::PathBuf;

    fn cfg_with_working_folder(working_folder: PathBuf) -> RunConfig {
        RunConfig {
            repo: PathBuf::from("."),
            working_folder,
            agent: "claude".into(),
            model: None,
            effort: None,
            allow_gated: false,
            run_once: false,
            permission: PermissionMode::default(),
            anubis: None,
        }
    }

    #[test]
    fn missing_gate_halts_with_actionable_reason() {
        let dir = tempfile::tempdir().unwrap();
        // No gate.sh in the working folder — every phase must halt before a turn.
        let reason = missing_gate_halt(&cfg_with_working_folder(dir.path().to_path_buf()))
            .expect("a missing gate must halt the run");
        assert!(reason.contains("no gate script"));
        assert!(reason.contains("gate.sh"));
        assert!(reason.contains("exit 0"));
    }

    #[test]
    fn present_gate_does_not_halt() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("gate.sh"), "#!/usr/bin/env bash\nexit 0\n").unwrap();
        assert!(missing_gate_halt(&cfg_with_working_folder(dir.path().to_path_buf())).is_none());
    }
}
