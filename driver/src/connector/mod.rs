//! The connector port. A connector runs ONE phase against a coding agent and
//! streams progress back. acpx is the first implementation; a native headless
//! connector can be added later without touching the supervisor.
//!
//! Nothing a connector reports is trusted for "done" — that's git + the gate.
//! Connector output feeds the ledger and the UI only.

use anyhow::Result;
use async_trait::async_trait;
use std::path::PathBuf;
use tokio::sync::mpsc::UnboundedSender;

/// A normalized progress update, agent-agnostic (mapped from the agent's raw
/// output at the connector boundary so the UI never sees acpx/ACP specifics).
#[derive(Debug, Clone)]
pub enum ProgressEvent {
    AgentText(String),
    ToolCall { name: String, detail: String },
    FileEdit { path: String },
    Notice(String),
    /// A line we couldn't classify — kept for debugging the NDJSON mapping.
    Raw(String),
}

/// What the supervisor hands a connector to run one phase.
#[derive(Debug, Clone)]
pub struct PhaseRequest {
    pub repo: PathBuf,
    pub agent: String,
    pub prompt: String,
}

/// What a connector reports after a phase run — for the ledger and UI only.
#[derive(Debug, Clone, Default)]
pub struct PhaseRunSummary {
    pub session_id: Option<String>,
    pub turns: Option<u64>,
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

pub mod acpx;
pub use acpx::AcpxConnector;
