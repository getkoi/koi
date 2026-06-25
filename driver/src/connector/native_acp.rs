//! native_acp connector — drives a coding agent by speaking ACP directly through
//! the `agent-client-protocol` crate, with no acpx middleman (see ADR-0002).
//!
//! The driver *is* the ACP client: it spawns the agent's ACP adapter, runs
//! `initialize` → `session/new` → `session/prompt`, maps `session/update`
//! notifications to our agent-agnostic [`ProgressEvent`], and answers
//! `session/request_permission` from the run's [`PermissionMode`].
//!
//! Adapter recipes: Claude through the Node `@agentclientprotocol/claude-agent-acp`
//! adapter (the build acpx validated here; the SDK's `zed_claude_code()` default
//! failed `session/new` in our env), Cursor through its own native `cursor-agent
//! acp` server (no Node). Other agents fall back to the acpx connector for now
//! (ADR-0002 scopes this to claude + cursor).
//!
//! Known gaps vs. the acpx connector, covered by keeping acpx the default until
//! this is validated against real adapters:
//! - **No `--max-turns` backstop**: ACP has no turn cap; runaway protection is
//!   the supervisor's stall guard plus (interactively) the human. A wall-clock
//!   timeout is the future backstop.
//! - **`PermissionMode::Policy` is unsupported**: there is no acpx to read the
//!   policy file. Such runs are rejected with a pointer to `--connector acpx`.
//!   The `request_permission` decision is factored into [`decide`] so Rust-native
//!   policy evaluation can slot in later without touching the trait.
//! - **cost/tokens depend on the agent** emitting `usage_update` (standard ACP,
//!   but optional); absent it, the ledger fields stay `None`.

use super::{AgentConnector, PermissionMode, PhaseRequest, PhaseRunSummary, ProgressEvent};
use agent_client_protocol::schema::v1::{
    ContentBlock, InitializeRequest, NewSessionRequest, PermissionOption, PermissionOptionId,
    PermissionOptionKind, PromptRequest, RequestPermissionOutcome, RequestPermissionRequest,
    RequestPermissionResponse, SelectedPermissionOutcome, SessionNotification, SessionUpdate,
    TextContent, ToolCallStatus, ToolKind,
};
use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::{AcpAgent, Agent, Client, ConnectionTo, LineDirection, Responder};
use anyhow::{anyhow, bail, Result};
use async_trait::async_trait;
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::UnboundedSender;

/// Drives a coding agent over native ACP. No configuration yet; the adapter
/// recipe is chosen per `agent` name at run time (see [`agent_command`]).
pub struct NativeAcpConnector;

/// How the `request_permission` callback should answer, distilled from
/// [`PermissionMode`] (sans `Policy`, which is rejected before connecting).
#[derive(Clone, Copy)]
enum Posture {
    ApproveAll,
    ApproveReads,
    DenyAll,
}

/// Run totals gathered from notifications/responses while the connection runs,
/// then folded into a [`PhaseRunSummary`]. For the ledger and UI only.
#[derive(Default)]
struct Acc {
    session_id: Option<String>,
    tokens: Option<u64>,
    cost_usd: Option<f64>,
}

