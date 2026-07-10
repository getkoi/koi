//! `RECOVERY.md` note helpers — Amabie is the sole writer of recovery notes;
//! the driver persists what the recovery turn emits.

use anyhow::{Context, Result};
use std::io::Write;
use std::path::Path;

/// Recovery mode — repair (green-gate bookkeeping) or triage (non-convergence).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Repair,
    Triage,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Repair => "repair",
            Mode::Triage => "triage",
        }
    }
}

/// One recovery event persisted to `RECOVERY.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryNote {
    pub phase: String,
    pub mode: Mode,
    pub decision: String,
    pub why: String,
    pub pointer: Option<String>,
}

const RECOVERY_HEADER: &str = "# Recovery log\n\nDriver-owned, append-only — one entry per recovery event (ADR-0010). The agent\nemits each note; the supervisor records it here. Removed at `consolidate`; git\nhistory is the archive.\n";

/// Append one recovery note to `RECOVERY.md`, creating it with the header on first write.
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

    #[test]
    fn append_note_writes_the_header_once_then_one_block_per_note() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("RECOVERY.md");

        append_note(
            &path,
            &RecoveryNote {
                phase: "P3".into(),
                mode: Mode::Repair,
                decision: "committed the left-behind deliverable".into(),
                why: "gate green".into(),
                pointer: Some("abc1234".into()),
            },
        )
        .unwrap();
        append_note(
            &path,
            &RecoveryNote {
                phase: "P5".into(),
                mode: Mode::Triage,
                decision: "halted".into(),
                why: "spec gap".into(),
                pointer: None,
            },
        )
        .unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches("# Recovery log").count(), 1);
        assert!(text.contains("## P3 — repair"));
        assert!(text.contains("## P5 — triage"));
        assert!(text.contains("**Pointer:** abc1234"));
        assert_eq!(text.matches("**Pointer:**").count(), 1);
    }
}
