//! Repository-backed Dockerfile proposals stay in memory until build approval.
use super::jobs;
use super::prompts;
use anyhow::{bail, Result};
use serde::Deserialize;
use yokai::{gate_review, RunConfig};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Proposal {
    pub rationale: String,
    pub dockerfile: String,
    #[serde(skip)]
    pub original: String,
    #[serde(skip)]
    pub environment: String,
}
pub(super) async fn generate(
    cfg: &RunConfig,
    connector: &dyn tori::AgentConnector,
    feedback: &str,
    logs: &jobs::Logs,
) -> Result<Proposal> {
    let original = match std::fs::read_to_string(cfg.sandbox_dockerfile()) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    let environment = gate_review::environment_fingerprint(cfg)?;
    let prompt = prompts::sandbox(&prompts::Sandbox {
        context: &cfg.context_path().display().to_string(),
        repo: &cfg.repo.display().to_string(),
        backend: &format!("{:?}", cfg.sandbox.backend),
        image: cfg.sandbox.resolved_image(),
        agents: &format!("{:?}", cfg.agents_in_use()),
        original: &original,
        feedback,
    });
    let mut proposal: Proposal = jobs::propose(cfg, connector, prompt, logs).await?;
    if proposal.rationale.trim().is_empty() || proposal.dockerfile.trim().is_empty() {
        bail!("sandbox proposal needs a reason and complete Dockerfile");
    }
    proposal.original = original;
    proposal.environment = environment;
    Ok(proposal)
}
