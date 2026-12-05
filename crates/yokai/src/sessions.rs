//! The session log — append-only JSONL, one object per turn (the per-turn
//! counterpart to the per-phase `ledger`). Each completed turn appends a line the
//! moment it ends, so the record survives an aborted or crashed phase. The TUI's
//! sessions view reads it for history and accumulates live records on top.

use crate::domain::{Act, SessionRecord};
use crate::ledger::now_unix;
use crate::supervisor::SupervisorEvent;
use anyhow::{Context, Result};
use std::io::Write;
use std::path::Path;
use tokio::sync::mpsc::Sender;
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

/// Session totals are cumulative; repeated turn records must not multiply them.
pub fn unique_totals<'a>(records: impl IntoIterator<Item = &'a SessionRecord>) -> (usize, f64) {
    let mut sessions = std::collections::HashMap::new();
    let mut unknown_count = 0;
    let mut unknown_cost = 0.0;
    for r in records {
        if let Some(id) = &r.session_id {
            let cost = sessions.entry((&r.phase, &r.agent, id)).or_insert(0.0);
            if let Some(total) = r.cost_usd {
                *cost = total;
            }
        } else {
            unknown_count += 1;
            unknown_cost += r.cost_usd.unwrap_or(0.0);
        }
    }
    (
        sessions.len() + unknown_count,
        sessions.values().sum::<f64>() + unknown_cost,
    )
}

/// Turn a finished turn into a recorded session: build the `SessionRecord`, append
/// it to the log, and emit it on the supervisor's stream so the live TUI sees it
/// too. The single place a turn becomes a session (ADR-0009) — called once per
/// Plan / Seal and once per Build coder + judge turn. A log write error is
/// surfaced as a driver line, never fatal to the run.
#[allow(clippy::too_many_arguments)]
pub fn record(
    sessions_path: &Path,
    tx: &Sender<SupervisorEvent>,
    phase: &str,
    agent: &str,
    act: Option<Act>,
    iter: Option<u32>,
    role: Option<&str>,
    summary: &TurnSummary,
    work_item: Option<&str>,
    work_title: Option<&str>,
) {
    let rec = SessionRecord {
        phase: phase.to_string(),
        act,
        iter,
        role: role.map(str::to_string),
        agent: agent.to_string(),
        model: summary.model.clone(),
        session_id: summary.session_id.clone(),
        tokens: summary.tokens,
        context_size: summary.context_size,
        cost_usd: summary.cost_usd,
        // yokai's own abort is not an agent failure (ADR-0071).
        is_error: summary.is_error && !crate::turn_policy::was_aborted(summary),
        work_item: work_item.map(str::to_string),
        work_title: work_title.map(str::to_string),
        stop_reason: stop_reason_label(summary),
        // Tori already sanitized and bounded it; sanitize again at the file boundary.
        title: summary.session_title.as_deref().map(tori::sanitize),
        ended_at_unix: now_unix(),
    };
    if let Err(e) = append(sessions_path, &rec) {
        let _ = tx.try_send(SupervisorEvent::Log(format!(
            "session log write failed: {e}"
        )));
    }
    let _ = tx.try_send(SupervisorEvent::SessionRecorded(rec));
}

