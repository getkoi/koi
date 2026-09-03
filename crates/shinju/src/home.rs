//! Shinju home (`~/shinju` or `SHINJU_HOME`).

use anyhow::{Context, Result};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// On-disk root shinju owns. Not a Git repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Home {
    root: PathBuf,
}

impl Home {
    /// Construct a home at `root` without reading the environment.
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// `$SHINJU_HOME` if set, otherwise `$HOME/shinju`.
    pub fn resolve() -> Result<Self> {
        if let Some(p) = env::var_os("SHINJU_HOME") {
            return Ok(Self::new(PathBuf::from(p)));
        }
        let home = env::var_os("HOME").context("HOME is unset; set SHINJU_HOME")?;
        Ok(Self::new(PathBuf::from(home).join("shinju")))
    }

    /// Create `repos/` and `trees/` if they are missing.
    pub fn ensure(&self) -> Result<()> {
        fs::create_dir_all(self.repos_dir())
            .with_context(|| format!("creating {}", self.repos_dir().display()))?;
        fs::create_dir_all(self.trees_dir())
            .with_context(|| format!("creating {}", self.trees_dir().display()))?;
        Ok(())
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn repos_dir(&self) -> PathBuf {
        self.root.join("repos")
    }

    pub fn trees_dir(&self) -> PathBuf {
        self.root.join("trees")
    }

    pub fn cache_dir(&self, name: &str) -> PathBuf {
        self.repos_dir().join(format!("{name}.git"))
    }

    pub fn worktree_dir(&self, name: &str, task: &str) -> PathBuf {
        self.trees_dir().join(name).join(task)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ensure_should_create_repos_and_trees() {
        let tmp = tempfile::tempdir().unwrap();
        let home = Home::new(tmp.path().join("shinju"));
        home.ensure().unwrap();
        assert!(home.repos_dir().is_dir());
        assert!(home.trees_dir().is_dir());
    }

    #[test]
    fn cache_dir_should_use_git_suffix() {
        let home = Home::new(PathBuf::from("/tmp/sj"));
        assert_eq!(home.cache_dir("koi"), Path::new("/tmp/sj/repos/koi.git"));
    }

    #[test]
    fn cache_dir_should_nest_owner_repo() {
        let home = Home::new(PathBuf::from("/tmp/sj"));
        assert_eq!(
            home.cache_dir("getkoi/koi"),
            Path::new("/tmp/sj/repos/getkoi/koi.git")
        );
    }

    #[test]
    fn worktree_dir_should_nest_owner_repo_and_task() {
        let home = Home::new(PathBuf::from("/tmp/sj"));
        assert_eq!(
            home.worktree_dir("getkoi/koi", "prd"),
            Path::new("/tmp/sj/trees/getkoi/koi/prd")
        );
    }
}
