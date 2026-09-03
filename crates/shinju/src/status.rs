//! Worktree status chips: dirty / unpushed / merged / open.

use crate::cache;
use crate::git::{git, git_dir, git_ok};
use anyhow::Result;
use serde::Serialize;
use std::path::Path;

/// Reported Git state for a worktree (priority: dirty, unpushed, merged, open).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StatusChip {
    Dirty,
    Unpushed,
    Merged,
    Open,
}

impl StatusChip {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dirty => "dirty",
            Self::Unpushed => "unpushed",
            Self::Merged => "merged",
            Self::Open => "open",
        }
    }
}

pub fn chip(cache: &Path, worktree: &Path, head: &str) -> Result<StatusChip> {
    if is_dirty(worktree) {
        return Ok(StatusChip::Dirty);
    }
    if !is_pushed(cache, head)? {
        return Ok(StatusChip::Unpushed);
    }
    if is_merged(cache, head)? {
        return Ok(StatusChip::Merged);
    }
    Ok(StatusChip::Open)
}

pub fn is_dirty(worktree: &Path) -> bool {
    git(["status", "--porcelain"], Some(worktree))
        .map(|s| !s.is_empty())
        .unwrap_or(true)
}

pub fn is_merged(cache: &Path, head: &str) -> Result<bool> {
    let target = cache::origin_head_ref(cache)?;
    Ok(git_dir_is_ancestor(cache, head, &target))
}

pub fn is_pushed(cache: &Path, head: &str) -> Result<bool> {
    let refs = git_dir(
        cache,
        [
            "for-each-ref",
            "--format=%(refname)",
            &format!("--contains={head}"),
            "refs/remotes/origin",
        ],
    )?;
    if !refs.is_empty() {
        return Ok(true);
    }
    // Bare clone may still only have refs/heads/* if fetch never rewrote remotes.
    let heads = git_dir(
        cache,
        [
            "for-each-ref",
            "--format=%(refname)",
            &format!("--contains={head}"),
            "refs/heads",
        ],
    )?;
    Ok(!heads.is_empty() && is_merged(cache, head).unwrap_or(false))
}

fn git_dir_is_ancestor(cache: &Path, maybe_ancestor: &str, tip: &str) -> bool {
    git_ok(
        [
            "--git-dir",
            &cache.display().to_string(),
            "merge-base",
            "--is-ancestor",
            maybe_ancestor,
            tip,
        ],
        None,
    )
}

pub fn commit_time_secs(worktree: &Path) -> Result<u64> {
    let s = git(["log", "-1", "--format=%ct"], Some(worktree))?;
    s.parse()
        .map_err(|_| anyhow::anyhow!("invalid commit timestamp"))
}

pub fn has_koi(worktree: &Path) -> bool {
    worktree.join(".koi").is_dir()
}

pub fn has_koi_run(worktree: &Path) -> bool {
    worktree.join(".koi").join("run").is_dir()
}
