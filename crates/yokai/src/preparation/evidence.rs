//! In-memory smoke evidence; never a new durable approval receipt.
use yokai::{gate_review, RunConfig};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Evidence {
    tree: String,
    gate: gate_review::Review,
    environment: String,
}
impl Evidence {
    pub async fn capture(cfg: &RunConfig) -> Option<Self> {
        Some(Self {
            tree: product(cfg).await?,
            gate: gate_review::capture(cfg).ok()?,
            environment: gate_review::environment_fingerprint(cfg).ok()?,
        })
    }
}
pub(super) async fn product(cfg: &RunConfig) -> Option<String> {
    let relative = cfg.working_folder.strip_prefix(&cfg.repo).ok()?.to_str()?;
    yokai::vcs::product_tree_fingerprint(
        &cfg.repo,
        relative,
        yokai::vcs::ProductTreeSource::Worktree,
    )
    .await
    .ok()
    .flatten()
}
