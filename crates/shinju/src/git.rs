//! Thin wrappers around `git` and `gh` subprocesses.

use std::path::Path;
use std::process::Command;

use anyhow::{bail, Context, Result};

fn run(cmd: &mut Command) -> Result<String> {
    let output = cmd
        .output()
        .with_context(|| format!("failed to spawn {:?}", cmd.get_program()))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if !stderr.trim().is_empty() {
            stderr.trim()
        } else {
            stdout.trim()
        };
        bail!(
            "{} failed (exit {}): {detail}",
            cmd.get_program().to_string_lossy(),
            output.status.code().unwrap_or(-1)
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Fail if `git` or `gh` is missing from PATH.
pub fn require_tools() -> Result<()> {
    for tool in ["git", "gh"] {
        let status = Command::new(tool)
            .arg("--version")
            .output()
            .with_context(|| format!("`{tool}` not found on PATH"))?;
        if !status.status.success() {
            bail!("`{tool}` is not usable on PATH");
        }
    }
    Ok(())
}

pub fn rev_parse(cwd: &Path, arg: &str) -> Result<String> {
    run(Command::new("git")
        .current_dir(cwd)
        .args(["rev-parse", arg]))
}

pub fn fetch_origin_main(git_dir: &Path) -> Result<()> {
    run(Command::new("git")
        .current_dir(git_dir)
        .args(["fetch", "origin", "main"]))?;
    Ok(())
}

pub fn fetch_origin(git_dir: &Path) -> Result<()> {
    run(Command::new("git")
        .current_dir(git_dir)
        .args(["fetch", "origin"]))?;
    Ok(())
}

pub fn worktree_add(git_dir: &Path, branch: &str, path: &Path) -> Result<()> {
    run(Command::new("git").current_dir(git_dir).args([
        "worktree",
        "add",
        "-b",
        branch,
        &path.to_string_lossy(),
        "origin/main",
    ]))?;
    Ok(())
}

pub fn config_set(git_dir: &Path, key: &str, value: &str) -> Result<()> {
    run(Command::new("git")
        .current_dir(git_dir)
        .args(["config", key, value]))?;
    Ok(())
}

/// `gh repo clone <repo> <dest> -- --bare`
pub fn gh_clone_bare(repo: &str, dest: &Path) -> Result<()> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("create parent {}", parent.display()))?;
    }
    run(Command::new("gh").args([
        "repo",
        "clone",
        repo,
        &dest.to_string_lossy(),
        "--",
        "--bare",
    ]))?;
    Ok(())
}