#[async_trait]
impl AgentConnector for NativeAcpConnector {
    async fn run_phase(
        &self,
        req: PhaseRequest,
        events: UnboundedSender<ProgressEvent>,
    ) -> Result<PhaseRunSummary> {
        let posture = match &req.permission {
            PermissionMode::ApproveAll => Posture::ApproveAll,
            PermissionMode::ApproveReads => Posture::ApproveReads,
            PermissionMode::DenyAll => Posture::DenyAll,
            PermissionMode::Policy(_) => bail!(
                "the native ACP connector has no --policy-file support yet; \
                 re-run with `--connector acpx`"
            ),
        };

        // Capture the adapter's stderr into a bounded buffer; surfaced only if
        // the run errors (quiet on success, diagnostic on failure).
        let stderr = Arc::new(Mutex::new(Vec::<String>::new()));
        let agent = {
            let buf = stderr.clone();
            agent_command(&req.agent)?.with_debug(move |line, dir| {
                if dir == LineDirection::Stderr {
                    let mut b = buf.lock().unwrap();
                    if b.len() < 200 {
                        b.push(line.to_string());
                    }
                }
            })
        };
        // session/new requires an absolute cwd.
        let cwd = std::fs::canonicalize(&req.repo).unwrap_or_else(|_| req.repo.clone());
        let prompt = req.prompt.clone();

        let acc = Arc::new(Mutex::new(Acc::default()));
        let n_events = events.clone();
        let n_acc = acc.clone();
        let c_events = events.clone();
        let c_acc = acc.clone();

        // Drive the ACP client to completion: the connection (and the adapter
        // child) is dropped when this future resolves or is cancelled, so an
        // abort kills the agent — same posture as the acpx connector.
        let result = Client
            .builder()
            .name("junji")
            .on_receive_notification(
                move |note: SessionNotification, _cx| {
                    let events = n_events.clone();
                    let acc = n_acc.clone();
                    async move {
                        handle_update(note.update, &events, &acc);
                        Ok::<(), agent_client_protocol::Error>(())
                    }
                },
                agent_client_protocol::on_receive_notification!(),
            )
            .on_receive_request(
                move |req: RequestPermissionRequest,
                      responder: Responder<RequestPermissionResponse>,
                      _cx| async move {
                    responder.respond(RequestPermissionResponse::new(decide(&req, posture)))
                },
                agent_client_protocol::on_receive_request!(),
            )
            .connect_with(agent, move |conn: ConnectionTo<Agent>| async move {
                conn.send_request(InitializeRequest::new(ProtocolVersion::V1))
                    .block_task()
                    .await?;
                let session = conn
                    .send_request(NewSessionRequest::new(cwd))
                    .block_task()
                    .await?;
                let sid = session.session_id;
                c_acc.lock().unwrap().session_id = Some(sid.to_string());
                let prompt_response = conn
                    .send_request(PromptRequest::new(
                        sid.clone(),
                        vec![ContentBlock::Text(TextContent::new(prompt))],
                    ))
                    .block_task()
                    .await?;
                let _ = c_events.send(ProgressEvent::Notice(format!(
                    "stop: {:?}",
                    prompt_response.stop_reason
                )));
                Ok::<(), agent_client_protocol::Error>(())
            })
            .await;

        let mut summary = {
            let a = acc.lock().unwrap();
            PhaseRunSummary {
                session_id: a.session_id.clone(),
                tokens: a.tokens,
                cost_usd: a.cost_usd,
                is_error: false,
            }
        };
        if let Err(e) = result {
            summary.is_error = true;
            let _ = events.send(ProgressEvent::Notice(format!("error: {e}")));
            // Surface the tail of the adapter's stderr — the usual place the real
            // cause hides (auth, a crashed agent process, a bad adapter version).
            let tail: Vec<String> = {
                let b = stderr.lock().unwrap();
                b.iter().rev().take(12).rev().cloned().collect()
            };
            for line in tail {
                let _ = events.send(ProgressEvent::Raw(format!("stderr: {line}")));
            }
        }
        Ok(summary)
    }
}

/// Resolve an agent name to its ACP adapter launch recipe. Scoped to the agents
/// ADR-0002 commits to validating; everything else points at the acpx fallback.
fn agent_command(agent: &str) -> Result<AcpAgent> {
    match agent {
        // Node adapter, fetched via npx on first use. We use the
        // @agentclientprotocol build — the one acpx validated on this machine
        // (ADR-0001) — rather than the SDK's `zed_claude_code()` default, whose
        // adapter failed `session/new` here ("Query closed before response
        // received") despite valid `claude` OAuth creds.
        "claude" => AcpAgent::from_str("npx -y @agentclientprotocol/claude-agent-acp")
            .map_err(|e| anyhow!("spawning claude adapter: {e}")),
        // Native ACP server — no adapter, no Node.
        "cursor" => AcpAgent::from_str("cursor-agent acp")
            .map_err(|e| anyhow!("spawning cursor-agent: {e}")),
        other => bail!(
            "the native ACP connector supports `claude` and `cursor` for now (got `{other}`); \
             re-run with `--connector acpx` for other agents"
        ),
    }
}

