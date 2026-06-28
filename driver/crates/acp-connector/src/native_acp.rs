//! native_acp connector — drives a coding agent by speaking ACP directly through
//! the `agent-client-protocol` crate. The sole connector since ADR-0003.
//!
//! The driver *is* the ACP client: it spawns the agent's ACP adapter, runs
//! `initialize` → `session/new` → `session/prompt`, maps `session/update`
//! notifications to our agent-agnostic [`ProgressEvent`], and answers
//! `session/request_permission` from the run's [`PermissionMode`].
//!
//! Adapter recipes: Claude through the Node `@agentclientprotocol/claude-agent-acp`
//! adapter (the build validated here in ADR-0001; the SDK's `zed_claude_code()`
//! default failed `session/new` in our env), Cursor through its own native
//! `cursor-agent acp` server (no Node). Only claude + cursor are supported;
//! codex/gemini need their adapter recipe added here (ADR-0003).
//!
//! Known gaps:
//! - **No `--max-turns` backstop**: ACP has no turn cap; runaway protection is
//!   the supervisor's stall guard plus (interactively) the human. A wall-clock
//!   timeout is the future backstop.
//! - **No fine-grained permission policy**: the three coarse postures
//!   (approve-all / approve-reads / deny-all) are the whole surface. The
//!   `request_permission` decision is factored into [`decide`] so a Rust-native
//!   policy evaluator can slot in later without touching the trait (ADR-0003).
//! - **cost/tokens depend on the agent** emitting `usage_update` (standard ACP,
//!   but optional); absent it, the ledger fields stay `None`.

