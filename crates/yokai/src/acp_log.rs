//! `--acp-log <FILE>`: the opt-in ACP traffic log for one launch (ADR-0072).
//!
//! A debugging aid for a misbehaving adapter. Off unless the flag is given:
//! there is no YAML key and no environment variable, so it cannot be switched on
//! by a committed file or a forgotten shell profile. Yokai only chooses where the
//! file goes and which folders it may never be in; Tori records, redacts, caps
//! and writes (`tori::acp_log`).
//!
//! The log reaches every turn of the run through [`LoggedConnector`], a wrapper
//! around the real connector that puts it on each [`TurnRequest`] that has none
//! (the same pattern as the abort token, ADR-0071).

use anyhow::Result;
use async_trait::async_trait;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::mpsc::Sender;
use tori::{AcpLog, AgentConnector, ProgressEvent, TurnRequest, TurnSummary};

use crate::config::{project_home_of, RunConfig};

/// The start-of-run warning (one line, on stderr), shown wherever the flag is on.
pub fn warning(path: &Path) -> String {
    format!(
        "ACP log on: {} will hold prompts, file contents and diffs from this run (secrets \
         masked, nothing else); review it before sharing",
        path.display()
    )
}

/// Why the flag is refused in sandbox mode: the run happens inside the VM.
pub const SANDBOX_REFUSAL: &str = "--acp-log is not available in sandbox mode: the agent runs \
inside the VM, where this path does not exist. Re-run with --host to log on the host, or drop \
--acp-log";

/// Open the log at `path` (relative to the current directory). Refuses any path
/// inside the repository, the project home (`.koi/`) or the working folder —
/// all of them can be committed — besides Tori's own refusals (existing file or
/// symlink, missing folder).
pub fn open(path: &Path, cfg: &RunConfig) -> Result<AcpLog> {
    let home = project_home_of(&cfg.working_folder);
    AcpLog::create(path, &[&cfg.repo, &home, &cfg.working_folder])
}

/// A connector that hands the run's [`AcpLog`] to every turn.
pub struct LoggedConnector {
    inner: Arc<dyn AgentConnector>,
    log: AcpLog,
}

impl LoggedConnector {
    pub fn new(inner: Arc<dyn AgentConnector>, log: AcpLog) -> Self {
        Self { inner, log }
    }
}

/// `inner` unchanged without a log (nothing is installed); wrapped with one.
pub fn wrap(inner: Box<dyn AgentConnector>, log: Option<&AcpLog>) -> Box<dyn AgentConnector> {
    match log {
        None => inner,
        Some(log) => Box::new(LoggedConnector::new(Arc::from(inner), log.clone())),
    }
}

#[async_trait]
impl AgentConnector for LoggedConnector {
    async fn run_turn(
        &self,
        mut req: TurnRequest,
        events: Sender<ProgressEvent>,
    ) -> Result<TurnSummary> {
        req.acp_log.get_or_insert_with(|| self.log.clone());
        self.inner.run_turn(req, events).await
    }

    fn for_parallel(&self) -> Box<dyn AgentConnector> {
        Box::new(LoggedConnector {
            inner: Arc::from(self.inner.for_parallel()),
            log: self.log.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Records whether each turn carried a log.
    #[derive(Clone, Default)]
    struct Sees(Arc<Mutex<Vec<bool>>>);

    #[async_trait]
    impl AgentConnector for Sees {
        async fn run_turn(
            &self,
            req: TurnRequest,
            _events: Sender<ProgressEvent>,
        ) -> Result<TurnSummary> {
            self.0.lock().unwrap().push(req.acp_log.is_some());
            Ok(TurnSummary::default())
        }
        fn for_parallel(&self) -> Box<dyn AgentConnector> {
            Box::new(self.clone())
        }
    }

    fn req() -> TurnRequest {
        TurnRequest {
            continuation_prompt: None,
            repo: ".".into(),
            agent: "cursor".into(),
            model: None,
            effort: None,
            session_options: Default::default(),
            timeout: None,
            prompt: "p".into(),
            permission: tori::PermissionMode::ApproveAll,
            live_session_path: None,
            live_session_role: None,
            resume_session_id: None,
            cancel: None,
            acp_log: None,
        }
    }

    fn cfg(repo: &Path) -> RunConfig {
        let mut cfg = RunConfig::for_tests("cursor");
        cfg.repo = repo.to_path_buf();
        cfg.working_folder = repo.join(".koi/run");
        cfg
    }

    #[tokio::test]
    async fn without_the_flag_no_turn_carries_a_log() {
        let seen = Sees::default();
        let conn = wrap(Box::new(seen.clone()), None);
        let (tx, _rx) = tori::progress_channel();
        conn.run_turn(req(), tx.clone()).await.unwrap();
        conn.for_parallel().run_turn(req(), tx).await.unwrap();
        assert_eq!(*seen.0.lock().unwrap(), vec![false, false]);
    }

    #[tokio::test]
    async fn with_the_flag_every_turn_and_every_parallel_turn_carries_it() {
        let dir = tempfile::tempdir().unwrap();
        let log = AcpLog::create(&dir.path().join("acp.jsonl"), &[]).unwrap();
        let seen = Sees::default();
        let conn = wrap(Box::new(seen.clone()), Some(&log));
        let (tx, _rx) = tori::progress_channel();
        conn.run_turn(req(), tx.clone()).await.unwrap();
        conn.for_parallel().run_turn(req(), tx).await.unwrap();
        assert_eq!(*seen.0.lock().unwrap(), vec![true, true]);
    }

    #[test]
    fn the_log_never_lands_where_it_could_be_committed() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(repo.join(".koi/run")).unwrap();
        let cfg = cfg(&repo);
        for inside in [
            repo.join("acp.jsonl"),
            repo.join(".koi/acp.jsonl"),
            repo.join(".koi/run/acp.jsonl"),
        ] {
            let err = open(&inside, &cfg).unwrap_err().to_string();
            assert!(
                err.contains("refusing to write the ACP log inside"),
                "{err}"
            );
            assert!(!inside.exists());
        }
        // A working folder outside the repository is refused too.
        let mut outside_wf = cfg.clone();
        outside_wf.working_folder = dir.path().join("wf");
        std::fs::create_dir_all(&outside_wf.working_folder).unwrap();
        assert!(open(&outside_wf.working_folder.join("acp.jsonl"), &outside_wf).is_err());
        let ok = dir.path().join("acp.jsonl");
        open(&ok, &cfg).unwrap().finish();
        assert!(ok.is_file());
    }

    #[test]
    fn the_warning_names_the_file_and_what_it_holds() {
        let w = warning(Path::new("/tmp/acp.jsonl"));
        assert!(w.contains("/tmp/acp.jsonl"));
        assert!(w.contains("prompts") && w.contains("review"));
        assert!(!w.contains('\n'), "one line");
    }
}
