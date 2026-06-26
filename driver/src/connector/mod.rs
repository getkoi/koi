//! The connector port. A connector runs ONE phase against a coding agent and
//! streams progress back. The native ACP client is the only implementation
//! (ADR-0003); the trait keeps the supervisor agent-agnostic and the port open.
//!
//! Nothing a connector reports is trusted for "done" — that's git + the gate.
//! Connector output feeds the ledger and the UI only.

use anyhow::Result;
use async_trait::async_trait;
use std::path::PathBuf;
use tokio::sync::mpsc::UnboundedSender;

/// A normalized progress update, agent-agnostic (mapped from the agent's raw
/// output at the connector boundary so the UI never sees ACP specifics).
#[derive(Debug, Clone)]
pub enum ProgressEvent {
    AgentText(String),
    ToolCall {
        name: String,
        detail: String,
    },
    FileEdit {
        path: String,
    },
    /// The model the agent is running this phase (its ACP `Model` config option),
    /// reported once the session opens. `None`-equivalent simply never fires.
    Model(String),
    Notice(String),
    /// A line we couldn't classify — kept for debugging the NDJSON mapping.
    Raw(String),
}

/// How much the agent is allowed to do without a human. Mapped to the agent
/// client's permission flags at the connector boundary.
#[derive(Debug, Clone, Default)]
pub enum PermissionMode {
    /// Auto-approve everything. Default — the driver runs unattended.
    #[default]
    ApproveAll,
    /// Auto-approve reads; deny writes (no prompt is possible headless).
    ApproveReads,
    /// Deny everything — a dry run.
    DenyAll,
}

/// What the supervisor hands a connector to run one phase.
#[derive(Debug, Clone)]
pub struct PhaseRequest {
    pub repo: PathBuf,
    pub agent: String,
    /// Desired model id, set on the agent's `Model` config option. `None` ⇒ leave
    /// the agent's default. Opaque — the connector passes it through, never reads it.
    pub model: Option<String>,
    pub prompt: String,
    pub permission: PermissionMode,
}

/// What a connector reports after a phase run — for the ledger and UI only.
#[derive(Debug, Clone, Default)]
pub struct PhaseRunSummary {
    pub session_id: Option<String>,
    /// The model actually running, read from the session's `Model` config option.
    pub model: Option<String>,
    pub tokens: Option<u64>,
    pub cost_usd: Option<f64>,
    pub is_error: bool,
}

#[async_trait]
pub trait AgentConnector: Send + Sync {
    async fn run_phase(
        &self,
        req: PhaseRequest,
        events: UnboundedSender<ProgressEvent>,
    ) -> Result<PhaseRunSummary>;
}

pub mod native_acp;
pub use native_acp::NativeAcpConnector;