/// Map one ACP `session/update` to a [`ProgressEvent`] (and fold usage totals
/// into `acc`). Mirrors the acpx connector's mapping so the UI is identical
/// whichever connector ran.
fn handle_update(update: SessionUpdate, events: &UnboundedSender<ProgressEvent>, acc: &Mutex<Acc>) {
    match update {
        SessionUpdate::AgentMessageChunk(chunk) => {
            if let ContentBlock::Text(t) = chunk.content {
                if !t.text.is_empty() {
                    let _ = events.send(ProgressEvent::AgentText(t.text));
                }
            }
        }
        SessionUpdate::AgentThoughtChunk(chunk) => {
            if let ContentBlock::Text(t) = chunk.content {
                let trimmed = t.text.trim();
                if !trimmed.is_empty() {
                    let _ = events.send(ProgressEvent::Notice(format!("💭 {trimmed}")));
                }
            }
        }
        SessionUpdate::ToolCall(tc) => {
            if tc.kind == ToolKind::Edit {
                if let Some(loc) = tc.locations.first() {
                    let _ = events.send(ProgressEvent::FileEdit {
                        path: loc.path.display().to_string(),
                    });
                    return;
                }
            }
            let _ = events.send(ProgressEvent::ToolCall {
                name: tc.title,
                detail: kind_str(tc.kind).to_string(),
            });
        }
        SessionUpdate::ToolCallUpdate(tcu) if tcu.fields.status == Some(ToolCallStatus::Failed) => {
            let title = tcu.fields.title.unwrap_or_else(|| "tool".to_string());
            let _ = events.send(ProgressEvent::Notice(format!("✗ {title} failed")));
        }
        SessionUpdate::Plan(_) => {
            let _ = events.send(ProgressEvent::Notice("plan updated".to_string()));
        }
        SessionUpdate::UsageUpdate(u) => {
            let mut a = acc.lock().unwrap();
            // `used` is the context total; the last update carries the run total.
            a.tokens = Some(u.used);
            if let Some(cost) = u.cost {
                a.cost_usd = Some(cost.amount);
            }
        }
        // tool_call_update without a failure, user echoes, mode/command/config
        // updates, and any future #[non_exhaustive] variants: protocol noise.
        _ => {}
    }
}

/// Decide a permission outcome from the run's posture. Factored out so a future
/// Rust-native policy evaluator can replace this without touching the trait.
fn decide(req: &RequestPermissionRequest, posture: Posture) -> RequestPermissionOutcome {
    let allow = match posture {
        Posture::ApproveAll => true,
        Posture::DenyAll => false,
        // Headless, there is no one to prompt: approve non-mutating tools, deny
        // the rest (mirrors acpx's `--approve-reads` + deny-on-no-prompt).
        Posture::ApproveReads => matches!(
            req.tool_call.fields.kind.unwrap_or(ToolKind::Other),
            ToolKind::Read | ToolKind::Fetch | ToolKind::Search
        ),
    };
    match pick(&req.options, allow) {
        Some(id) => RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(id)),
        None => RequestPermissionOutcome::Cancelled,
    }
}

/// Pick an allow/reject option, preferring the one-shot variant over "always"
/// so an unattended run never persists a standing grant.
fn pick(options: &[PermissionOption], allow: bool) -> Option<PermissionOptionId> {
    let (once, always) = if allow {
        (
            PermissionOptionKind::AllowOnce,
            PermissionOptionKind::AllowAlways,
        )
    } else {
        (
            PermissionOptionKind::RejectOnce,
            PermissionOptionKind::RejectAlways,
        )
    };
    options
        .iter()
        .find(|o| o.kind == once)
        .or_else(|| options.iter().find(|o| o.kind == always))
        .map(|o| o.option_id.clone())
}

