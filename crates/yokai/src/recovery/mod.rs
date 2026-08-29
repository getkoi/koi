//! Recovery: repair (green-gate bookkeeping) and triage (non-convergence).
//! The supervisor classifies whether to call it. This module owns the turn,
//! prompts, parsers, and `RECOVERY.md` notes. It never declares a phase done.

use crate::domain::RecoveryMode;
use crate::supervisor::ContractFacts;
use anyhow::Result;
use tokio::sync::mpsc::Sender;
use tori::{
    progress_channel, AgentConnector, PermissionMode, ProgressEvent, TurnRequest, TurnSummary,
};

mod note;
mod prompts;

pub use note::{append_note, Mode, RecoveryNote};
pub use prompts::{
    parse_emitted, parse_triage, repair as repair_prompt, triage as triage_prompt, triage_step,
    EmittedNote, TriageDecision, TriageStep,
};

/// Inputs for one recovery turn.
#[derive(Debug, Clone)]
pub struct RunRequest {
    pub repo: std::path::PathBuf,
    pub agent: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub session_options: std::collections::BTreeMap<String, String>,
    pub timeout: Option<std::time::Duration>,
    /// Pre-built prompt (from [`repair_prompt`] / [`triage_prompt`]).
    pub prompt: String,
    pub permission: PermissionMode,
    pub live_session_path: Option<std::path::PathBuf>,
}

/// Run one recovery turn: forward progress and capture agent text for parsing.
pub async fn run(
    req: RunRequest,
    connector: &dyn AgentConnector,
    events: Sender<ProgressEvent>,
) -> Result<(TurnSummary, String)> {
    let (ptx, mut prx) = progress_channel();
    let collector = {
        let events = events.clone();
        tokio::spawn(async move {
            let mut text = String::new();
            while let Some(ev) = prx.recv().await {
                if let ProgressEvent::AgentText(t) = &ev {
                    text.push_str(t);
                }
                let _ = events.send(ev).await;
            }
            text
        })
    };
    let summary = connector
        .run_turn(
            TurnRequest {
                repo: req.repo,
                agent: req.agent,
                model: req.model,
                effort: req.effort,
                session_options: req.session_options,
                timeout: req.timeout,
                prompt: req.prompt,
                permission: req.permission,
                live_session_path: None,
                resume_session_id: None,
            }
            .bind_live_session(req.live_session_path.as_deref()),
            ptx,
        )
        .await?;
    let text = collector.await.unwrap_or_default();
    Ok((summary, text))
}

fn note_mode(mode: RecoveryMode) -> Mode {
    match mode {
        RecoveryMode::Repair => Mode::Repair,
        RecoveryMode::Triage => Mode::Triage,
    }
}

/// Build a [`RecoveryNote`] from yokai's recovery mode.
pub fn note(
    phase: String,
    mode: RecoveryMode,
    decision: String,
    why: String,
    pointer: Option<String>,
) -> RecoveryNote {
    RecoveryNote {
        phase,
        mode: note_mode(mode),
        decision,
        why,
        pointer,
    }
}

/// Is this would-be halt a repair case: a green-gate bookkeeping miss recovery
/// may finish (ADR-0010)? True iff the gate proved the code correct, the phase is
/// ticked, and the only miss is unfinished bookkeeping: no commit, or a dirty tree
/// of contract-attributed paths. A red gate or a stall is never repairable.
pub fn repairable(f: &ContractFacts) -> bool {
    f.gate.passed && f.advanced && (!f.commit_made || !f.dirty.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::GateOutcome;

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
                output_tail: String::new(),
                failed_sensor: None,
            },
            dirty: dirty.iter().map(|s| s.to_string()).collect(),
            already_stalled: false,
        }
    }

    #[test]
    fn repairable_is_only_a_green_gate_bookkeeping_miss() {
        assert!(repairable(&facts(true, true, true, &["README.md"])));
        assert!(repairable(&facts(true, false, true, &[])));
        assert!(!repairable(&facts(true, true, false, &["README.md"])));
        assert!(!repairable(&facts(false, false, true, &[])));
        assert!(!repairable(&facts(true, true, true, &[])));
    }
}
