//! Git checks. The supervisor proves a phase committed by comparing HEAD before
//! and after — it never trusts the agent's claim that it committed.

use anyhow::{Context, Result};
use std::path::Path;
use tokio::process::Command;

/// Full SHA of the current `HEAD`, or `None` if the repo has no commits yet (an
/// unborn `HEAD` — the normal state of a freshly-initialized project repo, e.g.
/// right after `/junji bootstrap` before the first phase commits). Errors only
/// when `repo` isn't a git work tree at all.
pub async fn head(repo: &Path) -> Result<Option<String>> {
    let out = Command::new("git")
        .args(["rev-parse", "--verify", "--quiet", "HEAD"])
        .current_dir(repo)
        .output()
        .await
        .context("running git rev-parse")?;

    if out.status.success() {
        return Ok(Some(
            String::from_utf8_lossy(&out.stdout).trim().to_string(),
        ));
    }

    // Non-zero exit means either an unborn HEAD (no commits yet) or that this
    // isn't a git work tree. Distinguish them: a missing repo is a real error,
    // an empty one is just `None` (a first commit will register as progress).
    let inside = Command::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .current_dir(repo)
        .output()
        .await
        .context("running git rev-parse --is-inside-work-tree")?;

    if inside.status.success() && String::from_utf8_lossy(&inside.stdout).trim() == "true" {
        Ok(None)
    } else {
        anyhow::bail!(
            "not a git work tree at {} (init one and commit, or point --repo at your repo): {}",
            repo.display(),
            String::from_utf8_lossy(&inside.stderr).trim()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn git(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .await
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    // Regression: a repo with no commits has an unborn HEAD. `head` must return
    // None (not an error), so the supervisor can run a first phase whose commit
    // is the repo's first — exactly the case that crashed `run` before this fix.
    #[tokio::test]
    async fn head_is_none_until_first_commit() {
        let dir = std::env::temp_dir().join("junji-vcs-head-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        git(&dir, &["init", "-q"]).await;
        assert_eq!(
            head(&dir).await.unwrap(),
            None,
            "unborn HEAD should be None"
        );

        git(
            &dir,
            &[
                "-c",
                "user.email=t@example.com",
                "-c",
                "user.name=t",
                "commit",
                "--allow-empty",
                "-q",
                "-m",
                "init",
            ],
        )
        .await;
        assert!(
            head(&dir).await.unwrap().is_some_and(|s| s.len() >= 7),
            "after a commit HEAD should resolve to a sha"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
