//! Recovery substrate — classification helpers that stay driver-owned, plus
//! re-exports from the **amabie** recovery harness (prompts, parsers, notes).

use crate::domain::RecoveryMode;
use crate::supervisor::ContractFacts;

pub use amabie::{
    append_note, parse_emitted, parse_triage, repair_prompt, triage_prompt, triage_step,
    EmittedNote, RecoveryNote, TriageDecision, TriageStep,
};

/// Map yokai's ledger [`RecoveryMode`] to amabie's note mode.
pub fn amabie_mode(mode: RecoveryMode) -> amabie::Mode {
    match mode {
        RecoveryMode::Repair => amabie::Mode::Repair,
        RecoveryMode::Triage => amabie::Mode::Triage,
    }
}

/// Build an amabie [`RecoveryNote`] with yokai's recovery mode.
pub fn note(
    phase: String,
    mode: RecoveryMode,
    decision: String,
    why: String,
    pointer: Option<String>,
) -> RecoveryNote {
    RecoveryNote {
        phase,
        mode: amabie_mode(mode),
        decision,
        why,
        pointer,
    }
}

/// Is this would-be halt a **repair** case — a green-gate bookkeeping miss recovery
/// may finish (ADR-0010's green-gate principle)? True iff the gate proved the code
/// correct (`gate.passed`), the phase is ticked (`advanced`), and the only thing
/// wrong is unfinished bookkeeping — either no commit at all, or a dirty tree of
/// contract-attributed paths. A red gate or a stall (`!advanced`) is never repairable.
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
