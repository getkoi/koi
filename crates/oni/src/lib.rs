//! Oni is a method-agnostic, one-turn implementation harness.
//!
//! A caller supplies an opaque task and the connector settings. Oni executes
//! exactly one agent [`tori::TurnRequest`], streams its progress unchanged, and
//! returns the [`tori::TurnSummary`]. It performs no verification and never
//! claims that the resulting work is correct.

use std::path::PathBuf;

use anyhow::Result;
use tokio::sync::mpsc::UnboundedSender;
use tori::{AgentConnector, PermissionMode, ProgressEvent, TurnRequest, TurnSummary};

pub mod prompts;

/// Everything Oni needs to execute one implementation turn.
#[derive(Debug, Clone)]
pub struct RunRequest {
    /// Repository used as the agent's working directory.
    pub repo: PathBuf,
    /// Agent to drive, such as `claude`, `cursor`, or `opencode`.
    pub agent: String,
    /// Opaque model identifier; `None` leaves the agent's default selected.
    pub model: Option<String>,
    /// Opaque effort level; `None` leaves the agent's default selected.
    pub effort: Option<String>,
    /// Caller-supplied task, opaque to Oni.
    pub task: String,
    /// Permission policy for the turn.
    pub permission: PermissionMode,
}

/// Execute exactly one agent turn and return its operational summary.
///
/// Progress is forwarded unchanged through `events`. A successful return means
/// only that the connector completed; the caller remains responsible for
/// verifying the resulting working tree.
pub async fn run(
    req: RunRequest,
    connector: &dyn AgentConnector,
    events: UnboundedSender<ProgressEvent>,
) -> Result<TurnSummary> {
    connector
        .run_turn(
            TurnRequest {
                repo: req.repo,
                agent: req.agent,
                model: req.model,
                effort: req.effort,
                prompt: req.task,
                permission: req.permission,
            },
            events,
        )
        .await
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Mutex;

    use anyhow::{anyhow, Result};
    use async_trait::async_trait;
    use tokio::sync::mpsc::unbounded_channel;
    use tori::{AgentConnector, ProgressEvent, TurnRequest, TurnSummary};

    use super::{run, RunRequest};

    struct FakeConnector {
        requests: Mutex<Vec<TurnRequest>>,
        summary: TurnSummary,
        error: bool,
    }

    #[async_trait]
    impl AgentConnector for FakeConnector {
        async fn run_turn(
            &self,
            req: TurnRequest,
            events: tokio::sync::mpsc::UnboundedSender<ProgressEvent>,
        ) -> Result<TurnSummary> {
            self.requests.lock().unwrap().push(req);
            if self.error {
                return Err(anyhow!("connector failed"));
            }
            let _ = events.send(ProgressEvent::Notice("working".into()));
            Ok(self.summary.clone())
        }
    }

    fn request() -> RunRequest {
        RunRequest {
            repo: "/tmp/repo".into(),
            agent: "cursor".into(),
            model: Some("model-id".into()),
            effort: Some("high".into()),
            task: "Implement the task".into(),
            permission: tori::PermissionMode::ApproveReads,
        }
    }

    fn connector(error: bool) -> FakeConnector {
        FakeConnector {
            requests: Mutex::new(Vec::new()),
            summary: TurnSummary {
                session_id: Some("session-1".into()),
                ..TurnSummary::default()
            },
            error,
        }
    }

    #[tokio::test]
    async fn run_executes_exactly_one_turn() {
        let connector = connector(false);
        let (tx, _rx) = unbounded_channel();

        run(request(), &connector, tx).await.unwrap();

        assert_eq!(connector.requests.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn run_forwards_the_caller_request() {
        let connector = connector(false);
        let (tx, _rx) = unbounded_channel();

        run(request(), &connector, tx).await.unwrap();

        let requests = connector.requests.lock().unwrap();
        let actual = &requests[0];
        assert!(
            actual.repo == Path::new("/tmp/repo")
                && actual.agent == "cursor"
                && actual.model.as_deref() == Some("model-id")
                && actual.effort.as_deref() == Some("high")
                && actual.prompt == "Implement the task"
                && matches!(actual.permission, tori::PermissionMode::ApproveReads)
        );
    }

    #[tokio::test]
    async fn run_streams_connector_progress() {
        let connector = connector(false);
        let (tx, mut rx) = unbounded_channel();

        run(request(), &connector, tx).await.unwrap();

        assert!(matches!(
            rx.recv().await,
            Some(ProgressEvent::Notice(message)) if message == "working"
        ));
    }

    #[tokio::test]
    async fn run_returns_the_turn_summary() {
        let connector = connector(false);
        let (tx, _rx) = unbounded_channel();

        let summary = run(request(), &connector, tx).await.unwrap();

        assert_eq!(summary.session_id.as_deref(), Some("session-1"));
    }

    #[tokio::test]
    async fn run_propagates_connector_failures() {
        let connector = connector(true);
        let (tx, _rx) = unbounded_channel();

        let error = run(request(), &connector, tx).await.unwrap_err();

        assert_eq!(error.to_string(), "connector failed");
    }
}
