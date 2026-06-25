//! acpx connector — drives a coding agent through the `acpx` headless ACP client.
//!
//! Invocation (validated against acpx 0.11.2): program-level options come BEFORE
//! the agent subcommand; the prompt is a positional on `exec` (one-shot, no
//! saved session):
//!
//! ```text
//! acpx --format json --json-strict --approve-all --auth-policy fail \
//!      --cwd <repo> --max-turns <n> claude exec "<prompt>"
//! ```
//!
//! `--format json` emits the raw ACP JSON-RPC 2.0 stream as NDJSON. Progress
//! comes from `session/update` notifications discriminated by
//! `params.update.sessionUpdate`; the session id and cost come from results /
//! `usage_update`. Schema confirmed against acpx 0.11.2 +
//! @agentclientprotocol/claude-agent-acp 0.37 (see ADR-0001).

use super::{AgentConnector, PermissionMode, PhaseRequest, PhaseRunSummary, ProgressEvent};
use anyhow::{Context, Result};
use async_trait::async_trait;
use serde_json::Value;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc::UnboundedSender;

pub struct AcpxConnector {
    /// The acpx executable (override to pin a path/version).
    pub program: String,
    /// Runaway backstop passed to `--max-turns`.
    pub max_turns: Option<u32>,
}

impl Default for AcpxConnector {
    fn default() -> Self {
        Self {
            program: "acpx".to_string(),
            max_turns: Some(300),
        }
    }
}

#[async_trait]
impl AgentConnector for AcpxConnector {
    async fn run_phase(
        &self,
        req: PhaseRequest,
        events: UnboundedSender<ProgressEvent>,
    ) -> Result<PhaseRunSummary> {
        let cwd = std::fs::canonicalize(&req.repo).unwrap_or_else(|_| req.repo.clone());

        let mut cmd = Command::new(&self.program);
        // Program-level options BEFORE the agent subcommand (commander.js).
        cmd.args(["--format", "json", "--json-strict"]);
        // Permission posture (mapped from the request). Headless, there is no one
        // to prompt, so non-approve modes deny rather than hang.
        match &req.permission {
            PermissionMode::ApproveAll => {
                cmd.arg("--approve-all");
            }
            PermissionMode::ApproveReads => {
                cmd.arg("--approve-reads")
                    .args(["--non-interactive-permissions", "deny"]);
            }
            PermissionMode::DenyAll => {
                cmd.arg("--deny-all");
            }
            PermissionMode::Policy(path) => {
                cmd.arg("--policy")
                    .arg(path)
                    .args(["--non-interactive-permissions", "deny"]);
            }
        }
        // Unattended: fail fast rather than hang on an auth prompt.
        cmd.args(["--auth-policy", "fail"]);
        cmd.arg("--cwd").arg(&cwd);
        if let Some(mt) = self.max_turns {
            cmd.arg("--max-turns").arg(mt.to_string());
        }
        // <agent> exec "<prompt>" — one-shot, no saved session.
        cmd.arg(&req.agent).arg("exec").arg(&req.prompt);
        cmd.current_dir(&cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null()) // TODO: drain to a buffer for diagnostics
            .kill_on_drop(true); // abort/quit kills the agent rather than orphaning it

        let mut child = cmd.spawn().with_context(|| {
            format!(
                "spawning `{}` (is acpx installed? `npm i -g acpx`)",
                self.program
            )
        })?;

        let stdout = child.stdout.take().context("acpx stdout missing")?;
        let mut lines = BufReader::new(stdout).lines();

        let mut summary = PhaseRunSummary::default();
        while let Some(line) = lines.next_line().await? {
            if line.trim().is_empty() {
                continue;
            }
            match serde_json::from_str::<Value>(&line) {
                Ok(v) => handle(&mut summary, &v, &events),
                Err(_) => {
                    let _ = events.send(ProgressEvent::Raw(line));
                }
            }
        }

        if !child.wait().await?.success() {
            summary.is_error = true;
        }
        Ok(summary)
    }
}

