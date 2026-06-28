//! Run configuration and the canonical paths within a junji working folder.

use acp_connector::PermissionMode;
use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct RunConfig {
    /// Git repo the agent works in (cwd for the connector). Default: current dir.
    pub repo: PathBuf,
    /// Junji working folder. Default: `.junji`.
    pub working_folder: PathBuf,
    /// Agent name to drive (`claude` | `cursor`).
    pub agent: String,
    /// Desired model id, passed opaquely to the agent (`--model`). `None` ⇒ the
    /// agent's default. The driver never enumerates or interprets this string.
    pub model: Option<String>,
    /// Desired effort/reasoning level, passed opaquely to the agent. `None` ⇒ the
    /// agent's default. Like `model`, never enumerated or interpreted.
    pub effort: Option<String>,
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

/// Configuration for the anubis flow (Plan → Build → Seal). The driver-facing
/// subset of anubis's options (ADR-0007); the sensor (the gate) and the judge's
/// advisory-only authority are junji's contract, not configurable here.
#[derive(Debug, Clone)]
pub struct AnubisConfig {
    /// Max anubis correction iterations for the Build act.
    pub max_iters: u32,
    /// Run the advisory review judge each iteration.
    pub judge: bool,
    /// Model for the judge's review turn; `None` ⇒ reuse `model`.
    pub judge_model: Option<String>,
    /// Feedforward guide files the coder reads first (besides CONTEXT/HOW-WE-WORK).
    pub guides: Vec<PathBuf>,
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

    /// The session log — the per-turn counterpart to the per-phase ledger (ADR-0009).
    pub fn sessions_path(&self) -> PathBuf {
        self.working_folder.join("sessions.jsonl")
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

/// The per-phase implementation strategy (CONTEXT glossary: *Flow*). Selected per
/// project in `config.yml`; `--flow` overrides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Flow {
    SingleTurn,
    Anubis,
}

/// How much the agent may do without a human — the config-file spelling of
/// [`PermissionMode`].
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PermissionChoice {
    ApproveAll,
    ApproveReads,
    DenyAll,
}

impl From<PermissionChoice> for PermissionMode {
    fn from(p: PermissionChoice) -> Self {
        match p {
            PermissionChoice::ApproveAll => PermissionMode::ApproveAll,
            PermissionChoice::ApproveReads => PermissionMode::ApproveReads,
            PermissionChoice::DenyAll => PermissionMode::DenyAll,
        }
    }
}

/// `.junji/config.yml` — the driver's per-project settings (ADR-0007). Every field is
/// optional; a missing file or field falls back through [`resolve`].
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectConfig {
    pub agent: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub flow: Option<Flow>,
    pub permission: Option<PermissionChoice>,
}

/// `.junji/anubis.yml` — the safe anubis tuning surface (ADR-0007). The sensor (the
/// gate) and the judge's advisory-only authority are junji's contract, not here.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnubisFileConfig {
    pub max_iters: Option<u32>,
    pub judge: Option<bool>,
    pub judge_model: Option<String>,
    pub guides: Option<Vec<PathBuf>>,
}

pub fn project_config_path(working_folder: &Path) -> PathBuf {
    working_folder.join("config.yml")
}

pub fn anubis_config_path(working_folder: &Path) -> PathBuf {
    working_folder.join("anubis.yml")
}

/// Read `config.yml` if present; a missing file is the empty config (all defaults).
pub fn load_project(working_folder: &Path) -> Result<ProjectConfig> {
    let path = project_config_path(working_folder);
    match std::fs::read_to_string(&path) {
        Ok(s) => serde_yaml::from_str(&s).with_context(|| format!("parsing {}", path.display())),
        Err(_) => Ok(ProjectConfig::default()),
    }
}

/// Read `anubis.yml` if present; a missing file is the empty config (all defaults).
pub fn load_anubis(working_folder: &Path) -> Result<AnubisFileConfig> {
    let path = anubis_config_path(working_folder);
    match std::fs::read_to_string(&path) {
        Ok(s) => serde_yaml::from_str(&s).with_context(|| format!("parsing {}", path.display())),
        Err(_) => Ok(AnubisFileConfig::default()),
    }
}

/// The per-invocation inputs [`resolve`] merges over `config.yml` (ADR-0007
/// precedence: flag > file > default). Per-run choices (`allow_gated`, `run_once`)
/// live here only — never in the committed file.
pub struct Overrides {
    pub repo: PathBuf,
    pub working_folder: PathBuf,
    pub agent: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub flow: Option<Flow>,
    pub permission: Option<PermissionMode>,
    pub anubis_max_iters: Option<u32>,
    pub allow_gated: bool,
    pub run_once: bool,
}

/// Build a [`RunConfig`] by merging CLI overrides over `config.yml`/`anubis.yml` over
/// built-in defaults. The no-config fallback flow is `single-turn` (ADR-0006 holds);
/// the `init` wizard is what defaults a *new* project to `anubis`.
pub fn resolve(cli: Overrides) -> Result<RunConfig> {
    let proj = load_project(&cli.working_folder)?;
    let flow = cli.flow.or(proj.flow).unwrap_or(Flow::SingleTurn);
    let anubis = match flow {
        Flow::SingleTurn => None,
        Flow::Anubis => {
            let af = load_anubis(&cli.working_folder)?;
            Some(AnubisConfig {
                max_iters: cli.anubis_max_iters.or(af.max_iters).unwrap_or(3),
                judge: af.judge.unwrap_or(true),
                judge_model: af.judge_model,
                guides: af.guides.unwrap_or_default(),
            })
        }
    };
    Ok(RunConfig {
        repo: cli.repo,
        working_folder: cli.working_folder,
        agent: cli.agent.or(proj.agent).unwrap_or_else(|| "claude".into()),
        model: cli.model.or(proj.model),
        effort: cli.effort.or(proj.effort),
        allow_gated: cli.allow_gated,
        run_once: cli.run_once,
        permission: cli
            .permission
            .or(proj.permission.map(Into::into))
            .unwrap_or_default(),
        anubis,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn cfg(allow_gated: bool) -> RunConfig {
        RunConfig {
            repo: PathBuf::from("."),
            working_folder: PathBuf::from(".junji"),
            agent: "claude".into(),
            model: None,
            effort: None,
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
