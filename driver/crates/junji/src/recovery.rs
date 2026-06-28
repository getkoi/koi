//! Recovery substrate (ADR-0010) — the types, notes, and helpers the recovery
//! dispatch uses. P3 wires **repair** (`repairable`, `repair_prompt`,
//! `parse_emitted`, and the `RECOVERY.md` writer go live); P5 wires **triage** (and
//! the `Recoverability` classifier). junji is a binary crate, so the one item still
//! unused until P5 carries an item-level `#[allow(dead_code)]`.

use crate::domain::RecoveryMode;
use anyhow::{Context, Result};
use serde::Deserialize;
use std::io::Write;
use std::path::Path;

use crate::supervisor::ContractFacts;

/// Is this would-be halt a **repair** case — a green-gate bookkeeping miss recovery
/// may finish (ADR-0010's green-gate principle)? True iff the gate proved the code
/// correct (`gate.passed`), the phase is ticked (`advanced`), and the only thing
/// wrong is that the deliverable isn't committed — either no commit at all, or a
/// commit that left real files in the tree. A red gate or a stall (`!advanced`) is
/// never repairable, so repair can only ever *commit* what the gate already
/// validated; it never decides "done". (`!advanced` is routed to `Retry` by
/// `classify` before this is ever consulted.)
pub fn repairable(f: &ContractFacts) -> bool {
    f.gate.passed && f.advanced && (!f.commit_made || !f.dirty.is_empty())
}

/// The scoped prompt for a repair turn: the gate is green and the phase is done, but
/// a deliverable was left in the working tree. The agent commits **only** the genuine
/// deliverable as a new commit, never tool/driver noise, then emits a one-line JSON
/// note the supervisor persists (the judge→anubis pattern).
pub fn repair_prompt(phase_id: &str, dirty: &[String]) -> String {
    let paths = if dirty.is_empty() {
        "(the working tree has uncommitted changes)".to_string()
    } else {
        dirty.join(", ")
    };
    format!(
        "Phase {phase_id}'s verification gate is GREEN and the phase is marked done, but its deliverable was \
         left uncommitted in the working tree: {paths}.\n\n\
         Commit the genuine deliverable so the phase is complete:\n\
         - Stage and commit ONLY real deliverable files in a NEW conventional commit (never `git commit \
         --amend`).\n\
         - Do NOT stage tool/editor noise (e.g. `.cursor/`, `.DS_Store`) or driver bookkeeping (`.junji/\
         *.jsonl`, `.junji/RECOVERY.md`).\n\
         - Do NOT modify code, re-run the build, change WORKLOG.md, or touch any other phase — the gate \
         already proved the work correct; this is a commit, not a fix.\n\n\
         Then emit a single-line JSON object describing what you did, and nothing after it:\n\
         {{\"decision\": \"<what you committed>\", \"why\": \"<why it was safe>\", \"pointer\": \"<the new \
         commit SHA, or null>\"}}"
    )
}

/// A recovery turn's emitted note, parsed from its output (the judge→anubis pattern).
/// The supervisor stamps `phase`/`mode` and persists the full [`RecoveryNote`].
#[derive(Debug, Clone, Deserialize)]
pub struct EmittedNote {
    pub decision: String,
    pub why: String,
    #[serde(default)]
    pub pointer: Option<String>,
}

/// Parse a recovery turn's emitted JSON note from free-form model text — the span
/// from the first `{` to the last `}` (mirrors `anubis::judge::parse_findings`).
/// `None` when nothing parses; the supervisor then falls back to a fact-derived note,
/// so an unreadable turn never deadlocks recovery.
pub fn parse_emitted(text: &str) -> Option<EmittedNote> {
    let lb = text.find('{')?;
    let rb = text.rfind('}')?;
    if rb <= lb {
        return None;
    }
    serde_json::from_str::<EmittedNote>(&text[lb..=rb]).ok()
}

/// The recovery classification of a would-be halt (ADR-0010). A type *distinct*
/// from the contract `supervisor::Verdict` (which stays `{Advanced, Retry, Halt}`):
/// this captures only the middle "recover" branch the classifier adds — `Clean` and
/// `Terminal` already map to `Verdict::Advanced`/`Verdict::Halt`. P3's repair uses a
/// `bool` predicate ([`repairable`]); P5 folds repair + triage into this.
#[allow(dead_code)] // the Remediable/Terminal split is consumed when triage lands (P5)
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recoverability {
    /// Remediable by one bounded recovery turn in the given mode.
    Remediable(RecoveryMode),
    /// Not remediable — the halt stands.
    Terminal,
}