/// Map one ACP NDJSON message: update the summary and emit a progress event.
fn handle(s: &mut PhaseRunSummary, v: &Value, events: &UnboundedSender<ProgressEvent>) {
    // JSON-RPC error response.
    if let Some(err) = v.get("error") {
        s.is_error = true;
        let msg = err
            .get("message")
            .and_then(|m| m.as_str())
            .unwrap_or("agent error");
        let _ = events.send(ProgressEvent::Notice(format!("error: {msg}")));
        return;
    }

    // Result responses: session id (session/new) and stop reason (session/prompt).
    if let Some(result) = v.get("result") {
        if let Some(sid) = result.get("sessionId").and_then(|x| x.as_str()) {
            s.session_id = Some(sid.to_string());
        }
        if let Some(stop) = result.get("stopReason").and_then(|x| x.as_str()) {
            let _ = events.send(ProgressEvent::Notice(format!("stop: {stop}")));
        }
        return;
    }

    // Only session/update notifications carry visible progress.
    if v.get("method").and_then(|m| m.as_str()) != Some("session/update") {
        return; // initialize / session/new / session/prompt echoes — protocol noise
    }
    let Some(upd) = v.get("params").and_then(|p| p.get("update")) else {
        return;
    };
    match upd
        .get("sessionUpdate")
        .and_then(|x| x.as_str())
        .unwrap_or("")
    {
        "agent_message_chunk" => {
            if let Some(t) = text_of(upd) {
                if !t.is_empty() {
                    let _ = events.send(ProgressEvent::AgentText(t.to_string()));
                }
            }
        }
        "agent_thought_chunk" => {
            if let Some(t) = text_of(upd) {
                if !t.trim().is_empty() {
                    let _ = events.send(ProgressEvent::Notice(format!("💭 {}", t.trim())));
                }
            }
        }
        "tool_call" => {
            let kind = upd.get("kind").and_then(|x| x.as_str()).unwrap_or("");
            let title = upd
                .get("title")
                .and_then(|x| x.as_str())
                .unwrap_or("tool")
                .to_string();
            if kind == "edit" {
                if let Some(p) = first_location(upd) {
                    let _ = events.send(ProgressEvent::FileEdit { path: p });
                    return;
                }
            }
            let _ = events.send(ProgressEvent::ToolCall {
                name: title,
                detail: kind.to_string(),
            });
        }
        "tool_call_update" if upd.get("status").and_then(|x| x.as_str()) == Some("failed") => {
            let title = upd.get("title").and_then(|x| x.as_str()).unwrap_or("tool");
            let _ = events.send(ProgressEvent::Notice(format!("✗ {title} failed")));
        }
        "usage_update" => {
            if let Some(amt) = upd
                .get("cost")
                .and_then(|c| c.get("amount"))
                .and_then(|x| x.as_f64())
            {
                s.cost_usd = Some(amt);
            }
            // `used` is cumulative, so the last update carries the run total.
            if let Some(used) = upd.get("used").and_then(|x| x.as_u64()) {
                s.tokens = Some(used);
            }
        }
        "plan" => {
            let _ = events.send(ProgressEvent::Notice("plan updated".to_string()));
        }
        _ => {} // available_commands_update, current_mode_update, usage w/o cost — ignore
    }
}

fn text_of(upd: &Value) -> Option<&str> {
    upd.get("content")
        .and_then(|c| c.get("text"))
        .and_then(|x| x.as_str())
}

fn first_location(upd: &Value) -> Option<String> {
    upd.get("locations")
        .and_then(|l| l.as_array())
        .and_then(|a| a.first())
        .and_then(|loc| loc.get("path"))
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc::unbounded_channel;

    fn feed(lines: &[&str]) -> (PhaseRunSummary, Vec<ProgressEvent>) {
        let (tx, mut rx) = unbounded_channel();
        let mut s = PhaseRunSummary::default();
        for l in lines {
            let v: Value = serde_json::from_str(l).unwrap();
            handle(&mut s, &v, &tx);
        }
        drop(tx);
        let mut evs = Vec::new();
        while let Ok(e) = rx.try_recv() {
            evs.push(e);
        }
        (s, evs)
    }

    // Lines below are taken verbatim from a real acpx 0.11.2 run.
    #[test]
    fn maps_session_id_text_and_cost() {
        let (s, evs) = feed(&[
            r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{}}"#,
            r#"{"jsonrpc":"2.0","id":1,"result":{"sessionId":"4addee82-f432","models":{}}}"#,
            r#"{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"READY"}}}}"#,
            r#"{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"usage_update","used":18007,"size":200000,"cost":{"amount":0.0682,"currency":"USD"}}}}"#,
            r#"{"jsonrpc":"2.0","id":2,"result":{"stopReason":"end_turn"}}"#,
        ]);
        assert_eq!(s.session_id.as_deref(), Some("4addee82-f432"));
        assert!((s.cost_usd.unwrap() - 0.0682).abs() < 1e-9);
        assert_eq!(s.tokens, Some(18007));
        assert!(!s.is_error);
        assert!(evs
            .iter()
            .any(|e| matches!(e, ProgressEvent::AgentText(t) if t == "READY")));
        // The initialize echo is protocol noise — no visible event for it.
    }

    #[test]
    fn maps_tool_call_and_edit() {
        let (_s, evs) = feed(&[
            r#"{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"tool_call","kind":"read","title":"Read foo.rs"}}}"#,
            r#"{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"tool_call","kind":"edit","title":"Edit bar.rs","locations":[{"path":"bar.rs"}]}}}"#,
        ]);
        assert!(evs
            .iter()
            .any(|e| matches!(e, ProgressEvent::ToolCall { name, .. } if name == "Read foo.rs")));
        assert!(evs
            .iter()
            .any(|e| matches!(e, ProgressEvent::FileEdit { path } if path == "bar.rs")));
    }

    #[test]
    fn jsonrpc_error_sets_is_error() {
        let (s, evs) =
            feed(&[r#"{"jsonrpc":"2.0","id":2,"error":{"code":-32000,"message":"boom"}}"#]);
        assert!(s.is_error);
        assert!(evs
            .iter()
            .any(|e| matches!(e, ProgressEvent::Notice(n) if n.contains("boom"))));
    }
}
