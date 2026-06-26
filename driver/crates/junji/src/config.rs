//! Run configuration and the canonical paths within a junji working folder.

use acp_connector::PermissionMode;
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
    /// Proceed through 🔒 gated phases instead of halting at them — the human
    /// go-ahead, given once at launch (`--allow-gated`). Off by default.
    pub allow_gated: bool,
    /// Run exactly one phase then stop (`--once`) instead of looping until a halt.
    pub run_once: bool,
    /// How much the agent may do without a human.
    pub permission: PermissionMode,
    /// Opt-in 3-act flow (ADR-0006); `None` ⇒ the default single-turn flow.
    pub anubis: Option<AnubisConfig>,
}

/// Configuration for the opt-in 3-act flow (Plan → Build → Seal).
#[derive(Debug, Clone)]
pub struct AnubisConfig {
    /// Max anubis correction iterations for the Build act.
    pub max_iters: u32,
}

impl RunConfig {
    pub fn worklog_path(&self) -> PathBuf {
        self.working_folder.join("WORKLOG.md")
    }

    pub fn how_we_work_path(&self) -> PathBuf {
        self.working_folder.join("HOW-WE-WORK.md")
    }

    pub fn context_path(&self) -> PathBuf {
        self.working_folder.join("CONTEXT.md")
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
    /// driver's own working directory. With `--allow-gated`, it also tells the
    /// agent that 🔒 phases are pre-authorized for this run — otherwise the
    /// agent's own protocol (HOW-WE-WORK.md says "stop at a gated phase") would
    /// refuse the very phase the driver just chose to proceed through.
    pub fn next_task_prompt(&self) -> String {
        let p = self.how_we_work_path();
        let abs = std::fs::canonicalize(&p).unwrap_or(p);
        let mut prompt = format!("Read {} and do the next task.", abs.display());
        if self.allow_gated {
            prompt.push_str(
                " 🔒 gated phases are pre-authorized for this run — proceed through the next phase \
                 even if it is gated, instead of stopping to ask a human.",
            );
        }
        prompt
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn cfg(allow_gated: bool) -> RunConfig {
        RunConfig {
            repo: PathBuf::from("."),
            working_folder: PathBuf::from(".junji/x"),
            agent: "claude".into(),
            model: None,
            allow_gated,
            run_once: false,
            permission: PermissionMode::ApproveAll,
            anubis: None,
        }
    }

    #[test]
    fn prompt_authorizes_gated_only_when_allowed() {
        assert!(!cfg(false).next_task_prompt().contains("pre-authorized"));
        let p = cfg(true).next_task_prompt();
        assert!(p.contains("do the next task"));
        assert!(p.contains("pre-authorized"));
    }
}
