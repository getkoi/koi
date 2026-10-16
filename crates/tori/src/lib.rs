//! The connector port. A connector runs ONE turn against a coding agent and
//! streams progress back. The native ACP client is the only implementation
//! (ADR-0003); the trait keeps callers agent-agnostic and the port open.
//!
//! Nothing a connector reports is a verdict — it runs a turn and streams what
//! the agent did; deciding "done" is the caller's job (for junji: git + the gate).

use anyhow::Result;
use async_trait::async_trait;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::mpsc::Sender;

/// Default wall-clock budget for one agent turn (30 minutes).
pub const DEFAULT_TURN_TIMEOUT: Duration = Duration::from_secs(30 * 60);

/// Default wall-clock budget for one computational sensor (15 minutes).
pub const DEFAULT_SENSOR_TIMEOUT: Duration = Duration::from_secs(15 * 60);

/// A normalized progress update, agent-agnostic (mapped from the agent's raw
/// output at the connector boundary so callers never see ACP specifics).
#[derive(Debug, Clone)]
pub enum ProgressEvent {
    /// The actual ACP identity selected for this turn, before model/usage events.
    SessionOpened {
        agent: String,
        session_id: String,
        resumed: bool,
    },
    /// A failed attempt is being replaced; discard its partial structured output.
    TurnRestarted,
    AgentText(String),
    /// The agent's streaming reasoning ("thinking") — distinct from its message
    /// text. Same streaming shape as `AgentText`: raw chunks a consumer coalesces
    /// into flowing lines, never one fragment per line.
    Thought(String),
    ToolCall {
        name: String,
        detail: String,
    },
    FileEdit {
        path: String,
    },
    /// The model the agent is running this turn (its ACP `Model` config option),
    /// reported once the session opens. `None`-equivalent simply never fires.
    Model(String),
    /// The session's live context-window occupancy — `used` tokens of a `size`-token
    /// window — from the ACP `usage_update` notification, emitted repeatedly as the
    /// turn runs. Side-band telemetry, not stream content: a consumer drives a gauge
    /// with it and must not fold it into the agent's text. `size` is the running
    /// model's window, so the pair is meaningful per model. Absent when the agent
    /// emits no `usage_update` (optional in ACP).
    Usage {
        used: u64,
        size: u64,
    },
    /// The running model's *declared* context-window size, read once from the model's
    /// ACP config metadata when the session opens (its id, e.g. cursor's
    /// `…[context=200k]`, or its `description`/`_meta`). The denominator without the
    /// numerator: it tells a gauge how big the window is even for an agent that never
    /// streams [`Usage`] (cursor), so the window reads as a real size rather than a
    /// blank. Side-band, like [`Usage`]; absent when no size could be parsed (claude's
    /// ids are opaque — it reports its window live via `usage_update` instead).
    ContextWindow {
        size: u64,
    },
    Notice(String),
    /// A line we couldn't classify — kept for debugging the NDJSON mapping.
    Raw(String),
}

/// How much the agent is allowed to do without a human. Mapped to the agent
/// client's permission flags at the connector boundary.
#[derive(Debug, Clone, Default)]
pub enum PermissionMode {
    /// Auto-approve everything. Default — unattended runs.
    #[default]
    ApproveAll,
    /// Auto-approve reads; deny writes (no prompt is possible headless).
    ApproveReads,
    /// Approve only permission requests naming tools on the supplied MCP servers.
    /// Unknown or unnamespaced tool identities are denied, as are local shell/file tools.
    ApproveMcp,
    /// Approve named host-configured MCP tools without injecting credentials or server configuration.
    ApproveMcpServer(Vec<String>),
    /// Deny everything — a dry run.
    DenyAll,
}

/// An MCP server the agent should connect to for this turn's session.
///
/// Tori only forwards configuration over ACP; it does not run or connect to these
/// servers itself. Supply the complete server list on every turn, including when
/// resuming a session. HTTP and SSE require the agent's advertised support;
/// stdio is required by ACP. Debug output omits connection details and credentials.
#[derive(Clone, PartialEq, Eq)]
pub enum McpServer {
    /// A subprocess launched by the agent, not by tori.
    Stdio {
        /// Name identifying this server to the agent.
        name: String,
        /// Absolute executable path in the agent's environment.
        command: PathBuf,
        /// Arguments passed without shell interpolation.
        args: Vec<String>,
        /// Environment variables supplied to the subprocess.
        env: BTreeMap<String, String>,
    },
    /// An MCP server using Streamable HTTP.
    Http {
        /// Name identifying this server to the agent.
        name: String,
        /// Endpoint reachable from the agent's environment.
        url: String,
        /// Headers sent to the server; values may contain credentials.
        headers: BTreeMap<String, String>,
    },
    /// An MCP server using the legacy HTTP+SSE transport.
    Sse {
        /// Name identifying this server to the agent.
        name: String,
        /// Endpoint reachable from the agent's environment.
        url: String,
        /// Headers sent to the server; values may contain credentials.
        headers: BTreeMap<String, String>,
    },
}

