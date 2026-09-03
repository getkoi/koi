//! Linked worktrees under `trees/<cache>/<task>/`.

use crate::cache;
use crate::git::{git, git_dir, git_dir_ok, git_ok};
use crate::home::Home;
use crate::name::validate_slug;
use anyhow::{bail, Context, Result};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Create a worktree: fetch, then `git worktree add` at `trees/<repo>/<task>/`.
pub fn create(home: &Home, repo: &str, task: &str) -> Result<PathBuf> {
    validate_slug(task, "task")?;
    home.ensure()?;
    let repo = cache::resolve_name(home, repo)?;
    let cache_path = home.cache_dir(&repo);
    let dest = home.worktree_dir(&repo, task);
    if dest.exists() {
        bail!("worktree already exists at {}", dest.display());
    }
    cache::fetch(&cache_path)?;
    if branch_has_worktree(&cache_path, task)? {
        bail!("branch {task} is already used by another worktree");
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }
    let start = start_point(&cache_path, task)?;
    if git_dir_ok(
        &cache_path,
        [
            "show-ref",
            "--verify",
            "--quiet",
            &format!("refs/heads/{task}"),
        ],
    ) {
        git_dir(
            &cache_path,
            [
                OsString::from("worktree"),
                OsString::from("add"),
                dest.as_os_str().to_owned(),
                OsString::from(task),
            ],
        )
        .with_context(|| format!("git worktree add {}", dest.display()))?;
    } else {
        git_dir(
            &cache_path,
            [
                OsString::from("worktree"),
                OsString::from("add"),
                OsString::from("-b"),
                OsString::from(task),
                dest.as_os_str().to_owned(),
                OsString::from(start),
            ],
        )
        .with_context(|| format!("git worktree add -b {task}"))?;
    }
    Ok(dest)
}

fn start_point(cache: &Path, task: &str) -> Result<String> {
    let remote_task = format!("refs/remotes/origin/{task}");
    if git_dir_ok(cache, ["show-ref", "--verify", "--quiet", &remote_task]) {
        return Ok(format!("origin/{task}"));
    }
    let def = cache::default_branch(cache)?;
    if git_dir_ok(
        cache,
        [
            "show-ref",
            "--verify",
            "--quiet",
            &format!("refs/remotes/origin/{def}"),
        ],
    ) {
        return Ok(format!("origin/{def}"));
    }
    Ok(def)
}

fn branch_has_worktree(cache: &Path, task: &str) -> Result<bool> {
    Ok(git_worktrees(cache)?
        .iter()
        .any(|wt| wt.branch.as_deref() == Some(task)))
}

#[derive(Debug)]
struct GitWorktree {
    path: PathBuf,
    branch: Option<String>,
}

fn git_worktrees(cache: &Path) -> Result<Vec<GitWorktree>> {
    let raw = git_dir(cache, ["worktree", "list", "--porcelain"])?;
    let mut out = Vec::new();
    let mut path: Option<PathBuf> = None;
    let mut branch: Option<String> = None;
    let mut bare = false;
    let flush = |path: &mut Option<PathBuf>,
                 branch: &mut Option<String>,
                 bare: &mut bool,
                 out: &mut Vec<GitWorktree>| {
        if let Some(p) = path.take() {
            if !*bare {
                out.push(GitWorktree {
                    path: p,
                    branch: branch.take(),
                });
            }
        }
        *branch = None;
        *bare = false;
    };
    for line in raw.lines() {
        if line.is_empty() {
            flush(&mut path, &mut branch, &mut bare, &mut out);
            continue;
        }
        if let Some(p) = line.strip_prefix("worktree ") {
            flush(&mut path, &mut branch, &mut bare, &mut out);
            path = Some(PathBuf::from(p));
        } else if line == "bare" {
            bare = true;
        } else if let Some(b) = line.strip_prefix("branch ") {
            branch = b.strip_prefix("refs/heads/").map(str::to_string);
        }
    }
    flush(&mut path, &mut branch, &mut bare, &mut out);
    Ok(out)
}

/// Worktrees shinju owns for one cache (directories under `trees/<name>/`).
pub fn list_for_cache(home: &Home, repo: &str) -> Result<Vec<ListedWorktree>> {
    let trees = home.trees_dir().join(repo);
    let cache_path = home.cache_dir(repo);
    let mut by_path = std::collections::HashMap::new();
    if cache_path.is_dir() {
        for wt in git_worktrees(&cache_path)? {
            let key = fs::canonicalize(&wt.path).unwrap_or(wt.path);
            by_path.insert(key, wt.branch);
        }
    }
    let mut listed = Vec::new();
    if trees.is_dir() {
        for entry in fs::read_dir(&trees)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let task = entry.file_name().to_string_lossy().into_owned();
            if !git_ok(["rev-parse", "--is-inside-work-tree"], Some(&path)) {
                continue;
            }
            let key = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            let branch = by_path
                .remove(&key)
                .flatten()
                .unwrap_or_else(|| task.clone());
            listed.push(ListedWorktree {
                repo: repo.to_string(),
                task,
                path,
                branch,
                mtime_secs: mtime_secs(&key),
            });
        }
    }
    listed.sort_by(|a, b| a.task.cmp(&b.task));
    Ok(listed)
}

#[derive(Debug, Clone)]
pub struct ListedWorktree {
    pub repo: String,
    pub task: String,
    pub path: PathBuf,
    pub branch: String,
    pub mtime_secs: u64,
}

fn mtime_secs(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// How `git worktree remove` / `git branch -d` behave.
#[derive(Clone, Copy, Debug, Default)]
pub struct RemoveOpts {
    /// `git worktree remove --force` (dirty trees).
    pub force_worktree: bool,
    /// `git branch -D` instead of `-d` (unmerged local branch).
    pub force_branch: bool,
}

/// `git worktree remove` then delete the local branch. Never touches remotes.
pub fn remove(home: &Home, repo: &str, task: &str, opts: RemoveOpts) -> Result<()> {
    let cache_path = home.cache_dir(repo);
    let dest = home.worktree_dir(repo, task);
    let mut args = vec![OsString::from("worktree"), OsString::from("remove")];
    if opts.force_worktree {
        args.push(OsString::from("--force"));
    }
    args.push(dest.as_os_str().to_owned());
    git_dir(&cache_path, args)
        .with_context(|| format!("git worktree remove {}", dest.display()))?;
    let branch_flag = if opts.force_branch { "-D" } else { "-d" };
    if let Err(e) = git_dir(&cache_path, ["branch", branch_flag, task]) {
        eprintln!("warning: local branch {task} not deleted: {e:#}");
    }
    Ok(())
}

pub fn require(home: &Home, repo: &str, task: &str) -> Result<PathBuf> {
    validate_slug(task, "task")?;
    let repo = cache::resolve_name(home, repo)?;
    let dest = home.worktree_dir(&repo, task);
    if !dest.is_dir() {
        bail!("no worktree at {}", dest.display());
    }
    Ok(dest)
}

pub fn head_sha(worktree: &Path) -> Result<String> {
    git(["rev-parse", "HEAD"], Some(worktree))
}