use crate::{AgentConnector, PermissionMode, ProgressEvent, TurnRequest, TurnSummary};
use agent_client_protocol::schema::v1::{
    ContentBlock, InitializeRequest, NewSessionRequest, PermissionOption, PermissionOptionId,
    PermissionOptionKind, PromptRequest, RequestPermissionOutcome, RequestPermissionRequest,
    RequestPermissionResponse, SelectedPermissionOutcome, SessionConfigId, SessionConfigKind,
    SessionConfigOption, SessionConfigOptionCategory, SessionConfigSelectOptions,
    SessionConfigValueId, SessionId, SessionNotification, SessionUpdate,
    SetSessionConfigOptionRequest, TextContent, ToolCallStatus, ToolKind,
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
/// [`PermissionMode`].
#[derive(Clone, Copy)]
enum Posture {
    ApproveAll,
    ApproveReads,
    DenyAll,
}

/// Run totals gathered from notifications/responses while the connection runs,
/// then folded into a [`TurnSummary`]. For the ledger and UI only.
#[derive(Default)]
struct Acc {
    session_id: Option<String>,
    /// The running model id, read from the session's `Model` config option.
    model: Option<String>,
    tokens: Option<u64>,
    cost_usd: Option<f64>,
}

#[async_trait]
impl AgentConnector for NativeAcpConnector {
    async fn run_turn(
        &self,
        req: TurnRequest,
        events: UnboundedSender<ProgressEvent>,
    ) -> Result<TurnSummary> {
        let posture = match &req.permission {
            PermissionMode::ApproveAll => Posture::ApproveAll,
            PermissionMode::ApproveReads => Posture::ApproveReads,
            PermissionMode::DenyAll => Posture::DenyAll,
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
        let want_model = req.model.clone();
        let want_effort = req.effort.clone();
        let agent_name = req.agent.clone();

        let acc = Arc::new(Mutex::new(Acc::default()));
        let n_events = events.clone();
        let n_acc = acc.clone();
        let c_events = events.clone();
        let c_acc = acc.clone();

        // Drive the ACP client to completion: the connection (and the adapter
        // child) is dropped when this future resolves or is cancelled, so an
        // abort kills the agent rather than orphaning it.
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
                let mut current_options = session.config_options.unwrap_or_default();
                let sid = session.session_id;
                c_acc.lock().unwrap().session_id = Some(sid.to_string());

                // Report the running model, and honor model + effort *before*
                // prompting — a value the agent can't set halts the phase without
                // spending a turn. Effort validates against the post-model options,
                // since a model switch can change which thought levels are offered.
                if let Some(m) = select_config(&current_options, SessionConfigOptionCategory::Model)
                {
                    report_model(&m.current, &c_events, &c_acc);
                }
                if let Some(after) = set_select(
                    &conn,
                    &sid,
                    &current_options,
                    SessionConfigOptionCategory::Model,
                    &want_model,
                    "model",
                    &agent_name,
                )
                .await?
                {
                    current_options = after;
                    if let Some(m) =
                        select_config(&current_options, SessionConfigOptionCategory::Model)
                    {
                        report_model(&m.current, &c_events, &c_acc);
                    }
                }
                if let Some(after) = set_select(
                    &conn,
                    &sid,
                    &current_options,
                    SessionConfigOptionCategory::ThoughtLevel,
                    &want_effort,
                    "effort",
                    &agent_name,
                )
                .await?
                {
                    if let Some(e) =
                        select_config(&after, SessionConfigOptionCategory::ThoughtLevel)
                    {
                        let _ = c_events
                            .send(ProgressEvent::Notice(format!("effort: {}", e.current.0)));
                    }
                }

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
            TurnSummary {
                session_id: a.session_id.clone(),
                model: a.model.clone(),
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

/// Resolve an agent name to its ACP adapter launch recipe. Scoped to claude +
/// cursor (ADR-0003); everything else is unsupported until its recipe is added.
fn agent_command(agent: &str) -> Result<AcpAgent> {
    match agent {
        // Node adapter, fetched via npx on first use. We use the
        // @agentclientprotocol build — the one validated on this machine
        // (ADR-0001) — rather than the SDK's `zed_claude_code()` default, whose
        // adapter failed `session/new` here ("Query closed before response
        // received") despite valid `claude` OAuth creds.
        "claude" => AcpAgent::from_str("npx -y @agentclientprotocol/claude-agent-acp")
            .map_err(|e| anyhow!("spawning claude adapter: {e}")),
        // Native ACP server — no adapter, no Node.
        "cursor" => AcpAgent::from_str("cursor-agent acp")
            .map_err(|e| anyhow!("spawning cursor-agent: {e}")),
        other => bail!(
            "only `claude` and `cursor` are supported (got `{other}`); \
             codex/gemini need their adapter recipe added here (ADR-0003)"
        ),
    }
}

/// A Select-type session-config option for some category (Model, ThoughtLevel, …),
/// distilled so the connector can report the current value and validate a requested
/// one without knowing any value names — the offered values come from the agent at
/// run time (ADR-0003).
struct SelectConfig {
    config_id: SessionConfigId,
    current: SessionConfigValueId,
    /// Every value id the agent offers for this selector.
    values: Vec<SessionConfigValueId>,
}

impl SelectConfig {
    /// Does the agent offer this value?
    fn has(&self, value: &str) -> bool {
        self.values.iter().any(|v| v.0.as_ref() == value)
    }

    /// The offered values, comma-joined — for the "not offered" error.
    fn available(&self) -> String {
        self.values
            .iter()
            .map(|v| v.0.as_ref())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Pull the Select option of `category` out of a session's config options. Takes a
/// slice by reference so several categories (model, effort) can be read from one
/// list. `None` if the agent offers no selector for that category.
fn select_config(
    options: &[SessionConfigOption],
    category: SessionConfigOptionCategory,
) -> Option<SelectConfig> {
    options.iter().find_map(|opt| {
        if opt.category.as_ref() != Some(&category) {
            return None;
        }
        let SessionConfigKind::Select(select) = &opt.kind else {
            return None;
        };
        let values = match &select.options {
            SessionConfigSelectOptions::Ungrouped(opts) => {
                opts.iter().map(|o| o.value.clone()).collect()
            }
            SessionConfigSelectOptions::Grouped(groups) => groups
                .iter()
                .flat_map(|g| g.options.iter().map(|o| o.value.clone()))
                .collect(),
            // #[non_exhaustive]: an options shape we don't know ⇒ nothing to offer.
            _ => Vec::new(),
        };
        Some(SelectConfig {
            config_id: opt.id.clone(),
            current: select.current_value.clone(),
            values,
        })
    })
}

/// Set the Select option of `category` to `want` (if any), validating against what
/// the agent offers and returning the post-set options. A `want` the agent doesn't
/// offer is a pre-prompt error, so an unhonorable request halts the turn before it
/// is spent (the same discipline as `--model`, ADR-0003). `label` names the knob in
/// the error (`model`, `effort`). `Ok(None)` ⇒ nothing requested, nothing changed.
async fn set_select(
    conn: &ConnectionTo<Agent>,
    sid: &SessionId,
    options: &[SessionConfigOption],
    category: SessionConfigOptionCategory,
    want: &Option<String>,
    label: &str,
    agent_name: &str,
) -> Result<Option<Vec<SessionConfigOption>>, agent_client_protocol::Error> {
    let Some(want) = want else {
        return Ok(None);
    };
    let Some(sc) = select_config(options, category) else {
        return Err(agent_client_protocol::Error::new(
            -32602,
            format!("{label} `{want}` requested, but agent `{agent_name}` exposes no {label} selection over ACP"),
        ));
    };
    if !sc.has(want) {
        return Err(agent_client_protocol::Error::new(
            -32602,
            format!(
                "{label} `{want}` not offered by `{agent_name}`; available: {}",
                sc.available()
            ),
        ));
    }
    let resp = conn
        .send_request(SetSessionConfigOptionRequest::new(
            sid.clone(),
            sc.config_id.clone(),
            SessionConfigValueId::new(want.as_str()),
        ))
        .block_task()
        .await?;
    Ok(Some(resp.config_options))
}

/// Emit the running model as a [`ProgressEvent`] and record it for the summary.
fn report_model(
    value: &SessionConfigValueId,
    events: &UnboundedSender<ProgressEvent>,
    acc: &Mutex<Acc>,
) {
    let model = value.0.to_string();
    let _ = events.send(ProgressEvent::Model(model.clone()));
    acc.lock().unwrap().model = Some(model);
}

/// Map one ACP `session/update` to a [`ProgressEvent`] (and fold usage totals
/// into `acc`) — the normalized surface the UI and ledger consume.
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
            // Mirror AgentMessageChunk: forward raw streaming text so the consumer
            // coalesces it into flowing lines, rather than trimming each tiny delta
            // into its own one-word line. The `Thought` kind carries the "this is
            // reasoning" signal — no marker baked into the text.
            if let ContentBlock::Text(t) = chunk.content {
                if !t.text.is_empty() {
                    let _ = events.send(ProgressEvent::Thought(t.text));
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
            // Two consumers, one notification. Fold the totals into the summary for
            // the ledger (`used` is the context total; the last update carries the
            // run total), and forward the live occupancy as a side-band event so the
            // UI can drive a context-window gauge while the turn is still running.
            {
                let mut a = acc.lock().unwrap();
                a.tokens = Some(u.used);
                if let Some(cost) = &u.cost {
                    a.cost_usd = Some(cost.amount);
                }
            }
            let _ = events.send(ProgressEvent::Usage {
                used: u.used,
                size: u.size,
            });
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
        // the rest (the `--approve-reads` posture: deny on no prompt).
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
        let (a, evs) = drain(upd(
            r#"{"sessionUpdate":"usage_update","used":18007,"size":200000,"cost":{"amount":0.0682,"currency":"USD"}}"#,
        ));
        // Folded into the summary for the ledger…
        assert_eq!(a.tokens, Some(18007));
        assert!((a.cost_usd.unwrap() - 0.0682).abs() < 1e-9);
        // …and forwarded live, carrying the window `size` for the gauge.
        assert!(evs
            .iter()
            .any(|e| matches!(e, ProgressEvent::Usage { used, size } if *used == 18007 && *size == 200000)));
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

    #[test]
    fn select_config_reads_the_right_category() {
        use agent_client_protocol::schema::v1::SessionConfigSelectOption;

        let options = vec![
            // A Mode selector select_config must ignore when asked for model/effort.
            SessionConfigOption::select(
                "mode",
                "Mode",
                "ask",
                vec![SessionConfigSelectOption::new("ask", "Ask")],
            )
            .category(SessionConfigOptionCategory::Mode),
            // The Model selector.
            SessionConfigOption::select(
                "model",
                "Model",
                "opus",
                vec![
                    SessionConfigSelectOption::new("opus", "Claude Opus"),
                    SessionConfigSelectOption::new("sonnet", "Claude Sonnet"),
                ],
            )
            .category(SessionConfigOptionCategory::Model),
            // The ThoughtLevel (effort) selector.
            SessionConfigOption::select(
                "effort",
                "Thinking",
                "high",
                vec![
                    SessionConfigSelectOption::new("low", "Low"),
                    SessionConfigSelectOption::new("high", "High"),
                ],
            )
            .category(SessionConfigOptionCategory::ThoughtLevel),
        ];

        let mc =
            select_config(&options, SessionConfigOptionCategory::Model).expect("a Model option");
        assert_eq!(mc.current.0.as_ref(), "opus");
        assert!(mc.has("opus") && mc.has("sonnet"));
        assert!(!mc.has("haiku"));
        assert_eq!(mc.available(), "opus, sonnet");

        let ec = select_config(&options, SessionConfigOptionCategory::ThoughtLevel)
            .expect("a ThoughtLevel option");
        assert_eq!(ec.current.0.as_ref(), "high");
        assert!(ec.has("low") && ec.has("high") && !ec.has("medium"));

        // A category the agent doesn't offer, and an empty list, both ⇒ None.
        let model_only = vec![SessionConfigOption::select(
            "model",
            "Model",
            "opus",
            vec![SessionConfigSelectOption::new("opus", "Opus")],
        )
        .category(SessionConfigOptionCategory::Model)];
        assert!(select_config(&model_only, SessionConfigOptionCategory::ThoughtLevel).is_none());
        assert!(select_config(&[], SessionConfigOptionCategory::Model).is_none());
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
        let s = live_smoke("cursor", None).await;
        assert!(!s.is_error);
    }

    #[tokio::test]
    #[ignore = "live: spawns a real agent (auth + network + spend)"]
    async fn live_claude_smoke() {
        let s = live_smoke("claude", None).await;
        assert!(!s.is_error);
    }

    // Exercises the --model *set* path against a real claude adapter: pick a model
    // and confirm the session reports it back. Adjust the id if claude's menu changes.
    #[tokio::test]
    #[ignore = "live: spawns a real agent (auth + network + spend)"]
    async fn live_claude_model_smoke() {
        // A real id from claude's menu (default, opus[1m], sonnet, sonnet[1m], haiku).
        let s = live_smoke("claude", Some("haiku")).await;
        assert!(!s.is_error, "selecting a real model should not error");
        assert_eq!(
            s.model.as_deref(),
            Some("haiku"),
            "the session should report the model we set"
        );
    }

    async fn live_smoke(agent: &str, model: Option<&str>) -> TurnSummary {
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

        let req = TurnRequest {
            repo: dir,
            agent: agent.to_string(),
            model: model.map(str::to_string),
            effort: None,
            prompt: "Reply with exactly the word READY and nothing else. \
                     Do not call any tools or edit any files."
                .to_string(),
            permission: PermissionMode::DenyAll,
        };

        let conn = NativeAcpConnector;
        let summary = tokio::time::timeout(Duration::from_secs(120), conn.run_turn(req, tx))
            .await
            .expect("timed out waiting for the agent")
            .expect("run_turn returned an error");

        let events = drain.await.unwrap();
        eprintln!("SUMMARY {summary:?}");
        assert!(!events.is_empty(), "expected at least one progress event");
        summary
    }
}
