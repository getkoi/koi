//! Resolve the work tree for a PR branch, parse `origin`, and run preflight.

use crate::persist::{self, LockHeld, WatchLock};
use anyhow::{anyhow, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// GitHub host / owner / repo from `origin` (not the machine hostname).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remote {
    pub host: String,
    pub owner: String,
    pub repo: String,
}

/// Preflight stop we cannot recover: dirty in-place tree, foreign worktree, lock held,
/// missing origin, missing branch, or a dest path that is not our worktree.
#[derive(Debug)]
pub struct Halted {
    pub reason: String,
}

impl std::fmt::Display for Halted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.reason)
    }
}

impl std::error::Error for Halted {}

fn halted(reason: impl Into<String>) -> anyhow::Error {
    anyhow!(Halted {
        reason: reason.into(),
    })
}

/// How to obtain a work tree for the target branch. Never switches the invoking checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolve {
    InPlace,
    Add,
    Foreign { path: PathBuf },
}

/// Successful preflight: work path, held lock, and parsed `origin`.
#[derive(Debug)]
pub struct Prepared {
    pub path: PathBuf,
    pub lock: WatchLock,
    pub remote: Remote,
}

/// `{HOME}/.koi/komori/worktrees`. Callers and tests pass an explicit root instead of this.
pub fn default_worktrees_root() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").ok_or_else(|| halted("HOME is unset"))?;
    Ok(PathBuf::from(home)
        .join(".koi")
        .join("komori")
        .join("worktrees"))
}

/// `{worktrees_root}/{repo}-komori-worktree`
pub fn dedicated_worktree_dest(worktrees_root: &Path, repo: &str) -> PathBuf {
    worktrees_root.join(format!("{repo}-komori-worktree"))
}

/// Parse `https://{host}/{owner}/{repo}[.git]`, `git@{host}:{owner}/{repo}[.git]`,
/// or `ssh://git@{host}/{owner}/{repo}[.git]`. `{host}` is the GitHub hostname.
pub fn parse_origin_url(url: &str) -> Result<Remote> {
    let url = url.trim().trim_end_matches('/');
    if let Some(rest) = url.strip_prefix("https://") {
        parse_host_slash(rest)
    } else if let Some(rest) = url.strip_prefix("ssh://git@") {
        parse_host_slash(rest)
    } else if let Some(rest) = url.strip_prefix("git@") {
        parse_host_colon(rest)
    } else {
        Err(halted(format!("unparseable origin URL: {url}")))
    }
}

fn parse_host_slash(rest: &str) -> Result<Remote> {
    let rest = rest.trim_end_matches('/');
    let (host, path) = rest
        .split_once('/')
        .ok_or_else(|| halted(format!("unparseable origin URL: {rest}")))?;
    if host.is_empty() {
        return Err(halted(format!("unparseable origin URL: {rest}")));
    }
    let (owner, repo) = split_owner_repo(path)?;
    Ok(Remote {
        host: host.to_string(),
        owner,
        repo,
    })
}

fn parse_host_colon(rest: &str) -> Result<Remote> {
    let (host, path) = rest
        .split_once(':')
        .ok_or_else(|| halted(format!("unparseable origin URL: {rest}")))?;
    if host.is_empty() {
        return Err(halted(format!("unparseable origin URL: {rest}")));
    }
    let (owner, repo) = split_owner_repo(path)?;
    Ok(Remote {
        host: host.to_string(),
        owner,
        repo,
    })
}

fn split_owner_repo(path: &str) -> Result<(String, String)> {
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let mut parts = path.split('/');
    let owner = parts.next().unwrap_or("");
    let repo = parts.next().unwrap_or("");
    if owner.is_empty() || repo.is_empty() || parts.next().is_some() {
        return Err(halted(format!("unparseable origin path: {path}")));
    }
    Ok((owner.to_string(), repo.to_string()))
}

