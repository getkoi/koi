//! The connector port. A connector runs ONE turn against a coding agent and
//! streams progress back. The native ACP client is the only implementation
//! (ADR-0003); the trait keeps callers agent-agnostic and the port open.
//!
//! Nothing a connector reports is a verdict — it runs a turn and streams what
//! the agent did; deciding "done" is the caller's job (for junji: git + the gate).

use anyhow::Result;
use async_trait::async_trait;
use std::path::PathBuf;
use tokio::sync::mpsc::UnboundedSender;

/// A normalized progress update, agent-agnostic (mapped from the agent's raw
/// output at the connector boundary so callers never see ACP specifics).
#[derive(Debug, Clone)]
pub enum ProgressEvent {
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
    /// Deny everything — a dry run.
    DenyAll,
}

/// What a caller hands a connector to run one turn.
#[derive(Debug, Clone)]
pub struct TurnRequest {
    pub repo: PathBuf,
    pub agent: String,
    /// Desired model id, set on the agent's `Model` config option. `None` ⇒ leave
    /// the agent's default. Opaque — the connector passes it through, never reads it.
    pub model: Option<String>,
    /// Desired reasoning/effort level, set on the agent's `ThoughtLevel` config
    /// option. `None` ⇒ leave the agent's default. Opaque, like `model`.
    pub effort: Option<String>,
    pub prompt: String,
    pub permission: PermissionMode,
}

/// What a connector reports after a turn — for the caller's ledger/UI only.
#[derive(Debug, Clone, Default)]
pub struct TurnSummary {
    pub session_id: Option<String>,
    /// The model actually running, read from the session's `Model` config option.
    pub model: Option<String>,
    pub tokens: Option<u64>,
    pub cost_usd: Option<f64>,
    pub is_error: bool,
}

#[async_trait]
pub trait AgentConnector: Send + Sync {
    async fn run_turn(
        &self,
        req: TurnRequest,
        events: UnboundedSender<ProgressEvent>,
    ) -> Result<TurnSummary>;
}

pub mod native_acp;
pub mod preflight;
pub use native_acp::NativeAcpConnector;
