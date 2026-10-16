//! native_acp connector — drives a coding agent by speaking ACP directly through
//! the `agent-client-protocol` crate. The sole connector since ADR-0003.
//!
//! The driver *is* the ACP client: it spawns the agent's ACP adapter, runs
//! `initialize` → `session/resume` or `session/load` or `session/new` → `session/prompt`, maps `session/update`
//! notifications to our agent-agnostic [`ProgressEvent`], and answers
//! `session/request_permission` from the run's [`PermissionMode`].
//!
//! Adapter recipes: Claude and Codex through Node npm adapters (prefer a
//! PATH-installed binary; else `npx -y` — `@agentclientprotocol/claude-agent-acp`
//! / `@agentclientprotocol/codex-acp`). Cursor and OpenCode through their own
//! native ACP servers (`cursor-agent acp` and `opencode acp`, respectively;
//! no Node). Gemini needs its adapter recipe added here (ADR-0003).
//!
//! Known gaps:
//! - **No `--max-turns` backstop**: ACP has no turn cap; runaway protection is
//!   the supervisor's stall guard, the wall-clock turn timeout
//!   ([`DEFAULT_TURN_TIMEOUT`](crate::DEFAULT_TURN_TIMEOUT)), plus (interactively)
//!   the human.
//! - **Limited permission policy**: the coarse postures and an MCP-server-only posture
//!   (approve-all / approve-reads / deny-all) are the whole surface. The
//!   `request_permission` decision is factored into [`decide`] so a Rust-native
//!   policy evaluator can slot in later without touching the trait (ADR-0003).
//! - **cost/tokens depend on the agent** emitting `usage_update` (standard ACP,
//!   but optional); absent it, the ledger fields stay `None`.

use crate::live_session::{self, ReattachKind};
use crate::{
    AgentConnector, McpServer, ModelInfo, ModelMenu, PermissionMode, ProgressEmitter,
    ProgressEvent, SessionOptionInfo, SessionOptionsMenu, TurnRequest, TurnSummary,
    DEFAULT_TURN_TIMEOUT,
};
use agent_client_protocol::schema::v1::{
    AgentCapabilities, ContentBlock, EnvVariable, HttpHeader, InitializeRequest,
    LoadSessionRequest, McpServer as AcpMcpServer, McpServerHttp, McpServerSse, McpServerStdio,
    NewSessionRequest, PermissionOption, PermissionOptionId, PermissionOptionKind, PromptRequest,
    RequestPermissionOutcome, RequestPermissionRequest, RequestPermissionResponse,
    ResumeSessionRequest, SelectedPermissionOutcome, SessionConfigId, SessionConfigKind,
    SessionConfigOption, SessionConfigOptionCategory, SessionConfigOptionValue,
    SessionConfigSelectOption, SessionConfigSelectOptions, SessionConfigValueId, SessionId,
    SessionNotification, SessionUpdate, SetSessionConfigOptionRequest, TextContent, ToolCallStatus,
    ToolKind,
};
use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::{AcpAgent, Agent, Client, ConnectionTo, LineDirection, Responder};
use anyhow::{anyhow, bail, Result};
use async_trait::async_trait;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command as StdCommand, Stdio};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
#[cfg(test)]
use std::time::Instant;
use tokio::sync::mpsc::Sender;

/// `_meta` map alias (ACP's `Meta = serde_json::Map<String, Value>`) — kept local so
/// the metadata parser doesn't depend on the crate's re-export path.
type MetaMap = serde_json::Map<String, serde_json::Value>;

/// Drives a coding agent over native ACP. No configuration yet; the adapter
/// recipe is chosen per `agent` name at run time (see [`agent_command`]).
pub struct NativeAcpConnector;

impl Clone for NativeAcpConnector {
    fn clone(&self) -> Self {
        Self
    }
}

/// How the `request_permission` callback should answer, distilled from
/// [`PermissionMode`].
#[derive(Clone)]
enum Posture {
    ApproveAll,
    ApproveReads,
    ApproveMcp(Vec<String>),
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
    /// The running model's context-window size: the live `usage_update.size` if the
    /// agent streams one, else the model's *declared* window parsed at session open.
    context_size: Option<u64>,
    cost_usd: Option<f64>,
}

#[async_trait]
impl AgentConnector for NativeAcpConnector {
    async fn run_turn(
        &self,
        req: TurnRequest,
        events: Sender<ProgressEvent>,
    ) -> Result<TurnSummary> {
        let TurnRequest {
            repo,
            agent: agent_name,
            model: want_model,
            effort: want_effort,
            session_options: want_session_options,
            mcp_servers,
            timeout,
            prompt,
            permission,
            live_session_path,
            resume_session_id,
            continuation_prompt,
        } = req;
        let retain_session = continuation_prompt.is_some();
        let has_mcp_servers =
            !mcp_servers.is_empty() || matches!(&permission, PermissionMode::ApproveMcpServer(_));
        let posture = match permission {
            PermissionMode::ApproveAll => Posture::ApproveAll,
            PermissionMode::ApproveReads => Posture::ApproveReads,
            PermissionMode::ApproveMcp => Posture::ApproveMcp(
                mcp_servers
                    .iter()
                    .map(|server| match server {
                        McpServer::Stdio { name, .. }
                        | McpServer::Http { name, .. }
                        | McpServer::Sse { name, .. } => name.clone(),
                    })
                    .collect(),
            ),
            PermissionMode::ApproveMcpServer(names) => Posture::ApproveMcp(names),
            PermissionMode::DenyAll => Posture::DenyAll,
        };
        let budget = timeout.unwrap_or(DEFAULT_TURN_TIMEOUT);

        // Capture the adapter's stderr into a bounded buffer; surfaced only if
        // the run errors (quiet on success, diagnostic on failure).
        let stderr = Arc::new(Mutex::new(Vec::<String>::new()));
        let agent = {
            let buf = stderr.clone();
            agent_command(&agent_name)?.with_debug(move |line, dir| {
                // MCP adapters can echo headers, URLs, or subprocess environment
                // in diagnostics. Do not retain or surface that raw stderr.
                if dir == LineDirection::Stderr && !has_mcp_servers {
                    let mut b = buf.lock().unwrap();
                    if b.len() < 200 {
                        b.push(line.to_string());
                    }
                }
            })
        };
        // session/new requires an absolute cwd.
        let cwd = std::fs::canonicalize(&repo).unwrap_or(repo);

        let lifecycle = events.clone();
        let emitter = ProgressEmitter::new(events);
        let acc = Arc::new(Mutex::new(Acc::default()));
        let n_events = emitter.clone();
        let n_acc = acc.clone();
        let c_events = emitter.clone();
        let p_events = emitter.clone();
        let c_acc = acc.clone();
        let skip_stream = Arc::new(AtomicBool::new(false));
        let n_skip = skip_stream.clone();
        let persist_agent = agent_name.clone();
        let persist_path = live_session_path.clone();
        let ran_agent = agent_name.clone();

        // Drive the ACP client to completion: the connection (and the adapter
        // child) is dropped when this future resolves or is cancelled, so an
        // abort / timeout kills the agent rather than orphaning it.
        let connect = Client
            .builder()
            .name("yokai")
            .on_receive_notification(
                move |note: SessionNotification, _cx| {
                    let events = n_events.clone();
                    let acc = n_acc.clone();
                    let skip = n_skip.clone();
                    async move {
                        handle_update(note.update, &events, &acc, skip.load(Ordering::Relaxed));
                        Ok::<(), agent_client_protocol::Error>(())
                    }
                },
                agent_client_protocol::on_receive_notification!(),
            )
            .on_receive_request(
                move |req: RequestPermissionRequest,
                      responder: Responder<RequestPermissionResponse>,
                      _cx| {
                    let events = p_events.clone();
                    let posture = posture.clone();
                    async move {
                        callback_ok(
                            responder
                                .respond(RequestPermissionResponse::new(decide(&req, posture))),
                            Some(&events),
                        )
                    }
                },
                agent_client_protocol::on_receive_request!(),
            )
            .connect_with(agent, move |conn: ConnectionTo<Agent>| async move {
                let init = conn
                    .send_request(InitializeRequest::new(ProtocolVersion::V1))
                    .block_task()
                    .await?;
                let (sid, mut current_options, resumed) = open_session(
                    &conn,
                    cwd,
                    &init.agent_capabilities,
                    mcp_servers,
                    resume_session_id.as_deref(),
                    &skip_stream,
                    &c_events,
                )
                .await?;
                {
                    let mut a = c_acc.lock().unwrap();
                    a.session_id = Some(sid.to_string());
                    if !resumed {
                        // A failed load may have replayed usage from the old session.
                        a.tokens = None;
                        a.cost_usd = None;
                    }
                }
                if let Some(path) = persist_path.as_ref() {
                    let saved = live_session::write_atomic(
                        path,
                        &live_session::LiveSession {
                            session_id: sid.to_string(),
                            agent: persist_agent.clone(),
                        },
                    );
                    if retain_session {
                        saved.map_err(|e| {
                            agent_client_protocol::Error::new(-32603, e.to_string())
                        })?;
                    }
                }

                // Identity is lifecycle state: never drop it under stream backpressure.
                let _ = lifecycle
                    .send(ProgressEvent::SessionOpened {
                        agent: persist_agent.clone(),
                        session_id: sid.to_string(),
                        resumed,
                    })
                    .await;
                let replay_usage = {
                    let a = c_acc.lock().unwrap();
                    a.tokens.zip(a.context_size)
                };
                if let Some((used, size)) = replay_usage {
                    let _ = lifecycle.send(ProgressEvent::Usage { used, size }).await;
                }

                // Report the running model, and honor model + session options
                // *before* prompting — a value the agent can't set for an
                // offered selector still halts; a missing ThoughtLevel for
                // `effort` is skipped with a notice (Cursor).
                if let Some(m) = select_config(&current_options, SessionConfigOptionCategory::Model)
                {
                    report_model(&m.current, m.current_context, &c_events, &c_acc);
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
                        report_model(&m.current, m.current_context, &c_events, &c_acc);
                    }
                }
                let _ = apply_session_overrides(
                    &conn,
                    &sid,
                    current_options,
                    &want_effort,
                    &want_session_options,
                    &agent_name,
                    &c_events,
                )
                .await?;

                let prompt = session_prompt(prompt, continuation_prompt, resumed);
                let prompt_response = conn
                    .send_request(PromptRequest::new(
                        sid.clone(),
                        vec![ContentBlock::Text(TextContent::new(prompt))],
                    ))
                    .block_task()
                    .await?;
                c_events.emit(ProgressEvent::Notice(format!(
                    "stop: {:?}",
                    prompt_response.stop_reason
                )));
                Ok::<(), agent_client_protocol::Error>(())
            });

