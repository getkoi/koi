//! The session log — append-only JSONL, one object per turn (the per-turn
//! counterpart to the per-phase `ledger`). Each completed turn appends a line the
//! moment it ends, so the record survives an aborted or crashed phase. The TUI's
//! sessions view reads it for history and accumulates live records on top.

use crate::config::Flow;
use crate::domain::{Act, SessionRecord};
use crate::ledger::now_unix;
use crate::supervisor::SupervisorEvent;
use anyhow::{Context, Result};
use std::io::Write;
use std::path::Path;
use tokio::sync::mpsc::UnboundedSender;
use tori::TurnSummary;

pub fn append(sessions_path: &Path, rec: &SessionRecord) -> Result<()> {
    if let Some(parent) = sessions_path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    let line = serde_json::to_string(rec)?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(sessions_path)
        .with_context(|| format!("opening session log {}", sessions_path.display()))?;
    writeln!(f, "{line}")?;
    Ok(())
}

/// Read all records, oldest-first (file order), skipping malformed lines. A missing
/// log is simply empty. Used by the TUI's sessions view to seed history.
pub fn read(sessions_path: &Path) -> Vec<SessionRecord> {
    let Ok(text) = std::fs::read_to_string(sessions_path) else {
        return Vec::new();
    };
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| serde_json::from_str::<SessionRecord>(l).ok())
        .collect()
}

/// Turn a finished turn into a recorded session: build the `SessionRecord`, append
/// it to the log, and emit it on the supervisor's stream so the live TUI sees it
/// too. The single place a turn becomes a session (ADR-0009) — called once per
/// Plan / Seal / oni phase and once per Build coder + judge turn. A log
/// write error is surfaced as a driver line, never fatal to the run.
#[allow(clippy::too_many_arguments)]
pub fn record(
    sessions_path: &Path,
    tx: &UnboundedSender<SupervisorEvent>,
    phase: &str,
    flow: Flow,
    agent: &str,
    act: Option<Act>,
    iter: Option<u32>,
    role: Option<&str>,
    summary: &TurnSummary,
) {
    let rec = SessionRecord {
        phase: phase.to_string(),
        flow: Some(flow),
        act,
        iter,
        role: role.map(str::to_string),
        agent: agent.to_string(),
        model: summary.model.clone(),
        session_id: summary.session_id.clone(),
        tokens: summary.tokens,
        context_size: summary.context_size,
        cost_usd: summary.cost_usd,
        is_error: summary.is_error,
        ended_at_unix: now_unix(),
    };
    if let Err(e) = append(sessions_path, &rec) {
        let _ = tx.send(SupervisorEvent::Log(format!(
            "session log write failed: {e}"
        )));
    }
    let _ = tx.send(SupervisorEvent::SessionRecorded(rec));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Act;
    use crate::ledger::now_unix;

    fn rec(phase: &str, act: Option<Act>, iter: Option<u32>, role: Option<&str>) -> SessionRecord {
        SessionRecord {
            phase: phase.to_string(),
            flow: Some(Flow::Tengu),
            act,
            iter,
            role: role.map(str::to_string),
            agent: "claude".to_string(),
            model: Some("opus".to_string()),
            session_id: Some("s1".to_string()),
            tokens: Some(1234),
            context_size: Some(200_000),
            cost_usd: Some(0.01),
            is_error: false,
            ended_at_unix: 1,
        }
    }

    #[test]
    fn append_then_read_round_trips_every_turn_and_skips_garbage() {
        let dir = std::env::temp_dir().join(format!("junji-sessions-test-{}", now_unix()));
        let path = dir.join("sessions.jsonl");
        // A whole tengu phase: Plan, Build (coder + judge), Seal — every turn a line.
        append(&path, &rec("P1", Some(Act::Plan), None, None)).unwrap();
        append(&path, &rec("P1", Some(Act::Build), Some(1), Some("coder"))).unwrap();
        append(&path, &rec("P1", Some(Act::Build), Some(1), Some("judge"))).unwrap();
        append(&path, &rec("P1", Some(Act::Seal), None, None)).unwrap();
        {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .open(&path)
                .unwrap();
            // A legacy one-turn record (no flow/act/iter/role) must round-trip too.
            let single = r#"{"phase":"P0","agent":"claude","session_id":"s","cost_usd":0.02,"ended_at_unix":2}"#;
            writeln!(f, "{single}").unwrap();
            // A malformed trailing line must not break the reader.
            writeln!(f, "{{not json").unwrap();
        }

        let got = read(&path);
        assert_eq!(got.len(), 5);
        assert_eq!(got[0].turn_label(), "Tengu · Plan");
        assert_eq!(got[1].turn_label(), "Tengu · Build · iter 1 · coder");
        assert_eq!(got[2].turn_label(), "Tengu · Build · iter 1 · judge");
        assert_eq!(got[3].turn_label(), "Tengu · Seal");
        // The legacy record defaulted its absent fields and has an empty label.
        assert_eq!(got[4].phase, "P0");
        assert_eq!(got[4].flow, None);
        assert_eq!(got[4].act, None);
        assert_eq!(got[4].turn_label(), "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_log_is_empty() {
        assert!(read(Path::new("/no/such/sessions.jsonl")).is_empty());
    }
}
