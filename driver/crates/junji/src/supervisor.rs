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
use crate::domain::{Act, GateOutcome, RecoveryMode, RunRecord, SessionRecord};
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
    /// A recovery turn is underway for a phase that would otherwise halt — `repair`
    /// (commit a left-behind deliverable / tick ✅) or `triage` (adjudicate one more
    /// anubis run). Defined here (ADR-0010) so the attributed TUI stream (ADR-0008)
    /// can surface the last look live. The recovery dispatch (P3/P5) constructs it;
    /// nothing in P2 does, hence `#[allow(dead_code)]` until then.
    #[allow(dead_code)]
    Recovering {
        phase: String,
        mode: RecoveryMode,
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
#[derive(Debug)]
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

/// The on-disk facts gathered after a phase's turn — the raw material the
/// contract check reasons over. Pure data: no I/O, no agent, no clock. The
/// supervisor gathers these (git + worklog + gate), then [`classify`] turns
/// them into a [`Verdict`]. Keeping the decision pure is what makes the contract
/// testable without spawning an agent — the seam the recovery work builds on.
#[derive(Debug)]
pub struct ContractFacts {
    pub phase_id: String,
    /// Phase marked ✅ in the worklog after the turn.
    pub advanced: bool,
    /// HEAD advanced — a new commit exists.
    pub commit_made: bool,
    /// The gate's verdict for this phase.
    pub gate: GateOutcome,
    /// Repo-relative dirty paths, already filtered of driver-owned audit files.
    pub dirty: Vec<String>,
    /// This phase already failed to advance once in a prior fresh run (the
    /// liveness/stall guard's memory).
    pub already_stalled: bool,
}

/// The contract verdict for a finished phase — the pure outcome of [`classify`],
/// which the supervisor maps back to a [`StepResult`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Contract satisfied — the phase is done.
    Advanced,
    /// Not marked done on its first run — retry once in a fresh window.
    Retry,
    /// Broken contract (or exhausted retry) — halt with this reason.
    Halt(String),
}