        let result = match tokio::time::timeout(budget, connect).await {
            Ok(r) => r,
            Err(_) => {
                // Dropping the timed-out future drops the ACP connection /
                // kill_on_drop child. Surface a clear halt-friendly notice.
                emitter.emit(ProgressEvent::Notice(format!(
                    "error: agent turn timed out after {}",
                    format_duration(budget)
                )));
                emitter.emit(ProgressEvent::Notice(
                    "reaped agent adapter after turn timeout".into(),
                ));
                emitter.flush();
                let a = acc.lock().unwrap();
                return Ok(TurnSummary {
                    usage_delta: None,
                    session_id: a.session_id.clone(),
                    model: a.model.clone(),
                    tokens: a.tokens,
                    context_size: a.context_size,
                    cost_usd: a.cost_usd,
                    is_error: true,
                    error: Some(format!(
                        "agent turn timed out after {}",
                        format_duration(budget)
                    )),
                    agent: Some(ran_agent.clone()),
                });
            }
        };

        let mut summary = {
            let a = acc.lock().unwrap();
            TurnSummary {
                usage_delta: None,
                session_id: a.session_id.clone(),
                model: a.model.clone(),
                tokens: a.tokens,
                context_size: a.context_size,
                cost_usd: a.cost_usd,
                is_error: false,
                error: None,
                agent: Some(ran_agent),
            }
        };
        if let Err(e) = result {
            summary.is_error = true;
            summary.error = Some(e.to_string());
            emitter.emit(ProgressEvent::Notice(format!("error: {e}")));
            // Surface the tail of the adapter's stderr — the usual place the real
            // cause hides (auth, a crashed agent process, a bad adapter version).
            let tail: Vec<String> = {
                let b = stderr.lock().unwrap();
                b.iter().rev().take(12).rev().cloned().collect()
            };
            for line in tail {
                emitter.emit(ProgressEvent::Raw(format!("stderr: {line}")));
            }
        }
        if let Some(path) = live_session_path.as_ref().filter(|_| !retain_session) {
            live_session::clear_if_finished(path, summary.is_error);
        }
        emitter.emit(ProgressEvent::Notice("agent adapter session closed".into()));
        emitter.flush();
        Ok(summary)
    }

    fn for_parallel(&self) -> Box<dyn AgentConnector> {
        Box::new(NativeAcpConnector)
    }
}

/// Open a session against `agent` and read its model menu — **no prompt is sent**, so no
/// turn runs and nothing is charged; the session (and the adapter child) is dropped the
/// moment the config is read. Powers the `yokai setup` model picker. Requires the agent
/// installed and logged in, exactly like a run; it errors otherwise so the caller can
/// fall back to a free-text model entry. A short timeout keeps a stuck adapter from
/// hanging the wizard.
const LIST_MODELS_TIMEOUT: Duration = Duration::from_secs(12);