impl std::fmt::Debug for McpServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let transport = match self {
            Self::Stdio { .. } => "Stdio",
            Self::Http { .. } => "Http",
            Self::Sse { .. } => "Sse",
        };
        f.debug_struct(transport).finish_non_exhaustive()
    }
}

/// What a caller hands a connector to run one turn.
#[derive(Debug, Clone)]
pub struct TurnRequest {
    /// Retain the session after success and use this prompt only after reattachment.
    /// `prompt` always remains the complete prompt for new/replacement sessions.
    pub continuation_prompt: Option<String>,
    pub repo: PathBuf,
    pub agent: String,
    /// Desired model id, set on the agent's `Model` config option. `None` ⇒ leave
    /// the agent's default. Opaque — the connector passes it through, never reads it.
    pub model: Option<String>,
    /// Desired ThoughtLevel value (Claude-shaped alias). Merged into
    /// [`Self::session_options`] as `ThoughtLevel` when that key is absent.
    /// If the agent exposes no ThoughtLevel selector, the connector skips with a
    /// notice rather than halting (Cursor often has no ThoughtLevel).
    pub effort: Option<String>,
    /// Opaque ACP session-config overrides keyed by category name, option id, or
    /// option name (e.g. `ThoughtLevel`, `Mode`, `reasoning`, `fast`). Discovered
    /// via [`list_session_options`]; applied before the prompt. Boolean values
    /// are the strings `true` / `false`.
    pub session_options: BTreeMap<String, String>,
    /// MCP servers supplied to new, resumed, or loaded sessions. Use `vec![]`
    /// for none. Unsupported transports fail before opening a session or prompting.
    /// These connection details are never persisted in the live-session handle.
    pub mcp_servers: Vec<McpServer>,
    /// Wall-clock budget for this turn. `None` ⇒ [`DEFAULT_TURN_TIMEOUT`].
    pub timeout: Option<Duration>,
    pub prompt: String,
    pub permission: PermissionMode,
    /// Working-folder path for the in-flight ACP session handle (ADR-0041).
    /// The connector writes the id as soon as the session exists and clears it
    /// when this turn finishes without error, unless `continuation_prompt` is set.
    pub live_session_path: Option<PathBuf>,
    /// Session to reattach (`session/resume`, else `session/load`). `None` ⇒
    /// `session/new`. The caller reads this from [`live_session`] when the stored
    /// agent matches this turn.
    pub resume_session_id: Option<String>,
}

impl TurnRequest {
    /// Fill [`Self::live_session_path`] / [`Self::resume_session_id`] from `path`
    /// when the stored agent matches this turn.
    pub fn bind_live_session(mut self, path: Option<&std::path::Path>) -> Self {
        if let Some(p) = path {
            self.resume_session_id = live_session::resume_id_for_agent(p, &self.agent);
            self.live_session_path = Some(p.to_path_buf());
        }
        self
    }
}

/// What a connector reports after a turn — for the caller's ledger/UI only.
#[derive(Debug, Clone, Default)]
pub struct TurnSummary {
    /// Incremental accounting for a reused conversation; occupancy stays in `tokens`.
    pub usage_delta: Option<UsageDelta>,
    pub session_id: Option<String>,
    /// The model actually running, read from the session's `Model` config option.
    pub model: Option<String>,
    pub tokens: Option<u64>,
    /// The running model's context-window size, in tokens — the last `usage_update.size`
    /// the agent reported, else its *declared* window from the model's config metadata
    /// (so a session has a window size on record even when the agent streams no usage).
    /// `None` when neither is known.
    pub context_size: Option<u64>,
    pub cost_usd: Option<f64>,
    pub is_error: bool,
    /// Set when the turn failed; used to classify a session-open skip.
    pub error: Option<String>,
    /// Agent the connector actually ran (filled after a candidate walk).
    pub agent: Option<String>,
}

/// Per-turn deltas of session totals. Token occupancy is only a fallback estimate.
#[derive(Debug, Clone, Default)]
pub struct UsageDelta {
    pub tokens: Option<u64>,
    pub cost_usd: Option<f64>,
}

impl TurnSummary {
    pub fn accounted_tokens(&self) -> Option<u64> {
        self.usage_delta.as_ref().map_or(self.tokens, |u| u.tokens)
    }