/// The `stop_reason` written to the session log: the agent's, else `cancelled`
/// for a turn yokai aborted before the agent confirmed. A fixed vocabulary, plus
/// a newer agent reason passed through (bounded) — never free text.
fn stop_reason_label(summary: &TurnSummary) -> Option<String> {
    match &summary.stop_reason {
        Some(reason) => Some(tori::events::short(reason.as_str(), 64)),
        None if crate::turn_policy::was_aborted(summary) => Some("cancelled".into()),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Act;
    use crate::ledger::now_unix;

    fn rec(phase: &str, act: Option<Act>, iter: Option<u32>, role: Option<&str>) -> SessionRecord {
        SessionRecord {
            phase: phase.to_string(),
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
            work_item: None,
            work_title: None,
            stop_reason: None,
            title: None,
            ended_at_unix: 1,
        }
    }

    #[test]
    fn append_then_read_round_trips_every_turn_and_skips_garbage() {
        let dir = std::env::temp_dir().join(format!("junji-sessions-test-{}", now_unix()));
        let path = dir.join("sessions.jsonl");
        // A whole phase: Plan, Build (coder + judge), Seal — every turn a line.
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
            // A record without act/iter/role must still parse.
            let plain = r#"{"phase":"P0","agent":"claude","session_id":"s","cost_usd":0.02,"ended_at_unix":2}"#;
            writeln!(f, "{plain}").unwrap();
            // A malformed trailing line must not break the reader.
            writeln!(f, "{{not json").unwrap();
        }

        let got = read(&path);
        assert_eq!(got.len(), 5);
        assert_eq!(got[0].turn_label(), "Plan");
        assert_eq!(got[1].turn_label(), "Build · iter 1 · coder");
        assert_eq!(got[2].turn_label(), "Build · iter 1 · judge");
        assert_eq!(got[3].turn_label(), "Seal");
        assert_eq!(got[4].phase, "P0");
        assert_eq!(got[4].act, None);
        assert_eq!(got[4].turn_label(), "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_lines_without_stop_reason_or_title_still_parse_and_new_ones_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sessions.jsonl");
        // A line written before the fields existed (phase 4 and earlier).
        let old = r#"{"phase":"P0","act":"Plan","agent":"cursor","model":"m","session_id":"s","tokens":10,"context_size":100,"cost_usd":0.1,"is_error":false,"work_item":null,"work_title":null,"ended_at_unix":3}"#;
        std::fs::write(&path, format!("{old}\n")).unwrap();
        let (tx, _rx) = tokio::sync::mpsc::channel(8);
        let summary = TurnSummary {
            session_id: Some("s2".into()),
            stop_reason: Some(tori::StopReason::MaxTokens),
            session_title: Some("Fix \u{1b}[1mthe\u{1b}[0m config".into()),
            ..Default::default()
        };
        record(
            &path,
            &tx,
            "P0",
            "cursor",
            None,
            None,
            Some("repair"),
            &summary,
            None,
            None,
        );
        let got = read(&path);
        assert_eq!(got.len(), 2);
        assert_eq!(
            (got[0].stop_reason.as_deref(), got[0].title.as_deref()),
            (None, None)
        );
        assert_eq!(got[1].stop_reason.as_deref(), Some("max_tokens"));
        let title = got[1].title.as_deref().unwrap();
        assert_eq!(title, "Fix the config");
        // A line without the fields does not gain them on disk.
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.lines().next().unwrap().contains("stop_reason"));
    }

    #[test]
    fn an_aborted_turn_is_recorded_cancelled_not_as_an_agent_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sessions.jsonl");
        let (tx, _rx) = tokio::sync::mpsc::channel(8);
        let aborted = crate::abort::cancelled_summary("cursor");
        record(
            &path,
            &tx,
            "P0",
            "cursor",
            Some(Act::Seal),
            None,
            None,
            &aborted,
            None,
            None,
        );
        let timed_out = TurnSummary {
            is_error: true,
            error_kind: Some(tori::TurnErrorKind::Timeout),
            stop_reason: Some(tori::StopReason::Cancelled),
            ..Default::default()
        };
        record(
            &path,
            &tx,
            "P0",
            "cursor",
            Some(Act::Seal),
            None,
            None,
            &timed_out,
            None,
            None,
        );
        let got = read(&path);
        assert!(!got[0].is_error);
        assert_eq!(got[0].stop_reason.as_deref(), Some("cancelled"));
        // A timeout is still an agent failure, even though Tori cancelled it.
        assert!(got[1].is_error);
    }

    /// Security sensor (`crates/tori/SECURITY.md`): the free-text fields Phase 5
    /// added to `sessions.jsonl` never carry a terminal control sequence to disk.
    #[test]
    fn the_session_title_and_stop_reason_are_sanitized_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sessions.jsonl");
        let (tx, _rx) = tokio::sync::mpsc::channel(8);
        let gh = "\u{1b}]0;koi-planted\u{7}\u{1b}[31m";
        let summary = TurnSummary {
            session_title: Some(format!("rotate {gh}")),
            stop_reason: Some(tori::StopReason::Other(format!("weird {gh}"))),
            ..Default::default()
        };
        record(
            &path,
            &tx,
            "P0",
            "cursor",
            Some(Act::Plan),
            None,
            None,
            &summary,
            None,
            None,
        );
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(
            !raw.contains("koi-planted") && !raw.to_ascii_lowercase().contains("\\u001b"),
            "control sequence on disk: {raw}"
        );
        let got = read(&path);
        assert!(got[0].title.as_deref().unwrap().starts_with("rotate "));
        assert!(got[0].stop_reason.is_some());
    }

    #[test]
    fn worker_turn_label_includes_work_item_id() {
        let mut r = rec("P1", Some(Act::Build), Some(1), Some("worker"));
        r.work_item = Some("auth-routes".into());
        r.work_title = Some("add auth".into());
        assert_eq!(r.turn_label(), "Build · iter 1 · worker · auth-routes");
    }

    #[test]
    fn missing_log_is_empty() {
        assert!(read(Path::new("/no/such/sessions.jsonl")).is_empty());
    }

    #[test]
    fn unique_totals_count_conversations_and_latest_cumulative_cost() {
        let first = rec("P0", Some(Act::Plan), None, None);
        let mut second = rec("P0", Some(Act::Build), Some(1), Some("coder"));
        second.cost_usd = Some(0.03);
        let mut judge = rec("P0", Some(Act::Build), Some(1), Some("judge"));
        judge.session_id = Some("s2".into());
        let records = [first, second, judge];
        assert_eq!(unique_totals(&records), (2, 0.04));
    }
}
