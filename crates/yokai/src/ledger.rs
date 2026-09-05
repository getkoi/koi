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

/// Sum cost and tokens across the ledger without retaining every row — used for
/// the pre-turn cost ceiling check.
pub fn totals(ledger_path: &Path) -> (f64, u64) {
    let Ok(text) = std::fs::read_to_string(ledger_path) else {
        return (0.0, 0);
    };
    let mut cost = 0.0_f64;
    let mut tokens = 0_u64;
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(rec) = serde_json::from_str::<RunRecord>(line) else {
            continue;
        };
        if rec.kind != crate::domain::LedgerKind::Phase {
            continue;
        }
        if let Some(c) = rec.cost_usd {
            cost += c;
        }
        if let Some(t) = rec.tokens {
            tokens += t;
        }
    }
    (cost, tokens)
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
            model: Some("opus".to_string()),
            session_id: Some("s1".to_string()),
            tokens,
            context_size: tokens.map(|_| 200_000),
            cost_usd: Some(0.01),
            gate_passed: true,
            advanced: true,
            commit_made: true,
            head_before: Some("a".to_string()),
            head_after: Some("b".to_string()),
            recovery: None,
            ended_at_unix: 1,
            ..Default::default()
        }
    }

    #[test]
    fn append_then_read_round_trips_and_skips_garbage() {
        let dir = std::env::temp_dir().join(format!("junji-ledger-test-{}", now_unix()));
        let path = dir.join("ledger.jsonl");
        append(&path, &rec("P0", Some(100))).unwrap();
        append(&path, &rec("P1", None)).unwrap();
        std::fs::write(path.parent().unwrap().join("ignore"), "x").ok();
        {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .open(&path)
                .unwrap();
            // A pre-`model` record (field absent) must still parse.
            let older = r#"{"phase":"P2","agent":"claude","session_id":"s","tokens":5,"cost_usd":0.02,"gate_passed":true,"advanced":true,"commit_made":true,"head_before":"a","head_after":"b","ended_at_unix":2}"#;
            writeln!(f, "{older}").unwrap();
            // A malformed trailing line must not break the reader.
            writeln!(f, "{{not json").unwrap();
        }

        let got = read(&path);
        assert_eq!(got.len(), 3);
        assert_eq!(got[0].phase, "P0");
        assert_eq!(got[0].tokens, Some(100));
        assert_eq!(got[0].context_size, Some(200_000));
        assert_eq!(got[0].model.as_deref(), Some("opus"));
        assert_eq!(got[1].phase, "P1");
        // The older line parsed, model + context_size defaulting to None.
        assert_eq!(got[2].phase, "P2");
        assert_eq!(got[2].model, None);
        assert_eq!(got[2].context_size, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn recovery_marker_round_trips_and_is_omitted_when_absent() {
        use crate::domain::{RecoveryMarker, RecoveryMode};

        let dir = std::env::temp_dir().join(format!("junji-ledger-rec-test-{}", now_unix()));
        let path = dir.join("ledger.jsonl");

        // A recovery row carries the marker; a normal row leaves it `None`.
        let mut recovered = rec("P3", Some(10));
        recovered.recovery = Some(RecoveryMarker {
            mode: RecoveryMode::Repair,
            outcome: "resolved".to_string(),
        });
        append(&path, &recovered).unwrap();
        append(&path, &rec("P4", Some(20))).unwrap();
        {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .open(&path)
                .unwrap();
            // A pre-recovery line (no `recovery` key) must still parse, to `None`.
            let legacy = r#"{"phase":"P5","agent":"claude","session_id":"s","tokens":5,"cost_usd":0.02,"gate_passed":true,"advanced":true,"commit_made":true,"head_before":"a","head_after":"b","ended_at_unix":2}"#;
            writeln!(f, "{legacy}").unwrap();
        }

        let got = read(&path);
        assert_eq!(got.len(), 3);
        assert_eq!(
            got[0].recovery,
            Some(RecoveryMarker {
                mode: RecoveryMode::Repair,
                outcome: "resolved".to_string(),
            })
        );
        assert_eq!(got[1].recovery, None);
        assert_eq!(got[2].recovery, None);

        // A non-recovery row serializes with no `recovery` key — byte-identical to a
        // pre-recovery ledger (skip_serializing_if).
        let line = serde_json::to_string(&rec("P6", None)).unwrap();
        assert!(
            !line.contains("recovery"),
            "an absent marker must be skipped: {line}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn totals_ignore_skip_rows() {
        use crate::domain::{LedgerKind, SkipReason};

        let dir = std::env::temp_dir().join(format!("junji-ledger-skip-test-{}", now_unix()));
        let path = dir.join("ledger.jsonl");
        append(&path, &rec("P0", Some(100))).unwrap();
        let mut skip = rec("P0", Some(999));
        skip.kind = LedgerKind::Skip;
        skip.skip_reason = Some(SkipReason::Unreachable);
        skip.commit_made = false;
        skip.cost_usd = Some(9.99);
        append(&path, &skip).unwrap();
        let (cost, tokens) = totals(&path);
        assert!(
            (cost - 0.01).abs() < 1e-9,
            "skip cost must not count: {cost}"
        );
        assert_eq!(tokens, 100, "skip tokens must not count");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_ledger_is_empty() {
        assert!(read(Path::new("/no/such/ledger.jsonl")).is_empty());
    }
}
