use super::jobs::{self, Logs};
use super::prompts;
use anyhow::{bail, Result};
use std::collections::BTreeMap;
use tori::AgentConnector;
use yokai::{assessment, config::PhaseOverride, RunConfig};

#[derive(Clone)]
pub(super) struct Draft {
    pub scope: BTreeMap<String, String>,
    pub choices: BTreeMap<String, PhaseOverride>,
    existing: Option<serde_yaml::Value>,
}
impl Draft {
    pub fn load(cfg: &RunConfig) -> Result<Self> {
        let scope = assessment::capture(cfg)?;
        let choices = scope
            .keys()
            .map(|id| (id.clone(), cfg.phases.get(id).cloned().unwrap_or_default()))
            .collect();
        Ok(Self {
            scope,
            choices,
            existing: yokai::settings::read(&cfg.working_folder.join("yokai.yml"))?,
        })
    }
    pub async fn generate(
        &self,
        cfg: &RunConfig,
        connector: &dyn AgentConnector,
        feedback: &str,
        logs: &Logs,
    ) -> Result<BTreeMap<String, PhaseOverride>> {
        let prompt = prompts::assessment(&prompts::Assessment {
            context: &cfg.context_path().display().to_string(),
            method: &cfg.method_path().display().to_string(),
            repo: &cfg.repo.display().to_string(),
            scope: &serde_json::to_string(&self.scope)?,
            choices: &serde_json::to_string(&self.choices)?,
            feedback,
        });
        jobs::propose(cfg, connector, prompt, logs).await
    }
    pub fn save(&self, cfg: &RunConfig) -> Result<()> {
        if yokai::settings::read(&cfg.working_folder.join("yokai.yml"))? != self.existing {
            bail!("effort settings changed during review; reload before saving");
        }
        assessment::record(cfg, &self.scope, self.choices.clone())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reviewed_rows_preserve_unrelated_settings_and_detect_concurrent_scope_changes() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = RunConfig::for_tests("unused");
        cfg.repo = dir.path().into();
        cfg.working_folder = dir.path().join(".koi/run");
        std::fs::create_dir_all(&cfg.working_folder).unwrap();
        std::fs::write(cfg.context_path(), "## Verification bar\nbash check.sh\n").unwrap();
        std::fs::write(
            cfg.backlog_path(),
            "### [todo] P2 - State machine\nKeep invariants.\n",
        )
        .unwrap();
        std::fs::write(
            cfg.working_folder.join("yokai.yml"),
            "build: {max_iters: 3}\n",
        )
        .unwrap();
        let mut draft = Draft::load(&cfg).unwrap();
        assert!(
            draft.save(&cfg).is_err(),
            "incomplete rows cannot be approved"
        );
        let choice = draft.choices.get_mut("P2").unwrap();
        choice.tier = Some(yokai::ModelTier::High);
        choice.reason = Some("Shared state invariants".into());
        let before = std::fs::read(cfg.backlog_path()).unwrap();
        draft.save(&cfg).unwrap();
        let settings = yokai::settings::read(&cfg.working_folder.join("yokai.yml"))
            .unwrap()
            .unwrap();
        assert_eq!(settings["build"]["max_iters"], 3);
        assert_eq!(settings["phases"]["P2"]["tier"], "high");
        assert_eq!(std::fs::read(cfg.backlog_path()).unwrap(), before);
        cfg.phases = yokai::config::load_project(&cfg.working_folder)
            .unwrap()
            .phases
            .unwrap();
        yokai::assessment::check(&cfg).unwrap();
        let draft = Draft::load(&cfg).unwrap();
        std::fs::write(
            cfg.backlog_path(),
            "### [todo] P2 - Networking\nAdd synchronization.\n",
        )
        .unwrap();
        assert!(
            draft.save(&cfg).is_err(),
            "scope changed during active review"
        );
        yokai::assessment::check(&cfg).unwrap(); // saved skill/YAML choices stay authoritative
    }
}