/// Decide a phase's fate from the on-disk facts — the contract, as a pure
/// function. The check order is load-bearing and mirrors the historical
/// sequence: progress (with the one-retry stall guard) → commit → gate → clean
/// tree. Every non-`Advanced` outcome is a halt or a single retry; nothing here
/// trusts the agent's self-report.
pub fn classify(f: &ContractFacts) -> Verdict {
    if !f.advanced {
        // Liveness guard: the first miss retries once in a fresh run; a second
        // consecutive miss on the same phase is a stall.
        return if f.already_stalled {
            Verdict::Halt(format!("phase {} made no progress in 2 runs", f.phase_id))
        } else {
            Verdict::Retry
        };
    }
    if !f.commit_made {
        return Verdict::Halt(format!(
            "phase {} marked done but produced no commit",
            f.phase_id
        ));
    }
    if !f.gate.passed {
        let last = f
            .gate
            .output_tail
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("");
        return Verdict::Halt(format!(
            "gate red after phase {} (exit {:?}): {last}",
            f.phase_id, f.gate.code
        ));
    }
    if !f.dirty.is_empty() {
        // The deliverable must be *committed*, not merely present in the working
        // tree — a commit that omits it still satisfies commit_made and a green
        // gate (the gate reads the tree).
        return Verdict::Halt(format!(
            "phase {} left uncommitted changes ({}) — the work must be committed, \
             not left in the working tree",
            f.phase_id,
            f.dirty.join(", ")
        ));
    }
    Verdict::Advanced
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

        // Gather the dirty tree, then let the pure contract decide. The driver's
        // own `.junji/*.jsonl` audit logs — the ledger appended just above and the
        // sessions log written mid-turn (ADR-0009) — are excluded: they are the
        // supervisor's own bookkeeping, never the agent's to commit, so they must
        // not read as the phase leaving work uncommitted.
        let wf_rel = working_folder_rel_to_repo(&self.cfg);
        let dirty: Vec<String> = vcs::dirty_paths(&self.cfg.repo)
            .await?
            .into_iter()
            .filter(|p| !is_driver_audit_log(p, wf_rel.as_deref()))
            .collect();

        let facts = ContractFacts {
            phase_id: next.id.clone(),
            advanced,
            commit_made,
            gate: gate_outcome,
            dirty,
            already_stalled: st.stalled_phase.as_deref() == Some(next.id.as_str()),
        };
        match classify(&facts) {
            Verdict::Advanced => {
                st.stalled_phase = None;
                Ok(StepResult::Advanced(next.id))
            }
            Verdict::Retry => {
                st.stalled_phase = Some(next.id.clone());
                let _ = tx.send(SupervisorEvent::Log(format!(
                    "phase {} not marked done; retrying once in a fresh run",
                    next.id
                )));
                Ok(StepResult::Retry)
            }
            Verdict::Halt(reason) => Ok(StepResult::Halt(reason)),
        }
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
                recovery: None,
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

/// The working folder's path relative to the repo root (forward-slashed), so the
/// clean-tree check can recognize the driver's own audit logs living inside it.
/// `None` when it can't be resolved or lives outside the repo (git won't report
/// paths there anyway).
fn working_folder_rel_to_repo(cfg: &RunConfig) -> Option<String> {
    let repo = std::fs::canonicalize(&cfg.repo).ok()?;
    let wf = std::fs::canonicalize(&cfg.working_folder).ok()?;
    wf.strip_prefix(&repo)
        .ok()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
}

/// Is `path` (repo-relative, forward-slashed, as `git status` reports it) a
/// driver-owned audit log — a `.jsonl` file *directly* inside the working folder?
/// Those are the supervisor's own appends — `ledger.jsonl` and the `sessions.jsonl`
/// added in ADR-0009 — written during the turn and never the agent's to commit, so
/// they must not count as a dirty tree. The old check excluded only the ledger;
/// `sessions.jsonl` slipping through was the literal cause of the motivating halt.
/// A nested `.jsonl` or any non-`.jsonl` file still counts as dirty, so a genuinely
/// uncommitted deliverable still halts.
fn is_driver_audit_log(path: &str, working_folder_rel: Option<&str>) -> bool {
    let Some(wf) = working_folder_rel else {
        return false;
    };
    match path
        .strip_prefix(wf)
        .and_then(|rest| rest.strip_prefix('/'))
    {
        // A direct child (no further `/`) and a `.jsonl` ⇒ the driver's audit log.
        Some(name) => !name.contains('/') && name.ends_with(".jsonl"),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RecoveryConfig;
    use acp_connector::PermissionMode;
    use async_trait::async_trait;
    use std::path::{Path, PathBuf};
    use std::process::Stdio;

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
            recovery: RecoveryConfig::default(),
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

    // --- The contract, decided purely: classify() across every branch ---

    fn facts(
        advanced: bool,
        commit_made: bool,
        gate_passed: bool,
        dirty: &[&str],
    ) -> ContractFacts {
        ContractFacts {
            phase_id: "P0".into(),
            advanced,
            commit_made,
            gate: GateOutcome {
                passed: gate_passed,
                code: Some(if gate_passed { 0 } else { 1 }),
                output_tail: if gate_passed {
                    String::new()
                } else {
                    "boom\n".into()
                },
            },
            dirty: dirty.iter().map(|s| s.to_string()).collect(),
            already_stalled: false,
        }
    }

    #[test]
    fn classify_advances_on_a_clean_green_contract() {
        assert_eq!(classify(&facts(true, true, true, &[])), Verdict::Advanced);
    }

    #[test]
    fn classify_retries_a_first_miss_then_halts_on_repeat() {
        let mut f = facts(false, false, true, &[]);
        assert_eq!(classify(&f), Verdict::Retry);
        f.already_stalled = true;
        match classify(&f) {
            Verdict::Halt(m) => assert!(m.contains("made no progress in 2 runs"), "{m}"),
            v => panic!("expected stall halt, got {v:?}"),
        }
    }

    #[test]
    fn classify_halts_when_marked_done_without_a_commit() {
        match classify(&facts(true, false, true, &[])) {
            Verdict::Halt(m) => assert!(m.contains("produced no commit"), "{m}"),
            v => panic!("expected no-commit halt, got {v:?}"),
        }
    }

    #[test]
    fn classify_halts_on_a_red_gate_with_the_last_line() {
        match classify(&facts(true, true, false, &[])) {
            Verdict::Halt(m) => {
                assert!(m.contains("gate red after phase P0"), "{m}");
                assert!(m.contains("boom"), "{m}");
            }
            v => panic!("expected gate-red halt, got {v:?}"),
        }
    }

    #[test]
    fn classify_halts_on_a_dirty_tree_listing_the_paths() {
        match classify(&facts(true, true, true, &["README.md", "src/x.rs"])) {
            Verdict::Halt(m) => {
                assert!(m.contains("left uncommitted changes"), "{m}");
                assert!(m.contains("README.md") && m.contains("src/x.rs"), "{m}");
            }
            v => panic!("expected dirty halt, got {v:?}"),
        }
    }

    // --- The dirty-check exclusion: which paths are the driver's own audit logs ---

    #[test]
    fn driver_audit_logs_excluded_only_when_direct_jsonl_children() {
        let wf = Some(".junji");
        // The driver's own appends — excluded so they never read as uncommitted work.
        assert!(is_driver_audit_log(".junji/sessions.jsonl", wf));
        assert!(is_driver_audit_log(".junji/ledger.jsonl", wf));
        // Still dirty: a non-jsonl working file, a nested jsonl, a source file, a
        // bare root file, and the case where the working folder can't be resolved.
        assert!(!is_driver_audit_log(".junji/WORKLOG.md", wf));
        assert!(!is_driver_audit_log(".junji/phases/p.jsonl", wf));
        assert!(!is_driver_audit_log("src/main.rs", wf));
        assert!(!is_driver_audit_log("sessions.jsonl", wf));
        assert!(!is_driver_audit_log(".junji/sessions.jsonl", None));
    }

    // --- The connector seam: a fake agent drives a whole step_once ---

    type TurnEffect = Box<dyn Fn(&Path) + Send + Sync>;

    /// A connector that runs no real agent: it runs an optional side effect to
    /// simulate the agent's work on the tree, then returns a canned summary. The
    /// reusable seam later recovery phases drive their scenarios through.
    struct FakeConnector {
        effect: TurnEffect,
    }

    impl FakeConnector {
        fn noop() -> Self {
            Self {
                effect: Box::new(|_: &Path| {}),
            }
        }
        fn with_effect(effect: impl Fn(&Path) + Send + Sync + 'static) -> Self {
            Self {
                effect: Box::new(effect),
            }
        }
    }

    #[async_trait]
    impl AgentConnector for FakeConnector {
        async fn run_turn(
            &self,
            req: TurnRequest,
            _events: UnboundedSender<ProgressEvent>,
        ) -> Result<TurnSummary> {
            (self.effect)(&req.repo);
            Ok(TurnSummary::default())
        }
    }

    fn git(repo: &Path, args: &[&str]) {
        let ok = std::process::Command::new("git")
            .args(args)
            .current_dir(repo)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.com")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.com")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?} failed");
    }

    /// A temp git repo with a committed `.junji/` working folder holding one
    /// pending phase and a passing gate. Keep the returned TempDir alive.
    fn setup_repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path();
        git(repo, &["init", "-q"]);
        let wf = repo.join(".junji");
        std::fs::create_dir_all(&wf).unwrap();
        std::fs::write(wf.join("WORKLOG.md"), "### ⬜ P0 — Test phase\n").unwrap();
        std::fs::write(wf.join("gate.sh"), "#!/usr/bin/env bash\nexit 0\n").unwrap();
        git(repo, &["add", "-A"]);
        git(repo, &["commit", "-q", "-m", "init"]);
        dir
    }

    fn cfg_in_repo(repo: &Path) -> RunConfig {
        RunConfig {
            repo: repo.to_path_buf(),
            working_folder: repo.join(".junji"),
            agent: "claude".into(),
            model: None,
            effort: None,
            allow_gated: false,
            run_once: false,
            permission: PermissionMode::default(),
            anubis: None,
            recovery: RecoveryConfig::default(),
        }
    }

    #[tokio::test]
    async fn step_once_drives_through_classify_retry_then_stall() {
        let dir = setup_repo();
        let sup = Supervisor::new(cfg_in_repo(dir.path()), Box::new(FakeConnector::noop()));
        let (tx, _rx) = unbounded_channel::<SupervisorEvent>();
        let mut st = LoopState::default();

        // A no-op turn leaves P0 pending → first run retries, second run stalls.
        assert!(matches!(
            sup.step_once(&mut st, false, &tx).await.unwrap(),
            StepResult::Retry
        ));
        match sup.step_once(&mut st, false, &tx).await.unwrap() {
            StepResult::Halt(m) => assert!(m.contains("made no progress in 2 runs"), "{m}"),
            r => panic!("expected stall halt, got {r:?}"),
        }
    }

    #[tokio::test]
    async fn step_once_halts_when_the_agent_marks_done_without_committing() {
        let dir = setup_repo();
        // The "agent" marks P0 done in the worklog but makes no commit.
        let sup = Supervisor::new(
            cfg_in_repo(dir.path()),
            Box::new(FakeConnector::with_effect(|repo| {
                let wl = repo.join(".junji/WORKLOG.md");
                let done = std::fs::read_to_string(&wl).unwrap().replace('⬜', "✅");
                std::fs::write(&wl, done).unwrap();
            })),
        );
        let (tx, _rx) = unbounded_channel::<SupervisorEvent>();
        let mut st = LoopState::default();

        match sup.step_once(&mut st, false, &tx).await.unwrap() {
            StepResult::Halt(m) => assert!(m.contains("produced no commit"), "{m}"),
            r => panic!("expected no-commit halt, got {r:?}"),
        }
    }

    #[tokio::test]
    async fn step_once_advances_despite_the_drivers_own_audit_logs() {
        let dir = setup_repo();
        let repo = dir.path().to_path_buf();
        // The "agent" does a real phase: mark P0 ✅, write a deliverable, commit it.
        let sup = Supervisor::new(
            cfg_in_repo(&repo),
            Box::new(FakeConnector::with_effect(|repo| {
                let wl = repo.join(".junji/WORKLOG.md");
                let done = std::fs::read_to_string(&wl).unwrap().replace('⬜', "✅");
                std::fs::write(&wl, done).unwrap();
                std::fs::write(repo.join("deliverable.txt"), "shipped\n").unwrap();
                git(repo, &["add", "-A"]);
                git(repo, &["commit", "-q", "-m", "P0 work"]);
            })),
        );
        let (tx, _rx) = unbounded_channel::<SupervisorEvent>();
        let mut st = LoopState::default();

        // step_once itself writes .junji/sessions.jsonl (and ledger.jsonl) *after*
        // the turn; the P1 fix excludes both, so the contract reads clean and the
        // phase advances. Without the fix, sessions.jsonl trips the dirty halt.
        match sup.step_once(&mut st, false, &tx).await.unwrap() {
            StepResult::Advanced(id) => assert_eq!(id, "P0"),
            r => panic!("expected advance, got {r:?}"),
        }
        // Prove the log really was written (so it was excluded, not merely absent).
        assert!(
            repo.join(".junji/sessions.jsonl").is_file(),
            "the driver should have written its sessions log"
        );
    }
}