pub async fn list_models(agent: &str, repo: &Path) -> Result<ModelMenu> {
    let cmd = resolve_agent_command(agent).await?;
    // session/new requires an absolute cwd.
    let cwd = std::fs::canonicalize(repo).unwrap_or_else(|_| repo.to_path_buf());
    let menu = Arc::new(Mutex::new(ModelMenu::default()));
    let m = menu.clone();

    let connect = Client
        .builder()
        .name("yokai")
        .on_receive_notification(
            move |_note: SessionNotification, _cx| async move {
                Ok::<(), agent_client_protocol::Error>(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .on_receive_request(
            move |_req: RequestPermissionRequest,
                  responder: Responder<RequestPermissionResponse>,
                  _cx| async move {
                callback_ok(
                    responder.respond(RequestPermissionResponse::new(
                        RequestPermissionOutcome::Cancelled,
                    )),
                    None,
                )
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_with(cmd, move |conn: ConnectionTo<Agent>| async move {
            conn.send_request(InitializeRequest::new(ProtocolVersion::V1))
                .block_task()
                .await?;
            let session = conn
                .send_request(NewSessionRequest::new(cwd))
                .block_task()
                .await?;
            *m.lock().unwrap() = model_menu(&session.config_options.unwrap_or_default());
            Ok::<(), agent_client_protocol::Error>(())
        });

    tokio::time::timeout(LIST_MODELS_TIMEOUT, connect)
        .await
        .map_err(|_| anyhow!("listing models for `{agent}` timed out"))?
        .map_err(|e| anyhow!("listing models for `{agent}`: {e}"))?;

    let menu = menu.lock().unwrap().clone();
    Ok(menu)
}

/// Open a session against `agent` and read non-Model session-config options — **no
/// prompt is sent**. Powers the `yokai setup` advanced session-options step (ThoughtLevel,
/// Mode, reasoning/fast, …). Same install/auth requirements as [`list_models`].
pub async fn list_session_options(agent: &str, repo: &Path) -> Result<SessionOptionsMenu> {
    let cmd = resolve_agent_command(agent).await?;
    let cwd = std::fs::canonicalize(repo).unwrap_or_else(|_| repo.to_path_buf());
    let menu = Arc::new(Mutex::new(SessionOptionsMenu::default()));
    let m = menu.clone();

    let connect = Client
        .builder()
        .name("yokai")
        .on_receive_notification(
            move |_note: SessionNotification, _cx| async move {
                Ok::<(), agent_client_protocol::Error>(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .on_receive_request(
            move |_req: RequestPermissionRequest,
                  responder: Responder<RequestPermissionResponse>,
                  _cx| async move {
                callback_ok(
                    responder.respond(RequestPermissionResponse::new(
                        RequestPermissionOutcome::Cancelled,
                    )),
                    None,
                )
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_with(cmd, move |conn: ConnectionTo<Agent>| async move {
            conn.send_request(InitializeRequest::new(ProtocolVersion::V1))
                .block_task()
                .await?;
            let session = conn
                .send_request(NewSessionRequest::new(cwd))
                .block_task()
                .await?;
            *m.lock().unwrap() = session_options_menu(&session.config_options.unwrap_or_default());
            Ok::<(), agent_client_protocol::Error>(())
        });

    tokio::time::timeout(LIST_MODELS_TIMEOUT, connect)
        .await
        .map_err(|_| anyhow!("listing session options for `{agent}` timed out"))?
        .map_err(|e| anyhow!("listing session options for `{agent}`: {e}"))?;

    let menu = menu.lock().unwrap().clone();
    Ok(menu)
}

/// Resolve an agent name to its ACP adapter launch recipe. Scoped to Claude,
/// Cursor, OpenCode, and Codex (ADR-0003); everything else is unsupported until
/// its recipe is added.
async fn resolve_agent_command(agent: &str) -> Result<AcpAgent> {
    let name = agent.to_string();
    tokio::task::spawn_blocking(move || agent_command(&name))
        .await
        .map_err(|e| anyhow!("resolving `{agent}`: {e}"))?
}

fn agent_command(agent: &str) -> Result<AcpAgent> {
    match agent {
        "claude" => npx_acp_adapter("claude-agent-acp", "@agentclientprotocol/claude-agent-acp"),
        "codex" => npx_acp_adapter("codex-acp", "@agentclientprotocol/codex-acp"),
        // Native ACP server — no adapter, no Node.
        "cursor" => AcpAgent::from_str("cursor-agent acp")
            .map_err(|e| anyhow!("spawning cursor-agent: {e}")),
        // Native ACP server — no adapter, no Node. OpenCode documents this
        // stdio JSON-RPC entry point at https://opencode.ai/docs/acp/.
        "opencode" => AcpAgent::from_str("opencode acp")
            .map_err(|e| anyhow!("spawning OpenCode ACP server: {e}")),
        other => bail!(
            "only `claude`, `cursor`, `opencode`, and `codex` are supported \
             (got `{other}`); gemini needs its adapter recipe added here (ADR-0003)"
        ),
    }
}

/// Prefer a PATH-installed adapter binary, else `npx -y`. Do not probe with
/// `npx --no-install --help`: that spawn inherits the TTY by default and can
/// freeze a TUI (or stall two seconds) before the ACP session even opens.
/// Shared by Claude and Codex (both Node npm adapters).
fn npx_acp_adapter(bin: &str, pkg: &str) -> Result<AcpAgent> {
    if which_bin(bin).is_some() {
        return AcpAgent::from_str(bin).map_err(|e| anyhow!("spawning {bin}: {e}"));
    }
    AcpAgent::from_str(&format!("npx -y {pkg}")).map_err(|e| anyhow!("spawning {bin}: {e}"))
}

fn which_bin(name: &str) -> Option<PathBuf> {
    let Ok(output) = StdCommand::new("which")
        .arg(name)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
    else {
        return None;
    };
    if !output.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if path.is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    }
}

#[cfg(test)]
const NPX_CACHE_PROBE_TIMEOUT: Duration = Duration::from_secs(2);

/// Used by tests to prove the probe times out instead of hanging. Launch no
/// longer calls this (see [`npx_acp_adapter`]).
#[cfg(test)]
fn npx_package_cached(pkg: &str) -> bool {
    let mut child = match StdCommand::new("npx")
        .args(["--no-install", pkg, "--help"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return false,
    };
    wait_child_with_timeout(&mut child, NPX_CACHE_PROBE_TIMEOUT).is_some_and(|s| s.success())
}

/// Wait up to `timeout` for `child` to exit. Kills it on timeout and returns
/// `None` so callers treat the probe as a miss.
#[cfg(test)]
fn wait_child_with_timeout(
    child: &mut std::process::Child,
    timeout: Duration,
) -> Option<std::process::ExitStatus> {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => return None,
        }
    }
}

fn format_duration(d: Duration) -> String {
    let secs = d.as_secs();
    if secs >= 3600 {
        format!("{}h{}m", secs / 3600, (secs % 3600) / 60)
    } else if secs >= 60 {
        format!("{}m", secs / 60)
    } else {
        format!("{secs}s")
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
    /// The current value's declared context window, parsed from its metadata. Only
    /// ever populated for a Model selector (other categories carry no window);
    /// `None` when nothing parseable is present (e.g. claude's opaque ids).
    current_context: Option<u64>,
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
        let select_options = select_options(select);
        let values = select_options.iter().map(|o| o.value.clone()).collect();
        let current_context = select_options
            .iter()
            .find(|o| o.value.0.as_ref() == select.current_value.0.as_ref())
            .and_then(|o| {
                model_context_window(
                    o.value.0.as_ref(),
                    o.description.as_deref(),
                    o.meta.as_ref(),
                )
            });
        Some(SelectConfig {
            config_id: opt.id.clone(),
            current: select.current_value.clone(),
            values,
            current_context,
        })
    })
}

/// Flatten a select's options (grouped or ungrouped) into one ref list. Returns empty
/// for any future `#[non_exhaustive]` options shape we don't know how to read.
fn select_options(
    select: &agent_client_protocol::schema::v1::SessionConfigSelect,
) -> Vec<&SessionConfigSelectOption> {
    match &select.options {
        SessionConfigSelectOptions::Ungrouped(opts) => opts.iter().collect(),
        SessionConfigSelectOptions::Grouped(groups) => {
            groups.iter().flat_map(|g| g.options.iter()).collect()
        }
        _ => Vec::new(),
    }
}

/// Parse a context-window size (in tokens) from a model's metadata, trying its id, then
/// its description, then its `_meta`. Prefers an explicit `context=…` pair (cursor), then
/// a bare bracket suffix like `opus[1m]` (claude), then `_meta`. A version digit in the
/// bare id (the `4` in `claude-4`) is never mistaken for a window size.
fn model_context_window(
    id: &str,
    description: Option<&str>,
    meta: Option<&MetaMap>,
) -> Option<u64> {
    window_from_pairs(id)
        .or_else(|| window_from_bracket_suffix(id))
        .or_else(|| description.and_then(window_from_pairs))
        .or_else(|| description.and_then(window_from_bracket_suffix))
        .or_else(|| meta.and_then(window_from_meta))
}

/// Read a `context=…` value from `key=value` pairs embedded in a string — the form
/// cursor bakes into its model id (`claude-sonnet-4-6[thinking=true,context=200k]`).
/// Splits on bracket/comma/space punctuation so unrelated pairs (`thinking=true`) and
/// version digits are ignored. The "strip the window from the model" the picker asks for.
fn window_from_pairs(s: &str) -> Option<u64> {
    s.split(['[', ']', ',', ';', ' ', '(', ')', '{', '}'])
        .filter_map(|kv| kv.split_once('='))
        .find_map(|(k, v)| {
            matches!(
                k.trim().to_ascii_lowercase().as_str(),
                "context" | "context_window" | "contextwindow" | "ctx" | "window"
            )
            .then(|| parse_token_count(v))
            .flatten()
        })
}

/// Claude-style window baked into the id as a bare bracket suffix: `opus[1m]`,
/// `sonnet[200k]`. Only the *last* `[…]` segment is considered, and only when it is a
/// lone token-count (no `=`), so `name[thinking=true]` and bare versioned ids stay None.
fn window_from_bracket_suffix(s: &str) -> Option<u64> {
    let start = s.rfind('[')?;
    let end = s[start + 1..].find(']')? + start + 1;
    let inner = s[start + 1..end].trim();
    if inner.is_empty() || inner.contains('=') {
        return None;
    }
    // A multi-token bracket (`1m,thinking`) is not a bare window suffix.
    if inner.contains(',') || inner.contains(';') || inner.contains(' ') {
        return None;
    }
    parse_token_count(inner)
}

/// Read a context window from an `_meta` map: the first context-ish key whose value is a
/// number (or a token-count string like `"200k"`).
fn window_from_meta(meta: &MetaMap) -> Option<u64> {
    const KEYS: &[&str] = &[
        "context_window",
        "contextWindow",
        "context",
        "window",
        "context_length",
        "contextLength",
        "max_tokens",
        "maxTokens",
    ];
    KEYS.iter().find_map(|k| {
        let v = meta.get(*k)?;
        v.as_u64()
            .filter(|n| *n > 0)
            .or_else(|| v.as_str().and_then(parse_token_count))
    })
}

/// `200k` → 200_000, `1.5M` → 1_500_000, `128000` → 128_000. `None` for anything that
/// isn't a positive number with an optional `k`/`m` suffix.
fn parse_token_count(tok: &str) -> Option<u64> {
    let tok = tok.trim();
    let (body, mult): (&str, f64) = match tok.chars().last() {
        Some('k') | Some('K') => (&tok[..tok.len() - 1], 1_000.0),
        Some('m') | Some('M') => (&tok[..tok.len() - 1], 1_000_000.0),
        _ => (tok, 1.0),
    };
    let n: f64 = body.trim().parse().ok()?;
    (n > 0.0).then_some((n * mult).round() as u64)
}

/// Every model the agent offers, distilled into the agent-agnostic [`ModelMenu`] for the
/// `init` picker — name, opaque id, and (when discoverable) its context window.
fn model_menu(options: &[SessionConfigOption]) -> ModelMenu {
    let Some(sc) = select_config(options, SessionConfigOptionCategory::Model) else {
        return ModelMenu::default();
    };
    let opt = options.iter().find(|o| {
        o.category.as_ref() == Some(&SessionConfigOptionCategory::Model)
            && matches!(o.kind, SessionConfigKind::Select(_))
    });
    let models = opt
        .and_then(|o| match &o.kind {
            SessionConfigKind::Select(select) => Some(select_options(select)),
            _ => None,
        })
        .unwrap_or_default()
        .iter()
        .map(|o| ModelInfo {
            id: o.value.0.to_string(),
            name: o.name.clone(),
            description: o.description.clone(),
            context_window: model_context_window(
                o.value.0.as_ref(),
                o.description.as_deref(),
                o.meta.as_ref(),
            ),
        })
        .collect();
    ModelMenu {
        current: Some(sc.current.0.to_string()),
        models,
    }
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

/// Merge `effort` into session overrides and apply every non-Model key. Missing
/// selectors are skipped with a notice (so Cursor `effort:` does not pre-turn
/// halt); a present selector with an unoffered value still errors.
async fn apply_session_overrides(
    conn: &ConnectionTo<Agent>,
    sid: &SessionId,
    mut options: Vec<SessionConfigOption>,
    effort: &Option<String>,
    session_options: &BTreeMap<String, String>,
    agent_name: &str,
    events: &ProgressEmitter,
) -> Result<Vec<SessionConfigOption>, agent_client_protocol::Error> {
    let mut wants = session_options.clone();
    if let Some(e) = effort {
        wants
            .entry("ThoughtLevel".into())
            .or_insert_with(|| e.clone());
    }
    for (key, value) in &wants {
        match find_option(&options, key) {
            None => {
                events.emit(ProgressEvent::Notice(format!(
                    "session option `{key}` skipped — agent `{agent_name}` exposes no matching selector"
                )));
            }
            Some(opt) => match &opt.kind {
                SessionConfigKind::Select(select) => {
                    let values: Vec<_> = select_options(select)
                        .iter()
                        .map(|o| o.value.0.to_string())
                        .collect();
                    if !values.iter().any(|v| v == value) {
                        return Err(agent_client_protocol::Error::new(
                            -32602,
                            format!(
                                "session option `{key}` value `{value}` not offered by `{agent_name}`; available: {}",
                                values.join(", ")
                            ),
                        ));
                    }
                    let resp = conn
                        .send_request(SetSessionConfigOptionRequest::new(
                            sid.clone(),
                            opt.id.clone(),
                            SessionConfigValueId::new(value.as_str()),
                        ))
                        .block_task()
                        .await?;
                    options = resp.config_options;
                    events.emit(ProgressEvent::Notice(format!("{key}: {value}")));
                }
                SessionConfigKind::Boolean(_) => {
                    let b = parse_bool_option(value).ok_or_else(|| {
                        agent_client_protocol::Error::new(
                            -32602,
                            format!("session option `{key}` expects true/false, got `{value}`"),
                        )
                    })?;
                    let resp = conn
                        .send_request(SetSessionConfigOptionRequest::new(
                            sid.clone(),
                            opt.id.clone(),
                            SessionConfigOptionValue::boolean(b),
                        ))
                        .block_task()
                        .await?;
                    options = resp.config_options;
                    events.emit(ProgressEvent::Notice(format!("{key}: {b}")));
                }
                _ => {
                    events.emit(ProgressEvent::Notice(format!(
                        "session option `{key}` skipped — unsupported option kind"
                    )));
                }
            },
        }
    }
    Ok(options)
}

fn parse_bool_option(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// Match a configured key against an option's category, id, or name (case-insensitive).
fn find_option<'a>(
    options: &'a [SessionConfigOption],
    key: &str,
) -> Option<&'a SessionConfigOption> {
    let needle = key.trim();
    let needle_l = needle.to_ascii_lowercase();
    // Prefer category match (ThoughtLevel, Mode, …), then id, then display name.
    options
        .iter()
        .find(|o| {
            o.category
                .as_ref()
                .is_some_and(|c| category_key(c).eq_ignore_ascii_case(needle))
        })
        .or_else(|| {
            options
                .iter()
                .find(|o| o.id.0.as_ref().eq_ignore_ascii_case(needle))
        })
        .or_else(|| {
            options.iter().find(|o| {
                o.name.eq_ignore_ascii_case(needle) || o.name.to_ascii_lowercase() == needle_l
            })
        })
}

fn category_key(c: &SessionConfigOptionCategory) -> String {
    match c {
        SessionConfigOptionCategory::Mode => "Mode".into(),
        SessionConfigOptionCategory::Model => "Model".into(),
        SessionConfigOptionCategory::ModelConfig => "ModelConfig".into(),
        SessionConfigOptionCategory::ThoughtLevel => "ThoughtLevel".into(),
        SessionConfigOptionCategory::Other(s) => s.clone(),
        _ => format!("{c:?}"),
    }
}

/// Non-Model session options for the init wizard.
fn session_options_menu(options: &[SessionConfigOption]) -> SessionOptionsMenu {
    let mut out = Vec::new();
    for opt in options {
        if opt.category.as_ref() == Some(&SessionConfigOptionCategory::Model) {
            continue;
        }
        match &opt.kind {
            SessionConfigKind::Select(select) => {
                let values: Vec<String> = select_options(select)
                    .iter()
                    .map(|o| o.value.0.to_string())
                    .collect();
                out.push(SessionOptionInfo {
                    id: opt.id.0.to_string(),
                    name: opt.name.clone(),
                    category: opt.category.as_ref().map(category_key),
                    values,
                    current: select.current_value.0.to_string(),
                    boolean: false,
                });
            }
            SessionConfigKind::Boolean(b) => {
                out.push(SessionOptionInfo {
                    id: opt.id.0.to_string(),
                    name: opt.name.clone(),
                    category: opt.category.as_ref().map(category_key),
                    values: vec!["true".into(), "false".into()],
                    current: if b.current_value { "true" } else { "false" }.into(),
                    boolean: true,
                });
            }
            _ => {}
        }
    }
    SessionOptionsMenu { options: out }
}

/// Emit the running model as a [`ProgressEvent`] and record it for the summary. When the
/// model declares a context window in its metadata (`context`), emit that too as a
/// side-band [`ProgressEvent::ContextWindow`] and seed the summary's `context_size`, so a
/// gauge has a denominator even for an agent that never streams live `usage_update`
/// (cursor). A later `usage_update.size` refines it (claude streams its window live).
fn report_model(
    value: &SessionConfigValueId,
    context: Option<u64>,
    events: &ProgressEmitter,
    acc: &Mutex<Acc>,
) {
    let model = value.0.to_string();
    acc.lock().unwrap().model = Some(model.clone());
    events.emit(ProgressEvent::Model(model));
    if let Some(size) = context {
        events.emit(ProgressEvent::ContextWindow { size });
        acc.lock().unwrap().context_size = Some(size);
    }
}

fn session_prompt(full: String, continuation: Option<String>, resumed: bool) -> String {
    if resumed {
        continuation.unwrap_or(full)
    } else {
        full
    }
}

fn prepare_mcp_servers(
    servers: Vec<McpServer>,
    caps: &AgentCapabilities,
) -> Result<Vec<AcpMcpServer>, agent_client_protocol::Error> {
    servers
        .into_iter()
        .enumerate()
        .map(|(index, server)| {
            let unsupported = match &server {
                McpServer::Http { .. } if !caps.mcp_capabilities.http => Some("HTTP"),
                McpServer::Sse { .. } if !caps.mcp_capabilities.sse => Some("SSE"),
                _ => None,
            };
            if let Some(transport) = unsupported {
                return Err(agent_client_protocol::Error::new(
                    -32602,
                    format!(
                        "MCP server #{} requires {transport} transport, but the agent did not advertise support",
                        index + 1
                    ),
                ));
            }
            Ok(match server {
                McpServer::Stdio { name, command, args, env } => AcpMcpServer::Stdio(
                    McpServerStdio::new(name, command).args(args).env(
                        env.into_iter().map(|(name, value)| EnvVariable::new(name, value)).collect(),
                    ),
                ),
                McpServer::Http { name, url, headers } => AcpMcpServer::Http(
                    McpServerHttp::new(name, url).headers(mcp_headers(headers)),
                ),
                McpServer::Sse { name, url, headers } => AcpMcpServer::Sse(
                    McpServerSse::new(name, url).headers(mcp_headers(headers)),
                ),
            })
        })
        .collect()
}

fn mcp_headers(headers: BTreeMap<String, String>) -> Vec<HttpHeader> {
    headers
        .into_iter()
        .map(|(name, value)| HttpHeader::new(name, value))
        .collect()
}

fn session_setup_error(
    error: agent_client_protocol::Error,
    has_mcp_servers: bool,
) -> agent_client_protocol::Error {
    if has_mcp_servers {
        // A remote error can echo the entire session request, including secrets.
        agent_client_protocol::Error::new(
            i32::from(error.code),
            "ACP session setup failed with MCP servers configured (remote details withheld)",
        )
    } else {
        error
    }
}

/// Open a session, reporting whether reattachment actually succeeded.
async fn open_session(
    conn: &ConnectionTo<Agent>,
    cwd: PathBuf,
    caps: &AgentCapabilities,
    mcp_servers: Vec<McpServer>,
    resume_id: Option<&str>,
    skip_stream: &AtomicBool,
    events: &ProgressEmitter,
) -> Result<(SessionId, Vec<SessionConfigOption>, bool), agent_client_protocol::Error> {
    // Validate the complete list before any session request can start MCP tools.
    let mcp_servers = prepare_mcp_servers(mcp_servers, caps)?;
    let has_mcp_servers = !mcp_servers.is_empty();
    let can_resume = caps.session_capabilities.resume.is_some();
    let can_load = caps.load_session;
    let kind = live_session::reattach_kind(resume_id, can_resume, can_load);
    if let Some(id) = resume_id {
        let sid = SessionId::new(id);
        match kind {
            ReattachKind::Resume => {
                match conn
                    .send_request(
                        ResumeSessionRequest::new(sid.clone(), cwd.clone())
                            .mcp_servers(mcp_servers.clone()),
                    )
                    .block_task()
                    .await
                {
                    Ok(resp) => {
                        events.emit(ProgressEvent::Notice(format!("resumed ACP session {id}")));
                        return Ok((sid, resp.config_options.unwrap_or_default(), true));
                    }
                    Err(e) => {
                        events.emit(ProgressEvent::Notice(format!(
                            "session/resume failed ({}); opening a new session",
                            session_setup_error(e, has_mcp_servers)
                        )));
                    }
                }
            }
            ReattachKind::Load => {
                skip_stream.store(true, Ordering::Relaxed);
                let loaded = conn
                    .send_request(
                        LoadSessionRequest::new(sid.clone(), cwd.clone())
                            .mcp_servers(mcp_servers.clone()),
                    )
                    .block_task()
                    .await;
                skip_stream.store(false, Ordering::Relaxed);
                match loaded {
                    Ok(resp) => {
                        events.emit(ProgressEvent::Notice(format!("loaded ACP session {id}")));
                        return Ok((sid, resp.config_options.unwrap_or_default(), true));
                    }
                    Err(e) => {
                        events.emit(ProgressEvent::Notice(format!(
                            "session/load failed ({}); opening a new session",
                            session_setup_error(e, has_mcp_servers)
                        )));
                    }
                }
            }
            ReattachKind::New => {
                events.emit(ProgressEvent::Notice(
                    "agent cannot reattach this session; opening a new session".into(),
                ));
            }
        }
    }
    let session = conn
        .send_request(NewSessionRequest::new(cwd).mcp_servers(mcp_servers))
        .block_task()
        .await
        .map_err(|error| session_setup_error(error, has_mcp_servers))?;
    Ok((
        session.session_id,
        session.config_options.unwrap_or_default(),
        false,
    ))
}

/// Map one ACP `session/update` to a [`ProgressEvent`] (and fold usage totals
/// into `acc`) — the normalized surface the UI and ledger consume.
fn handle_update(
    update: SessionUpdate,
    events: &ProgressEmitter,
    acc: &Mutex<Acc>,
    skip_stream: bool,
) {
    if skip_stream {
        // session/load replays history as session/update — keep it out of the
        // cockpit stream (ADR-0041). Usage still folds into the summary.
        if let SessionUpdate::UsageUpdate(u) = update {
            let mut a = acc.lock().unwrap();
            a.tokens = Some(u.used);
            a.context_size = Some(u.size);
            if let Some(cost) = &u.cost {
                a.cost_usd = Some(cost.amount);
            }
        }
        return;
    }
    match update {
        SessionUpdate::AgentMessageChunk(chunk) => {
            if let ContentBlock::Text(t) = chunk.content {
                if !t.text.is_empty() {
                    events.emit(ProgressEvent::AgentText(t.text));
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
                    events.emit(ProgressEvent::Thought(t.text));
                }
            }
        }
        SessionUpdate::ToolCall(tc) => {
            if tc.kind == ToolKind::Edit {
                if let Some(loc) = tc.locations.first() {
                    events.emit(ProgressEvent::FileEdit {
                        path: loc.path.display().to_string(),
                    });
                    return;
                }
            }
            events.emit(ProgressEvent::ToolCall {
                name: tc.title,
                detail: kind_str(tc.kind).to_string(),
            });
        }
        SessionUpdate::ToolCallUpdate(tcu) if tcu.fields.status == Some(ToolCallStatus::Failed) => {
            let title = tcu.fields.title.unwrap_or_else(|| "tool".to_string());
            events.emit(ProgressEvent::Notice(format!("✗ {title} failed")));
        }
        SessionUpdate::Plan(_) => {
            events.emit(ProgressEvent::Notice("plan updated".to_string()));
        }
        SessionUpdate::UsageUpdate(u) => {
            // Two consumers, one notification. Fold the totals into the summary for
            // the ledger (`used` is the context total; the last update carries the
            // run total), and forward the live occupancy as a side-band event so the
            // UI can drive a context-window gauge while the turn is still running.
            {
                let mut a = acc.lock().unwrap();
                a.tokens = Some(u.used);
                // Live window size overrides any declared one seeded at session open.
                a.context_size = Some(u.size);
                if let Some(cost) = &u.cost {
                    a.cost_usd = Some(cost.amount);
                }
            }
            events.emit(ProgressEvent::Usage {
                used: u.used,
                size: u.size,
            });
        }
        // tool_call_update without a failure, user echoes, mode/command/config
        // updates, and any future #[non_exhaustive] variants: protocol noise.
        _ => {}
    }
}

/// Client callbacks must return `Ok(())`. Returning `Err` shuts the connection
/// down. Protocol failures stay on the wire (`respond`) or as a Notice.
fn callback_ok(
    respond: Result<(), agent_client_protocol::Error>,
    events: Option<&ProgressEmitter>,
) -> Result<(), agent_client_protocol::Error> {
    if let Err(e) = respond {
        if let Some(events) = events {
            events.emit(ProgressEvent::Notice(format!("ACP reply failed ({e})")));
        }
    }
    Ok(())
}

/// Decide a permission outcome from the run's posture. Factored out so a future
/// Rust-native policy evaluator can replace this without touching the trait.
fn decide(req: &RequestPermissionRequest, posture: Posture) -> RequestPermissionOutcome {
    let allow = match posture {
        Posture::ApproveAll => true,
        Posture::DenyAll => false,
        Posture::ApproveMcp(servers) => req
            .tool_call
            .fields
            .title
            .as_deref()
            .is_some_and(|title| names_supplied_mcp_tool(title, &servers)),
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

/// Older ACP schemas carry tool identity in the adapter's title, not a separate name.
/// Fail closed when the adapter doesn't identify its server; a read classification alone
/// must not authorize access to host files in a publishing session.
fn names_supplied_mcp_tool(title: &str, servers: &[String]) -> bool {
    servers.iter().any(|server| {
        [server.clone(), server.replace('-', "_")]
            .iter()
            .any(|name| {
                [
                    format!("mcp__{name}__"),
                    format!("mcp:{name}:"),
                    format!("{name}/"),
                    format!("{name}: "),
                ]
                .iter()
                .any(|prefix| {
                    title.strip_prefix(prefix).is_some_and(|tool| {
                        !tool.is_empty()
                            && tool.bytes().all(|c| {
                                c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.')
                            })
                    })
                })
            })
    })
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
    use crate::progress_channel;

    mod mcp_passthrough {
        use super::*;
        use agent_client_protocol::schema::v1::{
            InitializeResponse, LoadSessionResponse, NewSessionResponse, PromptResponse,
            ResumeSessionResponse, StopReason,
        };
        use serde_json::{json, Value};

        type Requests = Arc<Mutex<Vec<Value>>>;

        #[derive(Clone, Copy, Debug)]
        enum Route {
            New,
            Resume,
            Load,
        }

        impl Route {
            fn capabilities(self, http: bool, sse: bool) -> AgentCapabilities {
                serde_json::from_value(json!({
                    "loadSession": matches!(self, Self::Load),
                    "sessionCapabilities": if matches!(self, Self::Resume) {
                        json!({"resume": {}})
                    } else {
                        json!({})
                    },
                    "mcpCapabilities": {"http": http, "sse": sse}
                }))
                .unwrap()
            }

            fn method(self) -> &'static str {
                match self {
                    Self::New => "session/new",
                    Self::Resume => "session/resume",
                    Self::Load => "session/load",
                }
            }
        }

        fn servers() -> Vec<McpServer> {
            vec![
                McpServer::Stdio {
                    name: "local-tools".into(),
                    command: "/fixture/mcp-server".into(),
                    args: vec!["--fixture-argument".into()],
                    env: BTreeMap::from([("FIXTURE_KEY".into(), "fixture-env-secret".into())]),
                },
                McpServer::Http {
                    name: "http-tools".into(),
                    url: "https://example.invalid/mcp?fixture-url-secret".into(),
                    headers: BTreeMap::from([(
                        "Authorization".into(),
                        "fixture-http-secret".into(),
                    )]),
                },
                McpServer::Sse {
                    name: "sse-tools".into(),
                    url: "https://example.invalid/sse".into(),
                    headers: BTreeMap::from([(
                        "Authorization".into(),
                        "fixture-sse-secret".into(),
                    )]),
                },
            ]
        }

        fn expected_servers() -> Value {
            json!([
                {"name": "local-tools", "command": "/fixture/mcp-server",
                 "args": ["--fixture-argument"],
                 "env": [{"name": "FIXTURE_KEY", "value": "fixture-env-secret"}]},
                {"type": "http", "name": "http-tools",
                 "url": "https://example.invalid/mcp?fixture-url-secret",
                 "headers": [{"name": "Authorization", "value": "fixture-http-secret"}]},
                {"type": "sse", "name": "sse-tools", "url": "https://example.invalid/sse",
                 "headers": [{"name": "Authorization", "value": "fixture-sse-secret"}]}
            ])
        }

        fn record(requests: &Requests, method: &str, params: impl serde::Serialize) {
            requests
                .lock()
                .unwrap()
                .push(json!({"method": method, "params": params}));
        }

        /// In-process ACP peer: no processes, credentials, MCP servers, or sockets.
        async fn open_with_fake(
            route: Route,
            caps: AgentCapabilities,
            servers: Vec<McpServer>,
            reject_reattach: bool,
            reject_new: bool,
        ) -> (
            Result<bool, agent_client_protocol::Error>,
            Vec<Value>,
            Vec<ProgressEvent>,
        ) {
            let requests: Requests = Arc::default();
            let initialized = requests.clone();
            let new = requests.clone();
            let resume = requests.clone();
            let load = requests.clone();
            let prompt = requests.clone();
            let fake = Agent
                .builder()
                .on_receive_request(
                    move |req: InitializeRequest, responder: Responder<InitializeResponse>, _cx| {
                        let caps = caps.clone();
                        let requests = initialized.clone();
                        async move {
                            record(&requests, "initialize", req);
                            responder.respond(
                                InitializeResponse::new(ProtocolVersion::V1)
                                    .agent_capabilities(caps),
                            )
                        }
                    },
                    agent_client_protocol::on_receive_request!(),
                )
                .on_receive_request(
                    move |req: NewSessionRequest, responder: Responder<NewSessionResponse>, _cx| {
                        let requests = new.clone();
                        async move {
                            record(&requests, "session/new", &req);
                            if reject_new {
                                responder.respond_with_error(agent_client_protocol::Error::new(
                                    -32000,
                                    format!("fixture echo {req:?}"),
                                ))
                            } else {
                                responder.respond(NewSessionResponse::new("new-session"))
                            }
                        }
                    },
                    agent_client_protocol::on_receive_request!(),
                )
                .on_receive_request(
                    move |req: ResumeSessionRequest,
                          responder: Responder<ResumeSessionResponse>,
                          _cx| {
                        let requests = resume.clone();
                        async move {
                            record(&requests, "session/resume", &req);
                            if reject_reattach {
                                responder.respond_with_error(agent_client_protocol::Error::new(
                                    -32000,
                                    format!("fixture echo {req:?}"),
                                ))
                            } else {
                                responder.respond(ResumeSessionResponse::new())
                            }
                        }
                    },
                    agent_client_protocol::on_receive_request!(),
                )
                .on_receive_request(
                    move |req: LoadSessionRequest,
                          responder: Responder<LoadSessionResponse>,
                          _cx| {
                        let requests = load.clone();
                        async move {
                            record(&requests, "session/load", &req);
                            if reject_reattach {
                                responder.respond_with_error(agent_client_protocol::Error::new(
                                    -32000,
                                    format!("fixture echo {req:?}"),
                                ))
                            } else {
                                responder.respond(LoadSessionResponse::new())
                            }
                        }
                    },
                    agent_client_protocol::on_receive_request!(),
                )
                .on_receive_request(
                    move |req: PromptRequest, responder: Responder<PromptResponse>, _cx| {
                        let requests = prompt.clone();
                        async move {
                            record(&requests, "session/prompt", req);
                            responder.respond(PromptResponse::new(StopReason::EndTurn))
                        }
                    },
                    agent_client_protocol::on_receive_request!(),
                );
            let (tx, mut rx) = progress_channel();
            let events = ProgressEmitter::new(tx);
            let connection = Client.connect_with(fake, async |conn| {
                let init = conn
                    .send_request(InitializeRequest::new(ProtocolVersion::V1))
                    .block_task()
                    .await?;
                let skip = AtomicBool::new(false);
                let (sid, _, resumed) = open_session(
                    &conn,
                    PathBuf::from("/fixture/repo"),
                    &init.agent_capabilities,
                    servers,
                    (!matches!(route, Route::New)).then_some("existing-session"),
                    &skip,
                    &events,
                )
                .await?;
                assert!(!skip.load(Ordering::Relaxed));
                conn.send_request(PromptRequest::new(sid, vec![]))
                    .block_task()
                    .await?;
                Ok(resumed)
            });
            let result = tokio::time::timeout(Duration::from_secs(5), connection)
                .await
                .expect("fake ACP session timed out");
            events.flush();
            let mut progress = Vec::new();
            while let Ok(event) = rx.try_recv() {
                progress.push(event);
            }
            let requests = requests.lock().unwrap().clone();
            (result, requests, progress)
        }

        #[tokio::test]
        async fn forwards_all_mcp_transports_on_new_resume_and_load() {
            for route in [Route::New, Route::Resume, Route::Load] {
                let (result, requests, _) = open_with_fake(
                    route,
                    route.capabilities(true, true),
                    servers(),
                    false,
                    false,
                )
                .await;
                assert_eq!(result.unwrap(), !matches!(route, Route::New));
                assert_eq!(requests.len(), 3, "initialize, open, prompt: {route:?}");
                assert_eq!(requests[1]["method"], route.method());
                assert_eq!(requests[1]["params"]["mcpServers"], expected_servers());
                assert_eq!(requests[1]["params"]["cwd"], "/fixture/repo");
                if !matches!(route, Route::New) {
                    assert_eq!(requests[1]["params"]["sessionId"], "existing-session");
                }
            }
        }

        #[tokio::test]
        async fn stdio_needs_no_optional_transport_capability() {
            let (result, requests, _) = open_with_fake(
                Route::New,
                AgentCapabilities::default(),
                vec![servers().remove(0)],
                false,
                false,
            )
            .await;
            assert!(result.is_ok(), "{result:?}");
            assert_eq!(
                requests[1]["params"]["mcpServers"],
                json!([expected_servers()[0]])
            );
        }

        #[tokio::test]
        async fn unsupported_transports_fail_before_any_session_or_prompt_request() {
            for route in [Route::New, Route::Resume, Route::Load] {
                for (http, sse, transport) in [(false, true, "HTTP"), (true, false, "SSE")] {
                    let (result, requests, _) = open_with_fake(
                        route,
                        route.capabilities(http, sse),
                        servers(),
                        false,
                        false,
                    )
                    .await;
                    let error = result.unwrap_err().to_string();
                    assert!(
                        error.contains(transport) && error.contains("did not advertise support"),
                        "{error}"
                    );
                    assert!(!error.contains("secret"), "{error}");
                    assert_eq!(requests.len(), 1, "must only initialize: {route:?}");
                }
            }
        }

        #[tokio::test]
        async fn failed_reattachment_preserves_mcp_servers_in_replacement_session() {
            for route in [Route::Resume, Route::Load] {
                let (result, requests, events) = open_with_fake(
                    route,
                    route.capabilities(true, true),
                    servers(),
                    true,
                    false,
                )
                .await;
                assert!(!result.unwrap());
                assert_eq!(requests.len(), 4);
                assert_eq!(requests[1]["method"], route.method());
                assert_eq!(requests[2]["method"], "session/new");
                assert_eq!(requests[1]["params"]["mcpServers"], expected_servers());
                assert_eq!(requests[2]["params"]["mcpServers"], expected_servers());
                assert!(!format!("{events:?}").contains("secret"));
            }
        }

        #[tokio::test]
        async fn empty_servers_keep_existing_session_behavior() {
            for route in [Route::New, Route::Resume, Route::Load] {
                let (result, requests, _) = open_with_fake(
                    route,
                    route.capabilities(false, false),
                    vec![],
                    false,
                    false,
                )
                .await;
                assert_eq!(result.unwrap(), !matches!(route, Route::New));
                assert_eq!(requests[1]["method"], route.method());
                // ACP omits this optional field on some request types when empty.
                let cwd = PathBuf::from("/fixture/repo");
                let expected = match route {
                    Route::New => serde_json::to_value(NewSessionRequest::new(cwd)),
                    Route::Resume => {
                        serde_json::to_value(ResumeSessionRequest::new("existing-session", cwd))
                    }
                    Route::Load => {
                        serde_json::to_value(LoadSessionRequest::new("existing-session", cwd))
                    }
                }
                .unwrap();
                assert_eq!(requests[1]["params"], expected);
            }
        }

        #[tokio::test]
        async fn remote_setup_errors_with_mcp_do_not_echo_configuration() {
            let (result, requests, _) = open_with_fake(
                Route::New,
                Route::New.capabilities(true, true),
                servers(),
                false,
                true,
            )
            .await;
            let error = result.unwrap_err();
            assert_eq!(i32::from(error.code), -32000);
            assert!(error.message.contains("remote details withheld"));
            assert!(!format!("{error:?}").contains("secret"));
            assert_eq!(requests.len(), 2, "must not prompt after setup failure");
        }

        #[test]
        fn empty_servers_preserve_remote_error_details() {
            let error = agent_client_protocol::Error::new(-32000, "fixture failure")
                .data(json!({"reason": "fixture"}));
            assert_eq!(session_setup_error(error.clone(), false), error);
        }

        #[test]
        fn mcp_debug_hides_connection_details() {
            assert_eq!(
                format!("{:?}", servers()),
                "[Stdio { .. }, Http { .. }, Sse { .. }]"
            );
        }
    }

    #[test]
    fn callback_ok_swallows_respond_error() {
        let err = agent_client_protocol::Error::new(-32603, "reply failed");
        assert!(callback_ok(Err(err), None).is_ok());
    }

    #[test]
    fn callback_ok_emits_notice_on_respond_error() {
        let (tx, mut rx) = progress_channel();
        let emitter = ProgressEmitter::new(tx);
        let err = agent_client_protocol::Error::new(-32603, "reply failed");
        assert!(callback_ok(Err(err), Some(&emitter)).is_ok());
        emitter.flush();
        drop(emitter);
        let mut evs = Vec::new();
        while let Ok(e) = rx.try_recv() {
            evs.push(e);
        }
        assert!(
            evs.iter()
                .any(|e| matches!(e, ProgressEvent::Notice(n) if n.contains("ACP reply failed"))),
            "{evs:?}"
        );
    }

    /// Run one update through the mapper and collect what it produced.
    fn drain(update: SessionUpdate) -> (Acc, Vec<ProgressEvent>) {
        drain_with(update, false)
    }

    fn drain_with(update: SessionUpdate, skip_stream: bool) -> (Acc, Vec<ProgressEvent>) {
        let (tx, mut rx) = progress_channel();
        let emitter = ProgressEmitter::new(tx);
        let acc = Mutex::new(Acc::default());
        handle_update(update, &emitter, &acc, skip_stream);
        emitter.flush();
        drop(emitter);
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
    fn agent_command_accepts_opencode() {
        assert!(agent_command("opencode").is_ok());
    }

    #[test]
    fn agent_command_accepts_codex() {
        assert!(agent_command("codex").is_ok());
    }

    #[test]
    fn agent_command_rejects_gemini() {
        let err = agent_command("gemini").unwrap_err().to_string();
        assert!(err.contains("gemini"), "{err}");
        assert!(err.contains("codex"), "{err}");
    }

    #[test]
    fn wait_child_with_timeout_kills_slow_process() {
        let mut child = StdCommand::new("sleep")
            .arg("30")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn sleep");
        assert!(wait_child_with_timeout(&mut child, Duration::from_millis(250)).is_none());
    }

    #[test]
    fn npx_package_cached_missing_package_is_false() {
        assert!(!npx_package_cached(
            "@koi/this-package-does-not-exist-9f3a2c"
        ));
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
    fn skip_stream_drops_replay_text_but_keeps_usage() {
        let (_a, evs) = drain_with(
            upd(
                r#"{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"replay"}}"#,
            ),
            true,
        );
        assert!(
            evs.iter()
                .all(|e| !matches!(e, ProgressEvent::AgentText(_))),
            "session/load replay must stay out of the cockpit: {evs:?}"
        );
        let (a, evs) = drain_with(
            upd(r#"{"sessionUpdate":"usage_update","used":9,"size":100}"#),
            true,
        );
        assert_eq!(a.tokens, Some(9));
        assert_eq!(a.context_size, Some(100));
        assert!(
            evs.iter()
                .all(|e| !matches!(e, ProgressEvent::Usage { .. })),
            "replay usage folds into the summary only: {evs:?}"
        );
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
        assert_eq!(a.context_size, Some(200000)); // live window size, for the gauge denominator
        assert!((a.cost_usd.unwrap() - 0.0682).abs() < 1e-9);
        // …and forwarded live, carrying the window `size` for the gauge.
        assert!(evs
            .iter()
            .any(|e| matches!(e, ProgressEvent::Usage { used, size } if *used == 18007 && *size == 200000)));
    }

    #[test]
    fn parses_token_counts() {
        assert_eq!(parse_token_count("200k"), Some(200_000));
        assert_eq!(parse_token_count("1M"), Some(1_000_000));
        assert_eq!(parse_token_count("1.5m"), Some(1_500_000));
        assert_eq!(parse_token_count("128000"), Some(128_000));
        assert_eq!(parse_token_count(" 200K "), Some(200_000));
        assert_eq!(parse_token_count("zero"), None);
        assert_eq!(parse_token_count("0"), None);
    }

    #[test]
    fn strips_context_window_from_model_metadata() {
        // cursor packs the window into the id as a key=value pair.
        assert_eq!(
            model_context_window("claude-sonnet-4-6[thinking=true,context=200k]", None, None),
            Some(200_000)
        );
        assert_eq!(
            model_context_window("x[context=128000]", None, None),
            Some(128_000)
        );
        assert_eq!(
            model_context_window("x[context=1m]", None, None),
            Some(1_000_000)
        );
        // claude packs the window as a bare bracket suffix on the opaque id.
        assert_eq!(
            model_context_window("opus[1m]", None, None),
            Some(1_000_000)
        );
        assert_eq!(
            model_context_window("sonnet[200k]", None, None),
            Some(200_000)
        );
        assert_eq!(
            model_context_window("sonnet[1m]", None, None),
            Some(1_000_000)
        );
        // a version number in an opaque id is NOT a window (claude's ids).
        assert_eq!(model_context_window("claude-sonnet-4-6", None, None), None);
        assert_eq!(model_context_window("opus", None, None), None);
        // bracketed non-window config must not be mistaken for a size.
        assert_eq!(model_context_window("x[thinking=true]", None, None), None);
        // description and _meta fallbacks.
        assert_eq!(
            model_context_window("opus", Some("ctx=200k"), None),
            Some(200_000)
        );
        let mut meta = MetaMap::new();
        meta.insert("context_window".into(), serde_json::json!(200_000));
        assert_eq!(
            model_context_window("opus", None, Some(&meta)),
            Some(200_000)
        );
    }

    #[test]
    fn model_menu_lists_ids_names_and_windows() {
        let options = vec![SessionConfigOption::select(
            "model",
            "Model",
            "claude-sonnet-4-6[context=200k]",
            vec![
                SessionConfigSelectOption::new(
                    "claude-sonnet-4-6[context=200k]",
                    "Claude Sonnet 4.6",
                ),
                SessionConfigSelectOption::new("opus", "Claude Opus"),
            ],
        )
        .category(SessionConfigOptionCategory::Model)];

        let menu = model_menu(&options);
        assert_eq!(
            menu.current.as_deref(),
            Some("claude-sonnet-4-6[context=200k]")
        );
        assert_eq!(menu.models.len(), 2);
        assert_eq!(menu.models[0].name, "Claude Sonnet 4.6");
        assert_eq!(menu.models[0].context_window, Some(200_000));
        assert_eq!(menu.models[1].id, "opus");
        assert_eq!(menu.models[1].context_window, None);

        // The current model's window is also surfaced through select_config (the runtime
        // path that emits ProgressEvent::ContextWindow).
        let sc = select_config(&options, SessionConfigOptionCategory::Model).unwrap();
        assert_eq!(sc.current_context, Some(200_000));

        // No Model selector ⇒ empty menu, no current.
        assert!(model_menu(&[]).models.is_empty());
        assert!(model_menu(&[]).current.is_none());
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
    fn host_mcp_permission_is_explicit_and_does_not_require_injected_servers() {
        let mut request = perm_req("other");
        request.tool_call.fields.title = Some("mcp__atlassian__getJiraIssue".into());
        assert_eq!(
            selected(decide(
                &request,
                Posture::ApproveMcp(vec!["atlassian".into()])
            )),
            "allow"
        );
        assert_eq!(
            selected(decide(
                &request,
                Posture::ApproveMcp(vec!["different".into()])
            )),
            "reject"
        );
        assert_eq!(
            selected(decide(&request, Posture::ApproveMcp(vec![]))),
            "reject"
        );
    }

    #[test]
    fn mcp_only_permission_allows_supplied_tools_even_when_kind_is_other() {
        for title in [
            "mcp__koi-jira__listJiraFilters",
            "mcp__koi_jira__createJiraIssue",
            "koi-jira/transitionJiraIssue",
        ] {
            let mut request = perm_req("other");
            request.tool_call.fields.title = Some(title.into());
            assert_eq!(
                selected(decide(
                    &request,
                    Posture::ApproveMcp(vec!["koi-jira".into()])
                )),
                "allow"
            );
        }
    }

    #[test]
    fn mcp_only_permission_denies_local_unknown_and_other_server_tools() {
        for title in [
            None,
            Some("Read"),
            Some("Bash"),
            Some("mcp__other__createJiraIssue"),
            Some("mcp__koi-jira__"),
            Some("mcp__koi-jira__read then shell"),
        ] {
            let mut request = perm_req("read");
            request.tool_call.fields.title = title.map(str::to_owned);
            assert_eq!(
                selected(decide(
                    &request,
                    Posture::ApproveMcp(vec!["koi-jira".into()])
                )),
                "reject"
            );
        }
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
    #[test]
    fn replacement_sessions_always_receive_full_context() {
        assert_eq!(
            session_prompt("full spec".into(), Some("continue".into()), false),
            "full spec"
        );
        assert_eq!(
            session_prompt("full spec".into(), Some("continue".into()), true),
            "continue"
        );
        assert_eq!(session_prompt("full spec".into(), None, true), "full spec");
    }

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
    async fn live_opencode_smoke() {
        let s = live_smoke("opencode", None).await;
        assert!(!s.is_error);
    }

    #[tokio::test]
    #[ignore = "live: spawns a real agent (auth + network + spend)"]
    async fn live_claude_smoke() {
        let s = live_smoke("claude", None).await;
        assert!(!s.is_error);
    }

    #[tokio::test]
    #[ignore = "live: spawns a real agent (auth + network + spend)"]
    async fn live_codex_smoke() {
        let s = live_smoke("codex", None).await;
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
        use crate::progress_channel;
        use std::time::Duration;

        let dir = std::env::temp_dir().join("junji-acp-smoke");
        std::fs::create_dir_all(&dir).unwrap();

        let (tx, mut rx) = progress_channel();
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
            session_options: Default::default(),
            mcp_servers: vec![],
            timeout: Some(Duration::from_secs(120)),
            prompt: "Reply with exactly the word READY and nothing else. \
                     Do not call any tools or edit any files."
                .to_string(),
            permission: PermissionMode::DenyAll,
            live_session_path: None,
            resume_session_id: None,
            continuation_prompt: None,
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
