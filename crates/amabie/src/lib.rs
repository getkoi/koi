//! Amabie — the recovery harness (repair + triage).
//!
//! Yokai classifies contract failures and decides *whether* to call Amabie;
//! Amabie owns the turn prompts, parsers, and `RECOVERY.md` note helpers. It
//! reaches agents through tori and never declares a phase "done".

use anyhow::Result;
use tokio::sync::mpsc::UnboundedSender;
use tori::{AgentConnector, PermissionMode, ProgressEvent, TurnRequest, TurnSummary};

mod note;
pub mod prompts;

pub use note::{append_note, Mode, RecoveryNote};
pub use prompts::{
    parse_emitted, parse_triage, repair as repair_prompt, triage as triage_prompt, triage_step,
    EmittedNote, TriageDecision, TriageStep,
};

/// Everything Amabie needs for one recovery turn.
#[derive(Debug, Clone)]
pub struct RunRequest {
    pub repo: std::path::PathBuf,
    pub agent: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// Pre-built prompt (from [`prompts::repair`] / [`prompts::triage`]).
    pub prompt: String,
    pub permission: PermissionMode,
}

/// Run one recovery turn: forward progress and capture agent text for parsing.
pub async fn run(
    req: RunRequest,
    connector: &dyn AgentConnector,
    events: UnboundedSender<ProgressEvent>,
) -> Result<(TurnSummary, String)> {
    let (ptx, mut prx) = tokio::sync::mpsc::unbounded_channel::<ProgressEvent>();
    let collector = {
        let events = events.clone();
        tokio::spawn(async move {
            let mut text = String::new();
            while let Some(ev) = prx.recv().await {
                if let ProgressEvent::AgentText(t) = &ev {
                    text.push_str(t);
                }
                let _ = events.send(ev);
            }
            text
        })
    };
    let summary = connector
        .run_turn(
            TurnRequest {
                repo: req.repo,
                agent: req.agent,
                model: req.model,
                effort: req.effort,
                prompt: req.prompt,
                permission: req.permission,
            },
            ptx,
        )
        .await?;
    let text = collector.await.unwrap_or_default();
    Ok((summary, text))
}