fn kind_str(kind: ToolKind) -> &'static str {
    match kind {
        ToolKind::Read => "read",
        ToolKind::Edit => "edit",
        ToolKind::Delete => "delete",
        ToolKind::Move => "move",
        ToolKind::Search => "search",
        ToolKind::Execute => "execute",
        ToolKind::Think => "think",
        ToolKind::Fetch => "fetch",
        ToolKind::SwitchMode => "switch_mode",
        // Other + any future #[non_exhaustive] kinds: no detail, just the title.
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc::unbounded_channel;

    /// Run one update through the mapper and collect what it produced.
    fn drain(update: SessionUpdate) -> (Acc, Vec<ProgressEvent>) {
        let (tx, mut rx) = unbounded_channel();
        let acc = Mutex::new(Acc::default());
        handle_update(update, &tx, &acc);
        drop(tx);
        let mut evs = Vec::new();
        while let Ok(e) = rx.try_recv() {
            evs.push(e);
        }
        (acc.into_inner().unwrap(), evs)
    }

    // Representative ACP v1 `session/update` payloads, parsed through the real
    // schema types (so this also pins the wire shape). Replace with lines
    // captured from a real claude/cursor run during ADR-0002 validation.
    fn upd(json: &str) -> SessionUpdate {
        serde_json::from_str(json).expect("valid ACP session update")
    }

    #[test]
    fn maps_agent_text() {
        let (_a, evs) = drain(upd(
            r#"{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"READY"}}"#,
        ));
        assert!(evs
            .iter()
            .any(|e| matches!(e, ProgressEvent::AgentText(t) if t == "READY")));
    }

    #[test]
    fn maps_tool_call_and_edit() {
        let (_a, evs) = drain(upd(
            r#"{"sessionUpdate":"tool_call","toolCallId":"t1","title":"Read foo.rs","kind":"read"}"#,
        ));
        assert!(evs
            .iter()
            .any(|e| matches!(e, ProgressEvent::ToolCall { name, .. } if name == "Read foo.rs")));

        let (_a, evs) = drain(upd(
            r#"{"sessionUpdate":"tool_call","toolCallId":"t2","title":"Edit bar.rs","kind":"edit","locations":[{"path":"bar.rs"}]}"#,
        ));
        assert!(evs
            .iter()
            .any(|e| matches!(e, ProgressEvent::FileEdit { path } if path == "bar.rs")));
    }

    #[test]
    fn maps_usage_cost_and_tokens() {
        let (a, _evs) = drain(upd(
            r#"{"sessionUpdate":"usage_update","used":18007,"size":200000,"cost":{"amount":0.0682,"currency":"USD"}}"#,
        ));
        assert_eq!(a.tokens, Some(18007));
        assert!((a.cost_usd.unwrap() - 0.0682).abs() < 1e-9);
    }

    #[test]
    fn maps_failed_tool_update() {
        let (_a, evs) = drain(upd(
            r#"{"sessionUpdate":"tool_call_update","toolCallId":"t3","status":"failed","title":"Edit x"}"#,
        ));
        assert!(evs
            .iter()
            .any(|e| matches!(e, ProgressEvent::Notice(n) if n.contains("failed"))));
    }

    fn perm_req(kind: &str) -> RequestPermissionRequest {
        serde_json::from_str(&format!(
            r#"{{"sessionId":"s","toolCall":{{"toolCallId":"t","kind":"{kind}"}},"options":[{{"optionId":"allow","name":"Allow","kind":"allow_once"}},{{"optionId":"reject","name":"Reject","kind":"reject_once"}}]}}"#
        ))
        .expect("valid permission request")
    }

    fn selected(outcome: RequestPermissionOutcome) -> String {
        match outcome {
            RequestPermissionOutcome::Selected(s) => s.option_id.to_string(),
            other => panic!("expected Selected, got {other:?}"),
        }
    }

    #[test]
    fn approve_all_selects_allow() {
        assert_eq!(
            selected(decide(&perm_req("edit"), Posture::ApproveAll)),
            "allow"
        );
    }

    #[test]
    fn deny_all_selects_reject() {
        assert_eq!(
            selected(decide(&perm_req("read"), Posture::DenyAll)),
            "reject"
        );
    }

    #[test]
    fn approve_reads_allows_read_denies_edit() {
        assert_eq!(
            selected(decide(&perm_req("read"), Posture::ApproveReads)),
            "allow"
        );
        assert_eq!(
            selected(decide(&perm_req("edit"), Posture::ApproveReads)),
            "reject"
        );
    }

    // ---- Live smoke tests ----
    // Ignored by default: each spawns a real agent adapter, so it needs the
    // agent installed + logged in, network, and a fraction of a cent. Run one to
    // capture real `session/update` lines for the assertions above:
    //   cargo test native_acp::tests::live_cursor -- --ignored --nocapture
    // Drives a trivial prompt in a temp dir under `deny-all`, so it mutates
    // nothing; it asserts only that a real turn produced progress events.

    #[tokio::test]
    #[ignore = "live: spawns a real agent (auth + network + spend)"]
    async fn live_cursor_smoke() {
        live_smoke("cursor").await;
    }

    #[tokio::test]
    #[ignore = "live: spawns a real agent (auth + network + spend)"]
    async fn live_claude_smoke() {
        live_smoke("claude").await;
    }

    async fn live_smoke(agent: &str) {
        use std::time::Duration;

        let dir = std::env::temp_dir().join("junji-acp-smoke");
        std::fs::create_dir_all(&dir).unwrap();

        let (tx, mut rx) = unbounded_channel();
        let drain = tokio::spawn(async move {
            let mut events = Vec::new();
            while let Some(e) = rx.recv().await {
                eprintln!("EVENT {e:?}");
                events.push(e);
            }
            events
        });

        let req = PhaseRequest {
            repo: dir,
            agent: agent.to_string(),
            prompt: "Reply with exactly the word READY and nothing else. \
                     Do not call any tools or edit any files."
                .to_string(),
            permission: PermissionMode::DenyAll,
        };

        let conn = NativeAcpConnector;
        let summary = tokio::time::timeout(Duration::from_secs(120), conn.run_phase(req, tx))
            .await
            .expect("timed out waiting for the agent")
            .expect("run_phase returned an error");

        let events = drain.await.unwrap();
        eprintln!("SUMMARY {summary:?}");
        assert!(!events.is_empty(), "expected at least one progress event");
    }
}
