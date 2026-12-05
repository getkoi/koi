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
    pub use_tiers: bool,
    pub mode_selected: bool,
    pub bands: [Vec<yokai::Candidate>; 4],
    original_bands: [Vec<yokai::Candidate>; 4],
}
impl Draft {
    pub fn load(cfg: &RunConfig) -> Result<Self> {
        let candidate = cfg.preferred_candidate(config::RoleKind::Plan, ModelTier::Medium);
        let original = settings::read(&settings::durable_path(&cfg.working_folder))?;
        let bands = [
            cfg.tiers.low.clone(),
            cfg.tiers.medium.clone(),
            cfg.tiers.high.clone(),
            cfg.tiers.ultra.clone(),
        ];
        let use_tiers = original
            .as_ref()
            .and_then(|value| value["model_mode"].as_str())
            == Some("tiers")
            || bands[0].len() != 1
            || bands.iter().any(|band| band != &bands[0])
            || bands[0]
                .iter()
                .any(|candidate| candidate.effort.is_some() || candidate.speed.is_some());
        let mut draft = Self {
            original,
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
            use_tiers,
            mode_selected: false,
            original_bands: bands.clone(),
            bands,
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
    pub fn cycle_agent_for(&mut self, tier: Option<ModelTier>, direction: isize) {
        let agents = yokai::agent_launch::offered();
        let index = agents
            .iter()
            .position(|a| a == self.agent_for(tier))
            .map_or(0, |i| {
                (i as isize + direction).rem_euclid(agents.len() as isize) as usize
            });
        if let Some(tier) = tier {
            self.bands[tier_index(tier)][0] =
                crate::init::stamp_candidate(&agents[index], None, None);
        } else {
            self.agent = agents[index].clone();
            self.model.clear();
        }
    }
    pub fn cycle_environment_by(&mut self, repo: &std::path::Path, direction: isize) {
        self.environment = (self.environment as isize + direction).rem_euclid(3) as u8;
        if self.environment != 0 && self.image.is_empty() {
            self.image = crate::setup::suggested_sandbox_image_tag(repo);
        }
    }
    pub fn model_changed(&self) -> bool {
        self.before["agent"].as_str() != Some(self.agent.as_str())
            || self.before["model"].as_str().unwrap_or("") != self.model
    }
    pub fn has_custom_tiers(&self, cfg: &RunConfig) -> bool {
        cfg.tiers.low.len() != 1
            || [ModelTier::Medium, ModelTier::High, ModelTier::Ultra]
                .iter()
                .any(|tier| cfg.tiers.list(*tier) != cfg.tiers.low)
            || cfg
                .tiers
                .low
                .iter()
                .any(|candidate| candidate.effort.is_some() || candidate.speed.is_some())
    }
    pub fn agent_for(&self, tier: Option<ModelTier>) -> &str {
        tier.map_or(&self.agent, |tier| &self.bands[tier_index(tier)][0].agent)
    }
    pub fn model_for(&self, tier: Option<ModelTier>) -> &str {
        tier.map_or(&self.model, |tier| {
            self.bands[tier_index(tier)][0]
                .model
                .as_deref()
                .unwrap_or("")
        })
    }
    pub fn set_model(&mut self, tier: Option<ModelTier>, model: String) {
        if let Some(tier) = tier {
            self.bands[tier_index(tier)][0].model =
                if model.is_empty() { None } else { Some(model) };
        } else {
            self.model = model;
        }
    }
    pub fn accept_gate_metadata(&mut self, cfg: &RunConfig) -> Result<()> {
        self.accept_saved(cfg, "gate_review")
    }
    /// Setup saved `key` itself, outside this draft: take the saved value so the
    /// draft does not read it as a concurrent edit.
    pub fn accept_saved(&mut self, cfg: &RunConfig, key: &str) -> Result<()> {
        let current =
            settings::read(&settings::durable_path(&cfg.working_folder))?.unwrap_or_default();
        match (&mut self.original, current.get(key)) {
            (Some(original), Some(saved)) => original[key] = saved.clone(),
            (Some(original), None) => {
                if let Some(mapping) = original.as_mapping_mut() {
                    mapping.remove(Value::from(key));
                }
            }
            (None, _) => {}
        }
        Ok(())
    }
    pub fn reviewed_value(&self, cfg: &RunConfig) -> Result<Value> {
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
        if self.mode_selected {
            value["model_mode"] = Value::from(if self.use_tiers { "tiers" } else { "single" });
        }
        if self.use_tiers {
            for (index, name) in ["low", "medium", "high", "ultra"].iter().enumerate() {
                if self.bands[index] != self.original_bands[index] {
                    settings::merge(
                        &mut value["tiers"],
                        serde_yaml::to_value(serde_json::json!({*name: self.bands[index]}))?,
                    );
                }
            }
        } else if self.model_changed() || (self.mode_selected && self.has_custom_tiers(cfg)) {
            // A simple agent/model change intentionally replaces all four candidate lists.
            // Advanced role and session settings stay intact.
            let candidate = serde_json::json!({"agent": self.agent, "model": if self.model.is_empty() { None } else { Some(&self.model) }});
            let bands = serde_yaml::to_value(
                serde_json::json!({"low":[candidate.clone()],"medium":[candidate.clone()],"high":[candidate.clone()],"ultra":[candidate]}),
            )?;
            settings::merge(&mut value["tiers"], bands);
        }
        settings::validate(&path, &value)?;
        Ok(value)
    }
    pub fn save(&self, cfg: &RunConfig) -> Result<()> {
        let path = settings::durable_path(&cfg.working_folder);
        let value = self.reviewed_value(cfg)?;
        settings::write(&path, &value)?;
        crate::setup::ensure_gitignore(&cfg.repo)?;
        Ok(())
    }
}

pub(super) fn tier_index(tier: ModelTier) -> usize {
    match tier {
        ModelTier::Low => 0,
        ModelTier::Medium => 1,
        ModelTier::High => 2,
        ModelTier::Ultra => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tier_edits_preserve_fallbacks_other_bands_and_the_saved_style() {
        let (_dir, overrides) = super::super::tests::fixture();
        let path = settings::durable_path(&overrides.working_folder);
        std::fs::write(&path, "agent: claude\nbuild: {max_iters: 7}\ntiers:\n  retry_after_secs: 90\n  high: [{agent: claude, model: opus}, {agent: codex, model: fallback}]\n").unwrap();
        let cfg = super::super::resolve(&overrides, false).unwrap();
        let mut draft = Draft::load(&cfg).unwrap();
        draft.mode_selected = true;
        draft.set_model(Some(ModelTier::High), "chosen".into());
        draft.save(&cfg).unwrap();
        let saved = settings::read(&path).unwrap().unwrap();
        assert_eq!(saved["tiers"]["high"][0]["model"], "chosen");
        assert_eq!(saved["tiers"]["high"][1]["model"], "fallback");
        assert_eq!(saved["tiers"]["retry_after_secs"], 90);
        assert_eq!(saved["build"]["max_iters"], 7);
        let cfg = super::super::resolve(&overrides, false).unwrap();
        assert!(Draft::load(&cfg).unwrap().use_tiers);
    }
    #[test]
    fn unchanged_summary_preserves_custom_tiers_and_unrelated_nested_settings() {
        let (_dir, overrides) = super::super::tests::fixture();
        let cfg = super::super::resolve(&overrides, false).unwrap();
        let path = settings::durable_path(&cfg.working_folder);
        let original: Value = serde_yaml::from_str("agent: opencode\nsandbox: {enabled: false, name: custom}\nbuild: {max_iters: 9}\nsession_options: {fast: 'true'}\n").unwrap();
        settings::write(&path, &original).unwrap();
        let cfg = super::super::resolve(&overrides, false).unwrap();
        let mut draft = Draft::load(&cfg).unwrap();
        draft.accept_gate_metadata(&cfg).unwrap();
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
        draft.cycle_environment_by(&cfg.repo, 1);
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

    #[test]
    fn replacing_model_bands_preserves_retry_policy() {
        let (_dir, overrides) = super::super::tests::fixture();
        let path = settings::durable_path(&overrides.working_folder);
        std::fs::write(&path, "agent: claude\ntiers:\n  retry_after_secs: 90\n  high: [{agent: claude, model: opus}]\n").unwrap();
        let cfg = super::super::resolve(&overrides, false).unwrap();
        let mut draft = Draft::load(&cfg).unwrap();
        draft.use_tiers = false;
        draft.mode_selected = true;
        draft.model = "sonnet".into();
        draft.save(&cfg).unwrap();
        let saved = settings::read(&path).unwrap().unwrap();
        assert_eq!(saved["tiers"]["retry_after_secs"], 90);
        assert_eq!(saved["tiers"]["high"][0]["model"], "sonnet");
    }

    #[tokio::test]
    async fn advanced_editor_receives_unsaved_runtime_and_preserves_nested_settings() {
        let (_dir, overrides) = super::super::tests::fixture();
        let path = settings::durable_path(&overrides.working_folder);
        std::fs::write(
            &path,
            "agent: claude\nagent_timeout_secs: 47\nsandbox: {enabled: false, cpus: 6}\n",
        )
        .unwrap();
        let before = std::fs::read(&path).unwrap();
        let cfg = super::super::resolve(&overrides, false).unwrap();
        let mut draft = Draft::load(&cfg).unwrap();
        draft.agent = "codex".into();
        draft.model = "project-model".into();
        draft.environment = 1;
        draft.image = "project-image".into();
        let proposed = draft.reviewed_value(&cfg).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), before);
        crate::init::run_draft(
            crate::init::InitOptions {
                repo: cfg.repo.clone(),
                working_folder: cfg.working_folder.clone(),
                yes: true,
                agent: None,
                model: None,
                effort: None,
                max_iters: None,
            },
            yokai::ThemeHour::Terminal,
            Some(proposed),
        )
        .await
        .unwrap();
        let saved = settings::read(&path).unwrap().unwrap();
        assert_eq!(saved["tiers"]["high"][0]["model"], "project-model");
        assert_eq!(saved["agent"], "codex");
        assert_eq!(saved["agent_timeout_secs"], 47);
        assert_eq!(saved["sandbox"]["cpus"], 6);
        assert_eq!(saved["sandbox"]["image"], "project-image");
        assert_eq!(saved["sandbox"]["enabled"], true);
    }
}