/// `git remote get-url origin` from the invoking checkout.
pub fn origin_remote(invoking: &Path) -> Result<String> {
    let out = git_output(invoking, &["remote", "get-url", "origin"])?;
    if !out.status.success() {
        return Err(halted(format!(
            "missing origin: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    let url = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if url.is_empty() {
        return Err(halted("missing origin: empty URL"));
    }
    Ok(url)
}

/// Current branch name, or `None` when detached (`HEAD`).
pub fn current_branch(invoking: &Path) -> Result<Option<String>> {
    let name = git_stdout(invoking, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    if name == "HEAD" {
        Ok(None)
    } else {
        Ok(Some(name))
    }
}

/// Paths with uncommitted changes from `git status --porcelain` (two status chars + space).
pub fn dirty_paths(repo: &Path) -> Result<Vec<String>> {
    let out = git_output(repo, &["status", "--porcelain"])?;
    if !out.status.success() {
        anyhow::bail!(
            "git status --porcelain failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    Ok(stdout
        .lines()
        .filter_map(|line| {
            let path = line.get(3..)?.trim();
            (!path.is_empty()).then(|| path.to_string())
        })
        .collect())
}

struct WorktreeEntry {
    path: PathBuf,
    branch: Option<String>,
}

fn worktree_list(invoking: &Path) -> Result<Vec<WorktreeEntry>> {
    let stdout = git_stdout(invoking, &["worktree", "list", "--porcelain"])?;
    Ok(parse_worktree_porcelain(&stdout))
}

fn parse_worktree_porcelain(stdout: &str) -> Vec<WorktreeEntry> {
    let mut entries = Vec::new();
    let mut path: Option<PathBuf> = None;
    let mut branch: Option<String> = None;

    let mut flush = |path: &mut Option<PathBuf>, branch: &mut Option<String>| {
        if let Some(p) = path.take() {
            entries.push(WorktreeEntry {
                path: p,
                branch: branch.take(),
            });
        }
    };

    for line in stdout.lines() {
        if line.is_empty() {
            flush(&mut path, &mut branch);
            continue;
        }
        if let Some(p) = line.strip_prefix("worktree ") {
            flush(&mut path, &mut branch);
            path = Some(PathBuf::from(p));
            branch = None;
        } else if line == "detached" || line == "bare" {
            branch = None;
        } else if let Some(r) = line.strip_prefix("branch ") {
            branch = Some(r.strip_prefix("refs/heads/").unwrap_or(r).to_string());
        }
    }
    flush(&mut path, &mut branch);
    entries
}

fn same_path(a: &Path, b: &Path) -> bool {
    if let (Ok(ca), Ok(cb)) = (a.canonicalize(), b.canonicalize()) {
        return ca == cb;
    }
    a == b
}

/// In-place when the invoking checkout already has `branch`; foreign if another worktree
/// holds it; otherwise the branch is free to add.
pub fn resolve(invoking: &Path, branch: &str) -> Result<Resolve> {
    if current_branch(invoking)?.as_deref() == Some(branch) {
        return Ok(Resolve::InPlace);
    }
    for entry in worktree_list(invoking)? {
        if entry.branch.as_deref() == Some(branch) && !same_path(&entry.path, invoking) {
            return Ok(Resolve::Foreign { path: entry.path });
        }
    }
    Ok(Resolve::Add)
}

fn ref_exists(cwd: &Path, git_ref: &str) -> Result<bool> {
    let out = Command::new("git")
        .args(["rev-parse", "--verify", "--quiet", git_ref])
        .current_dir(cwd)
        .output()
        .with_context(|| format!("running git rev-parse --verify {git_ref}"))?;
    Ok(out.status.success())
}

fn worktree_on_branch(invoking: &Path, dest: &Path, branch: &str) -> Result<Option<PathBuf>> {
    if !dest.exists() {
        return Ok(None);
    }
    for entry in worktree_list(invoking)? {
        if same_path(&entry.path, dest) && entry.branch.as_deref() == Some(branch) {
            return Ok(Some(entry.path));
        }
    }
    Ok(None)
}

/// Add (or reuse) a dedicated worktree at `dest` for `branch`. Does not move the invoking checkout.
pub fn add_worktree(invoking: &Path, dest: &Path, branch: &str) -> Result<PathBuf> {
    if let Some(existing) = worktree_on_branch(invoking, dest, branch)? {
        return Ok(existing);
    }
    if dest.exists() {
        return Err(halted(format!(
            "worktree dest {} exists and is not a checkout of {branch}",
            dest.display()
        )));
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }

    let local = format!("refs/heads/{branch}");
    let remote = format!("refs/remotes/origin/{branch}");
    let mut cmd = Command::new("git");
    cmd.arg("worktree").arg("add");
    if ref_exists(invoking, &local)? {
        cmd.arg(dest).arg(branch);
    } else if ref_exists(invoking, &remote)? {
        cmd.arg("--track")
            .arg("-b")
            .arg(branch)
            .arg(dest)
            .arg(format!("origin/{branch}"));
    } else {
        return Err(halted(format!(
            "no such branch {branch} (no local ref and no origin/{branch})"
        )));
    }
    let out = cmd
        .current_dir(invoking)
        .output()
        .context("running git worktree add")?;
    if !out.status.success() {
        anyhow::bail!(
            "git worktree add failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(dest.to_path_buf())
}

/// Parse origin, acquire the watch lock, resolve the work tree, add one if needed.
/// `is_draft` does not halt; draft PRs are allowed.
pub fn preflight(
    invoking: &Path,
    branch: &str,
    pr: u32,
    worktrees_root: &Path,
    is_draft: bool,
) -> Result<Prepared> {
    let _ = is_draft;
    let remote = parse_origin_url(&origin_remote(invoking)?)?;
    let common = persist::git_common_dir(invoking)?;
    let json_path = persist::watch_path(&common, &remote.host, &remote.owner, &remote.repo, pr);
    let lock = match persist::acquire(&json_path) {
        Ok(lock) => lock,
        Err(err) => {
            if let Some(held) = err.downcast_ref::<LockHeld>() {
                return Err(halted(format!("lock held at {}", held.path.display())));
            }
            return Err(err);
        }
    };

    let dest = dedicated_worktree_dest(worktrees_root, &remote.repo);
    let path = match resolve(invoking, branch)? {
        Resolve::InPlace => {
            if !dirty_paths(invoking)?.is_empty() {
                return Err(halted("dirty tree we did not make"));
            }
            invoking.to_path_buf()
        }
        Resolve::Foreign { path } => {
            if same_path(&path, &dest) {
                dest
            } else {
                return Err(halted(format!(
                    "branch {branch} is checked out in another worktree: {}",
                    path.display()
                )));
            }
        }
        Resolve::Add => add_worktree(invoking, &dest, branch)?,
    };

    Ok(Prepared { path, lock, remote })
}

fn git_output(cwd: &Path, args: &[&str]) -> Result<std::process::Output> {
    Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .with_context(|| format!("running git {}", args.join(" ")))
}

fn git_stdout(cwd: &Path, args: &[&str]) -> Result<String> {
    let out = git_output(cwd, args)?;
    if !out.status.success() {
        anyhow::bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    const BRANCH: &str = "feat/pr";
    const PR: u32 = 51;

    fn git(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .args([
                "-c",
                "user.email=t@example.com",
                "-c",
                "user.name=t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn git_init(dir: &Path) {
        let out = Command::new("git")
            .args(["-c", "init.defaultBranch=main", "init"])
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git init: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn abbrev(dir: &Path) -> String {
        git_stdout(dir, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap()
    }

    struct Fixture {
        repo: tempfile::TempDir,
        worktrees: tempfile::TempDir,
    }

    impl Fixture {
        fn new() -> Self {
            let repo = tempfile::tempdir().unwrap();
            git_init(repo.path());
            git(repo.path(), &["commit", "--allow-empty", "-m", "init"]);
            git(
                repo.path(),
                &[
                    "remote",
                    "add",
                    "origin",
                    "https://github.com/getkoi/koi.git",
                ],
            );
            git(repo.path(), &["branch", BRANCH]);
            Self {
                repo,
                worktrees: tempfile::tempdir().unwrap(),
            }
        }

        fn path(&self) -> &Path {
            self.repo.path()
        }

        fn worktrees_root(&self) -> &Path {
            self.worktrees.path()
        }

        fn dest(&self) -> PathBuf {
            dedicated_worktree_dest(self.worktrees_root(), "koi")
        }

        fn checkout(&self, branch: &str) {
            git(self.path(), &["checkout", "-q", branch]);
        }
    }

    fn assert_halted(err: anyhow::Error) -> Halted {
        match err.downcast::<Halted>() {
            Ok(h) => h,
            Err(other) => panic!("expected Halted, got {other}"),
        }
    }

    #[test]
    fn parse_https_and_ssh_origin_urls() {
        let cases = [
            (
                "https://github.com/getkoi/koi.git",
                "github.com",
                "getkoi",
                "koi",
            ),
            (
                "https://github.com/getkoi/koi",
                "github.com",
                "getkoi",
                "koi",
            ),
            (
                "git@github.com:getkoi/koi.git",
                "github.com",
                "getkoi",
                "koi",
            ),
            (
                "ssh://git@github.com/getkoi/koi.git",
                "github.com",
                "getkoi",
                "koi",
            ),
            (
                "https://ghe.example.com/acme/widgets.git",
                "ghe.example.com",
                "acme",
                "widgets",
            ),
            (
                "git@ghe.example.com:acme/widgets.git",
                "ghe.example.com",
                "acme",
                "widgets",
            ),
        ];
        for (url, host, owner, repo) in cases {
            let remote = parse_origin_url(url).unwrap();
            assert_eq!(remote.host, host, "{url}");
            assert_eq!(remote.owner, owner, "{url}");
            assert_eq!(remote.repo, repo, "{url}");
        }
    }

    #[test]
    fn parse_rejects_unparseable_url() {
        let err = parse_origin_url("not-a-url").unwrap_err();
        assert_halted(err);
    }

    #[test]
    fn in_place_uses_invoking_and_does_not_create_dest() {
        let fx = Fixture::new();
        fx.checkout(BRANCH);
        let prepared = preflight(fx.path(), BRANCH, PR, fx.worktrees_root(), false).unwrap();
        assert_eq!(
            prepared.path.canonicalize().unwrap(),
            fx.path().canonicalize().unwrap()
        );
        assert_eq!(prepared.remote.host, "github.com");
        assert_eq!(prepared.remote.owner, "getkoi");
        assert_eq!(prepared.remote.repo, "koi");
        assert!(!fx.dest().exists());
        drop(prepared);
    }

    #[test]
    fn add_creates_dedicated_worktree_and_leaves_invoking_head() {
        let fx = Fixture::new();
        assert_eq!(abbrev(fx.path()), "main");
        let prepared = preflight(fx.path(), BRANCH, PR, fx.worktrees_root(), false).unwrap();
        let dest = fx.dest();
        assert!(
            prepared.path.starts_with(fx.worktrees_root()),
            "{}",
            prepared.path.display()
        );
        assert_eq!(
            prepared.path.canonicalize().unwrap(),
            dest.canonicalize().unwrap()
        );
        assert_eq!(abbrev(&prepared.path), BRANCH);
        assert_eq!(abbrev(fx.path()), "main");
        drop(prepared);
    }

    #[test]
    fn add_ignores_invoking_dirt() {
        let fx = Fixture::new();
        std::fs::write(fx.path().join("dirt.txt"), "x\n").unwrap();
        let prepared = preflight(fx.path(), BRANCH, PR, fx.worktrees_root(), false).unwrap();
        assert_eq!(abbrev(&prepared.path), BRANCH);
        assert_eq!(abbrev(fx.path()), "main");
        assert!(!dirty_paths(fx.path()).unwrap().is_empty());
        drop(prepared);
    }

    #[test]
    fn foreign_worktree_halts_and_names_the_path() {
        let fx = Fixture::new();
        let extra = tempfile::tempdir().unwrap();
        let foreign = extra.path().join("other");
        git(
            fx.path(),
            &["worktree", "add", foreign.to_str().unwrap(), BRANCH],
        );
        let err = preflight(fx.path(), BRANCH, PR, fx.worktrees_root(), false).unwrap_err();
        let halted = assert_halted(err);
        let listed = worktree_list(fx.path()).unwrap();
        let foreign_entry = listed
            .iter()
            .find(|e| e.branch.as_deref() == Some(BRANCH) && !same_path(&e.path, fx.path()))
            .unwrap();
        assert!(
            halted
                .reason
                .contains(&foreign_entry.path.display().to_string()),
            "{}",
            halted.reason
        );
        assert!(!fx.dest().exists());
    }

    #[test]
    fn lock_held_then_acquire_after_release() {
        let fx = Fixture::new();
        fx.checkout(BRANCH);
        let first = preflight(fx.path(), BRANCH, PR, fx.worktrees_root(), false).unwrap();
        let err = preflight(fx.path(), BRANCH, PR, fx.worktrees_root(), false).unwrap_err();
        let halted = assert_halted(err);
        assert!(halted.reason.contains("lock held"), "{}", halted.reason);
        drop(first);
        let second = persist::acquire(&persist::watch_path(
            &persist::git_common_dir(fx.path()).unwrap(),
            "github.com",
            "getkoi",
            "koi",
            PR,
        ))
        .unwrap();
        drop(second);
        let third = preflight(fx.path(), BRANCH, PR, fx.worktrees_root(), false).unwrap();
        drop(third);
    }

    #[test]
    fn draft_does_not_halt() {
        let fx = Fixture::new();
        fx.checkout(BRANCH);
        let prepared = preflight(fx.path(), BRANCH, PR, fx.worktrees_root(), true).unwrap();
        assert_eq!(
            prepared.path.canonicalize().unwrap(),
            fx.path().canonicalize().unwrap()
        );
        drop(prepared);
    }

    #[test]
    fn in_place_dirty_is_halted() {
        let fx = Fixture::new();
        fx.checkout(BRANCH);
        std::fs::write(fx.path().join("dirt.txt"), "x\n").unwrap();
        let err = preflight(fx.path(), BRANCH, PR, fx.worktrees_root(), false).unwrap_err();
        assert_halted(err);
        assert!(!fx.dest().exists());
    }

    #[test]
    fn missing_origin_is_halted() {
        let repo = tempfile::tempdir().unwrap();
        let worktrees = tempfile::tempdir().unwrap();
        git_init(repo.path());
        git(repo.path(), &["commit", "--allow-empty", "-m", "init"]);
        git(repo.path(), &["branch", BRANCH]);
        git(repo.path(), &["checkout", "-q", BRANCH]);
        let err = preflight(repo.path(), BRANCH, PR, worktrees.path(), false).unwrap_err();
        assert_halted(err);
    }

    #[test]
    fn default_worktrees_root_joins_home() {
        let home = std::env::var_os("HOME").expect("HOME");
        let root = default_worktrees_root().unwrap();
        assert_eq!(
            root,
            PathBuf::from(home)
                .join(".koi")
                .join("komori")
                .join("worktrees")
        );
    }
}
