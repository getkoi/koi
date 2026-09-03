//! Inventory of caches and worktrees (JSON + text).

use crate::cache;
use crate::home::Home;
use crate::size::{dir_size, format_bytes};
use crate::status::{self, StatusChip};
use crate::worktree::{self, ListedWorktree};
use anyhow::Result;
use serde::Serialize;
use std::io::Write;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize)]
pub struct Inventory {
    pub home: PathBuf,
    pub caches: Vec<CacheInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CacheInfo {
    pub name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub worktrees: Vec<WorktreeInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WorktreeInfo {
    pub repo: String,
    pub task: String,
    pub path: PathBuf,
    pub branch: String,
    pub size_bytes: u64,
    pub status: StatusChip,
    pub koi: bool,
    pub mtime_secs: u64,
}

impl From<ListedWorktree> for WorktreeInfo {
    fn from(wt: ListedWorktree) -> Self {
        WorktreeInfo {
            repo: wt.repo,
            task: wt.task,
            path: wt.path,
            branch: wt.branch,
            size_bytes: 0,
            status: StatusChip::Open,
            koi: false,
            mtime_secs: wt.mtime_secs,
        }
    }
}

pub fn collect(home: &Home, fetch: bool) -> Result<Inventory> {
    home.ensure()?;
    let mut caches = Vec::new();
    for name in cache::list_names(home)? {
        let path = home.cache_dir(&name);
        if fetch {
            cache::fetch(&path)?;
        }
        let listed = worktree::list_for_cache(home, &name)?;
        let mut worktrees = Vec::new();
        for wt in listed {
            let head = worktree::head_sha(&wt.path)?;
            let status = status::chip(&path, &wt.path, &head)?;
            let koi = status::has_koi(&wt.path);
            let size_bytes = dir_size(&wt.path);
            worktrees.push(WorktreeInfo {
                repo: wt.repo,
                task: wt.task,
                path: wt.path,
                branch: wt.branch,
                size_bytes,
                status,
                koi,
                mtime_secs: wt.mtime_secs,
            });
        }
        caches.push(CacheInfo {
            name,
            size_bytes: dir_size(&path),
            path,
            worktrees,
        });
    }
    Ok(Inventory {
        home: home.root().to_path_buf(),
        caches,
    })
}

impl Inventory {
    pub fn all_worktrees(&self) -> Vec<&WorktreeInfo> {
        self.caches
            .iter()
            .flat_map(|c| c.worktrees.iter())
            .collect()
    }

    pub fn worktrees_by_mtime(&self) -> Vec<&WorktreeInfo> {
        let mut w = self.all_worktrees();
        w.sort_by(|a, b| b.mtime_secs.cmp(&a.mtime_secs).then(a.task.cmp(&b.task)));
        w
    }

    pub fn write_json(&self, mut out: impl Write) -> Result<()> {
        serde_json::to_writer_pretty(&mut out, self)?;
        writeln!(out)?;
        Ok(())
    }

    pub fn write_text(&self, mut out: impl Write) -> Result<()> {
        if self.caches.is_empty() {
            writeln!(out, "(no caches — sj add <url>)")?;
            return Ok(());
        }
        for cache in &self.caches {
            writeln!(
                out,
                "{}  {}  {}",
                cache.name,
                format_bytes(cache.size_bytes),
                cache.path.display()
            )?;
            if cache.worktrees.is_empty() {
                writeln!(out, "  (no worktrees)")?;
                continue;
            }
            for wt in &cache.worktrees {
                let koi = if wt.koi { "  koi" } else { "" };
                writeln!(
                    out,
                    "  {}  {}  {}{}  {}",
                    wt.task,
                    format_bytes(wt.size_bytes),
                    wt.status.as_str(),
                    koi,
                    wt.path.display()
                )?;
            }
        }
        Ok(())
    }
}