    pub fn accounted_cost(&self) -> Option<f64> {
        self.usage_delta
            .as_ref()
            .map_or(self.cost_usd, |u| u.cost_usd)
    }
}

/// One model the agent offers, distilled from its ACP `Model` config option for the
/// `init` picker. Agent-agnostic: the connector parses the agent's metadata into this
/// shape so callers never touch ACP types.
#[derive(Debug, Clone)]
pub struct ModelInfo {
    /// The opaque id to set on the `Model` config option (what `--model` / config takes).
    pub id: String,
    /// Human-readable label the agent supplies (e.g. "Claude Opus 4").
    pub name: String,
    /// The agent's optional description for the model.
    pub description: Option<String>,
    /// The model's context-window size in tokens, parsed from its id / description /
    /// `_meta` when discoverable; `None` when the agent doesn't expose one.
    pub context_window: Option<u64>,
}

/// The agent's model menu: every model it offers plus which one is current. Returned
/// by [`list_models`] for the `init` wizard.
#[derive(Debug, Clone, Default)]
pub struct ModelMenu {
    /// The id the agent has selected by default (the current `Model` value).
    pub current: Option<String>,
    pub models: Vec<ModelInfo>,
}

/// One non-Model ACP session-config option for the init wizard / runtime overrides.
#[derive(Debug, Clone)]
pub struct SessionOptionInfo {
    /// Opaque option id (what `session/set_config_option` takes).
    pub id: String,
    /// Human-readable label.
    pub name: String,
    /// Category string when known (`ThoughtLevel`, `Mode`, `ModelConfig`, or a
    /// custom name). `None` when the agent left category unset.
    pub category: Option<String>,
    /// `select` value ids, or empty when this is a boolean toggle.
    pub values: Vec<String>,
    /// Current value (select id, or `"true"` / `"false"` for booleans).
    pub current: String,
    pub boolean: bool,
}

/// Non-Model session-config options an agent advertises at `session/new`.
#[derive(Debug, Clone, Default)]
pub struct SessionOptionsMenu {
    pub options: Vec<SessionOptionInfo>,
}

#[async_trait]
pub trait AgentConnector: Send + Sync {
    /// Run one turn, streaming progress on a **bounded** channel.
    /// Prefer [`progress_channel`] to create `(tx, rx)` at [`PROGRESS_CHANNEL_CAP`].
    /// The connector never blocks on a full channel — see [`ProgressEmitter`].
    async fn run_turn(
        &self,
        req: TurnRequest,
        events: Sender<ProgressEvent>,
    ) -> Result<TurnSummary>;

    /// Independent connector for a concurrent worker turn (yokai ADR-0045).
    /// Each call must not share an ACP pipe with another in-flight `run_turn`.
    fn for_parallel(&self) -> Box<dyn AgentConnector>;
}

pub mod live_session;
pub mod native_acp;
pub mod preflight;
pub mod progress;
pub use native_acp::{list_models, list_session_options, NativeAcpConnector};
pub use progress::{progress_channel, ProgressEmitter, PENDING_TEXT_CAP, PROGRESS_CHANNEL_CAP};

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tmp(name: &str) -> PathBuf {
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("koi-turn-live-{name}-{n}.json"))
    }

    fn req(agent: &str) -> TurnRequest {
        TurnRequest {
            repo: PathBuf::from("."),
            agent: agent.into(),
            model: None,
            effort: None,
            session_options: BTreeMap::new(),
            mcp_servers: vec![],
            timeout: None,
            prompt: String::new(),
            permission: PermissionMode::ApproveAll,
            live_session_path: None,
            resume_session_id: None,
            continuation_prompt: None,
        }
    }

    #[test]
    fn bind_live_session_reads_matching_agent() {
        let path = tmp("match");
        live_session::write_atomic(
            &path,
            &live_session::LiveSession {
                session_id: "s1".into(),
                agent: "claude".into(),
            },
        )
        .unwrap();
        let t = req("claude").bind_live_session(Some(&path));
        assert_eq!(t.resume_session_id.as_deref(), Some("s1"));
        assert_eq!(t.live_session_path.as_deref(), Some(path.as_path()));
        live_session::clear(&path);
    }

    #[test]
    fn bind_live_session_ignores_wrong_agent() {
        let path = tmp("mismatch");
        live_session::write_atomic(
            &path,
            &live_session::LiveSession {
                session_id: "s1".into(),
                agent: "claude".into(),
            },
        )
        .unwrap();
        let t = req("cursor").bind_live_session(Some(&path));
        assert!(t.resume_session_id.is_none());
        assert_eq!(t.live_session_path.as_deref(), Some(path.as_path()));
        assert!(!path.is_file(), "stale handle must be cleared");
    }
}
