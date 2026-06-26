//! The run ledger — append-only JSONL, one object per phase run.

use crate::domain::RunRecord;
use anyhow::{Context, Result};
use std::io::Write;
use std::path::Path;

pub fn append(ledger_path: &Path, rec: &RunRecord) -> Result<()> {
    if let Some(parent) = ledger_path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    let line = serde_json::to_string(rec)?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(ledger_path)
        .with_context(|| format!("opening ledger {}", ledger_path.display()))?;
    writeln!(f, "{line}")?;
    Ok(())
}

/// Read all records, oldest-first (file order), skipping malformed lines. A
/// missing ledger is simply empty. Used by the TUI's recent-runs pane.
pub fn read(ledger_path: &Path) -> Vec<RunRecord> {
    let Ok(text) = std::fs::read_to_string(ledger_path) else {
        return Vec::new();
    };
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| serde_json::from_str::<RunRecord>(l).ok())
        .collect()
}

pub fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(phase: &str, tokens: Option<u64>) -> RunRecord {
        RunRecord {
            phase: phase.to_string(),
            agent: "claude".to_string(),
            session_id: Some("s1".to_string()),
            tokens,
            cost_usd: Some(0.01),
            gate_passed: true,
            advanced: true,
            commit_made: true,
            head_before: Some("a".to_string()),
            head_after: Some("b".to_string()),
            ended_at_unix: 1,
        }
    }

    #[test]
    fn append_then_read_round_trips_and_skips_garbage() {
        let dir = std::env::temp_dir().join(format!("junji-ledger-test-{}", now_unix()));
        let path = dir.join("ledger.jsonl");
        append(&path, &rec("P0", Some(100))).unwrap();
        append(&path, &rec("P1", None)).unwrap();
        std::fs::write(path.parent().unwrap().join("ignore"), "x").ok();
        // A malformed trailing line must not break the reader.
        {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .open(&path)
                .unwrap();
            writeln!(f, "{{not json").unwrap();
        }

        let got = read(&path);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].phase, "P0");
        assert_eq!(got[0].tokens, Some(100));
        assert_eq!(got[1].phase, "P1");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_ledger_is_empty() {
        assert!(read(Path::new("/no/such/ledger.jsonl")).is_empty());
    }
}
