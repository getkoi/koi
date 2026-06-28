//! Recovery substrate (ADR-0010) — the **inert** data layer the recovery dispatch
//! is built on. Defined in P2; given verbs by repair (P3) and triage (P5). Nothing
//! in the live `step_once` path calls into this module yet, so its items are
//! `#![allow(dead_code)]` until those phases wire them — junji is a binary crate,
//! where unused items are dead-code-linted under `-D warnings`.

#![allow(dead_code)]

use crate::domain::RecoveryMode;
use anyhow::{Context, Result};
use std::io::Write;
use std::path::Path;

/// The recovery classification of a would-be halt (ADR-0010). A type *distinct*
/// from the contract `supervisor::Verdict` (which stays `{Advanced, Retry, Halt}`):
/// this captures only the middle "recover" branch the classifier adds — `Clean` and
/// `Terminal` already map to `Verdict::Advanced`/`Verdict::Halt`. P3 maps a
/// `(facts, Verdict::Halt)` pair into this; P2 only defines the shape.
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
    use crate::ledger::now_unix;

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
