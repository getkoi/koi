//! Remove merged, pushed, clean, stale worktrees.

use crate::cache;
use crate::home::Home;
use crate::list::{Inventory, WorktreeInfo};
use crate::prompt;
use crate::status::{self, StatusChip};
use crate::worktree::{self, RemoveOpts};
use anyhow::Result;
use std::path::PathBuf;
use std::time::Duration;

/// Worktrees older than this (last commit) may be cleaned.
pub const STALE_AFTER: Duration = Duration::from_secs(14 * 24 * 60 * 60);

#[derive(Debug, Clone)]
pub struct Candidate {
    pub repo: String,
    pub task: String,
    pub path: PathBuf,
    pub age_secs: u64,
}

pub fn eligible(inv: &Inventory) -> Result<Vec<Candidate>> {
    let mut out = Vec::new();
    for cache in &inv.caches {
        let def = cache::default_branch(&cache.path)?;
        for wt in &cache.worktrees {
            if wt.branch == def {
                continue;
            }
            if let Some(c) = candidate_from(&cache.path, wt)? {
                out.push(c);
            }
        }
    }
    Ok(out)
}

fn candidate_from(cache: &std::path::Path, wt: &WorktreeInfo) -> Result<Option<Candidate>> {
    if wt.status != StatusChip::Merged {
        return Ok(None);
    }
    if status::is_dirty(&wt.path) {
        return Ok(None);
    }
    let head = worktree::head_sha(&wt.path)?;
    if !status::is_pushed(cache, &head)? {
        return Ok(None);
    }
    if !status::is_merged(cache, &head)? {
        return Ok(None);
    }
    let commit_t = status::commit_time_secs(&wt.path)?;
    let now = worktree::now_secs();
    let age = now.saturating_sub(commit_t);
    if age < STALE_AFTER.as_secs() {
        return Ok(None);
    }
    Ok(Some(Candidate {
        repo: wt.repo.clone(),
        task: wt.task.clone(),
        path: wt.path.clone(),
        age_secs: age,
    }))
}

pub fn run(home: &Home, dry_run: bool, yes: bool) -> Result<()> {
    // Always fetch so merge/push checks are current.
    let inv = crate::list::collect(home, true)?;
    let victims = eligible(&inv)?;
    if victims.is_empty() {
        eprintln!("Nothing to clean.");
        return Ok(());
    }
    eprintln!("Eligible worktrees (merged, pushed, clean, ≥14 days):");
    for v in &victims {
        let days = v.age_secs / 86400;
        eprintln!("  {}/{}  {}  {days}d", v.repo, v.task, v.path.display());
    }
    if dry_run {
        return Ok(());
    }
    if !yes
        && !prompt::confirm(&format!(
            "Delete {} worktree(s) and local branch(es)? [y/N] ",
            victims.len()
        ))?
    {
        eprintln!("Aborted.");
        return Ok(());
    }
    for v in &victims {
        worktree::remove(home, &v.repo, &v.task, RemoveOpts::default())?;
        eprintln!("removed {}/{}", v.repo, v.task);
    }
    Ok(())
}
