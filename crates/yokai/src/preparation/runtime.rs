//! Small runtime form; only explicitly edited fields replace existing YAML.
use anyhow::{bail, Result};
use serde_yaml::Value;
use yokai::{config, settings, ModelTier, RunConfig, SandboxBackend};

pub(super) struct Draft {
    original: Option<Value>,
    before: Value,
    pub agent: String,
    pub model: String,
    pub environment: u8,
    pub image: String,
}
impl Draft {
    pub fn load(cfg: &RunConfig) -> Result<Self> {
        let candidate = cfg.preferred_candidate(config::RoleKind::Plan, ModelTier::Medium);
        let mut draft = Self {
            original: settings::read(&settings::durable_path(&cfg.working_folder))?,
            before: Value::Null,
            agent: candidate.map_or("claude", |c| c.agent.as_str()).into(),
            model: candidate.and_then(|c| c.model.clone()).unwrap_or_default(),
            environment: if !cfg.sandbox.enabled {
                0
            } else if cfg.sandbox.backend == SandboxBackend::Docker {
                1
            } else {
                2
            },
            image: cfg.sandbox.resolved_image().into(),
        };
        draft.before = draft.value()?;
        Ok(draft)
    }
    fn value(&self) -> Result<Value> {
        Ok(serde_yaml::to_value(serde_json::json!({
            "agent": self.agent, "model": if self.model.is_empty() { None } else { Some(&self.model) },
            "sandbox": { "enabled": self.environment != 0,
                "backend": if self.environment == 2 { "apple" } else { "docker" }, "image": self.image }
        }))?)
    }
    pub fn environment_label(&self) -> &'static str {
        match self.environment {
            1 => "Docker sandbox",
            2 => "Apple sandbox",
            _ => "Host",
        }
    }
    pub fn cycle_agent(&mut self) {
        let agents = ["claude", "cursor", "opencode", "codex"];
        let index = agents
            .iter()
            .position(|a| *a == self.agent)
            .map_or(0, |i| (i + 1) % agents.len());
        self.agent = agents[index].into();
        self.model.clear();
    }
    pub fn cycle_environment(&mut self, repo: &std::path::Path) {
        self.environment = (self.environment + 1) % 3;
        if self.environment != 0 && self.image.is_empty() {
            self.image = crate::setup::suggested_sandbox_image_tag(repo);
        }
    }
    pub fn save(&self, cfg: &RunConfig) -> Result<()> {
        let path = settings::durable_path(&cfg.working_folder);
        if settings::read(&path)? != self.original {
            bail!("settings changed during review; reload before continuing");
        }
        if self.environment != 0 && self.image.trim().is_empty() {
            bail!("choose a sandbox image before continuing");
        }
        let after = self.value()?;
        let mut value = self.original.clone().unwrap_or_else(|| self.before.clone());
        crate::init::apply_edits(&mut value, &self.before, &after);
        if self.before["agent"] != after["agent"] || self.before["model"] != after["model"] {
            // A simple agent/model change intentionally replaces all four candidate lists.
            // Advanced role and session settings stay intact.
            let candidate = serde_json::json!({"agent": self.agent, "model": if self.model.is_empty() { None } else { Some(&self.model) }});
            value["tiers"] = serde_yaml::to_value(
                serde_json::json!({"low":[candidate.clone()],"medium":[candidate.clone()],"high":[candidate.clone()],"ultra":[candidate]}),
            )?;
        }
        settings::validate(&path, &value)?;
        settings::write(&path, &value)?;
        crate::setup::ensure_gitignore(&cfg.repo)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unchanged_summary_preserves_custom_tiers_and_unrelated_nested_settings() {
        let (_dir, overrides) = super::super::tests::fixture();
        let cfg = super::super::resolve(&overrides, false).unwrap();
        let path = settings::durable_path(&cfg.working_folder);
        let original: Value = serde_yaml::from_str("agent: opencode\nsandbox: {enabled: false, name: custom}\nbuild: {max_iters: 9}\nsession_options: {fast: 'true'}\n").unwrap();
        settings::write(&path, &original).unwrap();
        let cfg = super::super::resolve(&overrides, false).unwrap();
        let draft = Draft::load(&cfg).unwrap();
        draft.save(&cfg).unwrap();
        assert_eq!(settings::read(&path).unwrap(), Some(original));
    }
    #[test]
    fn runtime_changes_save_only_on_continue_and_reject_concurrent_edits() {
        let (_dir, overrides) = super::super::tests::fixture();
        let cfg = super::super::resolve(&overrides, false).unwrap();
        let path = settings::durable_path(&cfg.working_folder);
        let before = std::fs::read(&path).unwrap();
        let mut draft = Draft::load(&cfg).unwrap();
        draft.agent = "opencode".into();
        draft.model = "project-model".into();
        draft.cycle_environment(&cfg.repo);
        assert_eq!(std::fs::read(&path).unwrap(), before);
        draft.save(&cfg).unwrap();
        let cfg = super::super::resolve(&overrides, false).unwrap();
        assert!(cfg.sandbox.enabled);
        assert_eq!(
            cfg.preferred_candidate(config::RoleKind::Plan, ModelTier::High)
                .unwrap()
                .model
                .as_deref(),
            Some("project-model")
        );
        assert!(draft.save(&cfg).is_err());
    }
}