/// The structured result a recovery turn emits, which the supervisor persists to
/// `RECOVERY.md` (ADR-0010: the agent emits, the driver records — the judge→anubis
/// pattern). One note per recovery event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryNote {
    /// The phase recovery acted on (e.g. `P3`).
    pub phase: String,
    pub mode: RecoveryMode,
    /// What recovery did or decided — e.g. "committed the left-behind deliverable",
    /// "granted one more anubis run", "halted with a diagnosis".
    pub decision: String,
    /// The rationale — *why* the turn made that decision.
    pub why: String,
    /// A pointer to the evidence: a commit SHA (repair) or the `FEEDBACK.md` state
    /// (triage). `None` when there is nothing to point at.
    pub pointer: Option<String>,
}

const RECOVERY_HEADER: &str = "# Recovery log\n\nDriver-owned, append-only — one entry per recovery event (ADR-0010). The agent\nemits each note; the supervisor records it here. Removed at `consolidate`; git\nhistory is the archive.\n";

/// Append one recovery note to `RECOVERY.md`, creating it with the header on the
/// first write. Append-only and dependency-free: the prose *why* lives here, while
/// the timestamped audit is the ledger row's recovery marker. Mirrors
/// `ledger::append` / `sessions::append`.
pub fn append_note(recovery_path: &Path, note: &RecoveryNote) -> Result<()> {
    if let Some(parent) = recovery_path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    let fresh = !recovery_path.exists();
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(recovery_path)
        .with_context(|| format!("opening {}", recovery_path.display()))?;
    if fresh {
        write!(f, "{RECOVERY_HEADER}")?;
    }
    write!(f, "{}", render(note))?;
    Ok(())
}

/// Render one note as a Markdown block; the leading blank line separates entries.
fn render(note: &RecoveryNote) -> String {
    let mut s = format!(
        "\n## {} — {}\n\n**Decision:** {}\n\n**Why:** {}\n",
        note.phase,
        note.mode.as_str(),
        note.decision,
        note.why,
    );
    if let Some(p) = &note.pointer {
        s.push_str(&format!("\n**Pointer:** {p}\n"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::GateOutcome;
    use crate::ledger::now_unix;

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
            },
            dirty: dirty.iter().map(|s| s.to_string()).collect(),
            already_stalled: false,
        }
    }

    #[test]
    fn repairable_is_only_a_green_gate_bookkeeping_miss() {
        // Green gate, ticked, but uncommitted work — both repair shapes.
        assert!(repairable(&facts(true, true, true, &["README.md"]))); // dirty deliverable
        assert!(repairable(&facts(true, false, true, &[]))); // marked done, no commit
                                                             // Never repairable: a red gate, a stall (!advanced), or an already-clean tree.
        assert!(!repairable(&facts(true, true, false, &["README.md"]))); // red gate
        assert!(!repairable(&facts(false, false, true, &[]))); // !advanced → Retry, not repair
        assert!(!repairable(&facts(true, true, true, &[]))); // clean — not a halt at all
    }

    #[test]
    fn parse_emitted_reads_a_json_note_else_none() {
        let t = "Committed it. {\"decision\":\"committed src/x.rs\",\"why\":\"gate green\",\"pointer\":\"abc123\"} ok";
        let e = parse_emitted(t).expect("a note");
        assert_eq!(e.decision, "committed src/x.rs");
        assert_eq!(e.why, "gate green");
        assert_eq!(e.pointer.as_deref(), Some("abc123"));
        // pointer is optional.
        let e2 = parse_emitted("{\"decision\":\"d\",\"why\":\"w\"}").expect("a note");
        assert_eq!(e2.pointer, None);
        // Garbage ⇒ None (the supervisor then falls back to a fact-derived note).
        assert!(parse_emitted("no json here").is_none());
        assert!(parse_emitted("").is_none());
    }

    fn note(phase: &str, mode: RecoveryMode, pointer: Option<&str>) -> RecoveryNote {
        RecoveryNote {
            phase: phase.to_string(),
            mode,
            decision: "committed the left-behind deliverable".to_string(),
            why: "gate green and a commit was made, but src/foo.rs stayed uncommitted".to_string(),
            pointer: pointer.map(str::to_string),
        }
    }

    #[test]
    fn append_note_writes_the_header_once_then_one_block_per_note() {
        let dir = std::env::temp_dir().join(format!("junji-recovery-test-{}", now_unix()));
        let path = dir.join("RECOVERY.md");

        append_note(&path, &note("P3", RecoveryMode::Repair, Some("abc1234"))).unwrap();
        append_note(&path, &note("P5", RecoveryMode::Triage, None)).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        // The header is written exactly once, on file creation.
        assert_eq!(text.matches("# Recovery log").count(), 1);
        // Both entries, each carrying phase + mode + decision + why.
        assert!(text.contains("## P3 — repair"), "{text}");
        assert!(text.contains("## P5 — triage"), "{text}");
        assert!(text.contains("**Decision:** committed the left-behind deliverable"));
        assert!(text.contains("**Why:** gate green"));
        // The pointer renders only when present — P3 had one, P5 did not.
        assert!(text.contains("**Pointer:** abc1234"));
        assert_eq!(text.matches("**Pointer:**").count(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
