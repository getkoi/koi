//! Run configuration and the canonical paths within a junji working folder.

use crate::connector::PermissionMode;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct RunConfig {
    /// Git repo the agent works in (cwd for the connector). Default: current dir.
    pub repo: PathBuf,
    /// Junji working folder, e.g. `.junji/<project>`.
    pub working_folder: PathBuf,
    /// Agent name to drive (`claude` | `cursor`).
    pub agent: String,
    /// Desired model id, passed opaquely to the agent (`--model`). `None` ⇒ the
    /// agent's default. The driver never enumerates or interprets this string.
    pub model: Option<String>,
    /// Run until a halt condition (`true`) vs run exactly one phase (`false`).
    pub auto: bool,
    /// How much the agent may do without a human.
    pub permission: PermissionMode,
}

impl RunConfig {
    pub fn worklog_path(&self) -> PathBuf {
        self.working_folder.join("WORKLOG.md")
    }

    pub fn how_we_work_path(&self) -> PathBuf {
        self.working_folder.join("HOW-WE-WORK.md")
    }

    /// The gate is an executable: exit 0 ⇒ the phase passed verification.
    pub fn gate_script(&self) -> PathBuf {
        self.working_folder.join("gate.sh")
    }

    pub fn ledger_path(&self) -> PathBuf {
        self.working_folder.join("ledger.jsonl")
    }

    /// The prompt handed to the agent for "do the next task". Uses an absolute
    /// path because the agent runs with `cwd = repo`, which may differ from the
    /// driver's own working directory.
    pub fn next_task_prompt(&self) -> String {
        let p = self.how_we_work_path();
        let abs = std::fs::canonicalize(&p).unwrap_or(p);
        format!("Read {} and do the next task.", abs.display())
    }
}
