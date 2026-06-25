//! Git checks. The supervisor proves a phase committed by comparing HEAD before
//! and after — it never trusts the agent's claim that it committed.

use anyhow::{Context, Result};
use std::path::Path;
use tokio::process::Command;

/// Full SHA of the current HEAD.
pub async fn head(repo: &Path) -> Result<String> {
    let out = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(repo)
        .output()
        .await
        .context("running git rev-parse")?;

    if !out.status.success() {
        anyhow::bail!(
            "git rev-parse failed in {}: {}",
            repo.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}
