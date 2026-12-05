//! Repository-backed Dockerfile proposals stay in memory until build approval.
use super::jobs;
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
    let prompt = format!("{}\nRead repository instructions, project manifests and {} in {}. Propose only the Dockerfile needed for the selected {:?} environment, image {} and agents {:?}. Read-only: do not edit, build, run checks, delegate or commit. Return ONLY one JSON object with exactly two string fields: rationale and dockerfile. Include the complete Dockerfile, preserving existing project requirements. Do not add a setup hook or require undeclared file changes. Existing Dockerfile:\n{}\nEnvironment diagnostic or revision request:\n{}", crate::guidance::Operation::Sandbox.proposal(), cfg.context_path().display(), cfg.repo.display(), cfg.sandbox.backend, cfg.sandbox.resolved_image(), cfg.agents_in_use(), original, feedback);
    let mut proposal: Proposal = jobs::propose(cfg, connector, prompt, logs).await?;
    if proposal.rationale.trim().is_empty() || proposal.dockerfile.trim().is_empty() {
        bail!("sandbox proposal needs a reason and complete Dockerfile");
    }
    proposal.original = original;
    proposal.environment = environment;
    Ok(proposal)
}
