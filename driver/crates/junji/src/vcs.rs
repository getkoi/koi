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

/// Paths under `repo` with uncommitted changes — modified, staged, or
/// untracked-but-not-ignored — from `git status --porcelain`, relative to the repo
/// root. Empty ⇒ the working tree is clean. Returns empty (not an error) if git
/// can't report, so a non-repo never blocks here; `head` already guards that case.
pub async fn dirty_paths(repo: &Path) -> Result<Vec<String>> {
    let out = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(repo)
        .output()
        .await
        .context("running git status --porcelain")?;
    if !out.status.success() {
        return Ok(Vec::new());
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    // Porcelain v1: two status chars + a space + the path.
    Ok(stdout
        .lines()
        .filter_map(|line| {
            let path = line.get(3..)?.trim();
            (!path.is_empty()).then(|| path.to_string())
        })
        .collect())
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

    // The contract check uses this to prove the deliverable was committed, not
    // just left in the working tree (the bug the live 3-act run surfaced).
    #[tokio::test]
    async fn dirty_paths_sees_untracked_then_clean_after_commit() {
        let dir = std::env::temp_dir().join("junji-vcs-dirty-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ident = ["-c", "user.email=t@example.com", "-c", "user.name=t"];

        git(&dir, &["init", "-q"]).await;
        git(
            &dir,
            &[&ident[..], &["commit", "--allow-empty", "-q", "-m", "init"]].concat(),
        )
        .await;
        assert!(
            dirty_paths(&dir).await.unwrap().is_empty(),
            "fresh repo is clean"
        );

        // An untracked deliverable shows up — exactly the uncommitted-work case.
        std::fs::write(dir.join("greeting.txt"), "hello, world\n").unwrap();
        let dirty = dirty_paths(&dir).await.unwrap();
        assert!(dirty.iter().any(|p| p == "greeting.txt"), "got {dirty:?}");

        // Committing it cleans the tree.
        git(&dir, &["add", "-A"]).await;
        git(&dir, &[&ident[..], &["commit", "-q", "-m", "add"]].concat()).await;
        assert!(
            dirty_paths(&dir).await.unwrap().is_empty(),
            "clean after commit"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
