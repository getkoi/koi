//! Bare cache add / fetch / default branch.

use crate::git::{git, git_dir, git_dir_ok};
use crate::home::Home;
use crate::name::{inferred_name, normalize_cache_name, uses_gh_clone};
use anyhow::{bail, Context, Result};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

/// Names of bare caches under `repos/` (`koi` or `getkoi/koi`).
pub fn list_names(home: &Home) -> Result<Vec<String>> {
    let dir = home.repos_dir();
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    collect_git_dirs(&dir, Path::new(""), &mut names)?;
    names.sort();
    Ok(names)
}

fn collect_git_dirs(dir: &Path, rel: &Path, names: &mut Vec<String>) -> Result<()> {
    for entry in fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let fname = entry.file_name();
        let fname = fname.to_string_lossy();
        if let Some(stem) = fname.strip_suffix(".git") {
            let name = if rel.as_os_str().is_empty() {
                stem.to_string()
            } else {
                rel.join(stem).to_string_lossy().replace('\\', "/")
            };
            names.push(name);
            continue;
        }
        collect_git_dirs(&path, &rel.join(fname.as_ref()), names)?;
    }
    Ok(())
}

/// Resolve a CLI spec to a cache name already on disk (`owner/repo`, or unique basename).
pub fn resolve_name(home: &Home, spec: &str) -> Result<String> {
    let spec = normalize_cache_name(spec)?;
    let names = list_names(home)?;
    if names.iter().any(|n| n == &spec) {
        return Ok(spec);
    }
    // Old layout stored GitHub clones as the basename (`repos/koi.git`).
    if spec.contains('/') {
        if let Some(repo_part) = spec.rsplit('/').next() {
            if names.iter().any(|n| n == repo_part) {
                return Ok(repo_part.to_string());
            }
        }
    }
    if !spec.contains('/') {
        let mut matches = names
            .iter()
            .filter(|n| n.rsplit('/').next() == Some(spec.as_str()));
        match (matches.next(), matches.next()) {
            (Some(one), None) => return Ok(one.clone()),
            (None, _) => {}
            (Some(first), Some(second)) => {
                let mut listed = vec![first.as_str(), second.as_str()];
                listed.extend(matches.map(String::as_str));
                bail!(
                    "ambiguous cache '{spec}': {}. Use owner/repo.",
                    listed.join(", ")
                );
            }
        }
    }
    bail!("no cache named {spec} (sj add <url> first)")
}

/// `git clone --bare` into `repos/<name>.git`, then remote-tracking fetch config.
/// `owner/repo` with no local path uses `gh repo clone … -- --bare`.
pub fn add(home: &Home, source: &str, name: Option<&str>) -> Result<PathBuf> {
    home.ensure()?;
    let name = match name {
        Some(n) => normalize_cache_name(n)?,
        None => inferred_name(source)?,
    };
    let dest = home.cache_dir(&name);
    if dest.exists() {
        bail!("cache already exists at {}", dest.display());
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }
    if uses_gh_clone(source) {
        let nwo = normalize_cache_name(source)?;
        crate::gh::clone_bare(&nwo, &dest)?;
    } else {
        git(
            [
                OsString::from("clone"),
                OsString::from("--bare"),
                OsString::from(source.trim()),
                dest.as_os_str().to_owned(),
            ],
            None,
        )
        .with_context(|| format!("cloning {source} into {}", dest.display()))?;
    }
    configure_fetch(&dest)?;
    fetch(&dest)?;
    Ok(dest)
}

/// Point origin fetch at `refs/remotes/origin/*` so the cache tracks remotes, not a checkout.
pub fn configure_fetch(cache: &Path) -> Result<()> {
    git_dir(
        cache,
        [
            "config",
            "remote.origin.fetch",
            "+refs/heads/*:refs/remotes/origin/*",
        ],
    )?;
    Ok(())
}

pub fn fetch(cache: &Path) -> Result<()> {
    git_dir(cache, ["fetch", "--prune", "origin"]).context("git fetch origin")?;
    // origin/HEAD is missing on some fresh bare clones; default_branch falls back to main/master.
    let _ = git_dir(cache, ["remote", "set-head", "origin", "--auto"]);
    Ok(())
}

/// Default branch short name (`main`), from `origin/HEAD` after fetch.
pub fn default_branch(cache: &Path) -> Result<String> {
    if let Ok(sym) = git_dir(
        cache,
        ["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"],
    ) {
        if let Some(name) = sym.strip_prefix("refs/remotes/origin/") {
            return Ok(name.to_string());
        }
    }
    for candidate in ["main", "master"] {
        if git_dir_ok(
            cache,
            [
                "show-ref",
                "--verify",
                "--quiet",
                &format!("refs/remotes/origin/{candidate}"),
            ],
        ) {
            return Ok(candidate.to_string());
        }
        if git_dir_ok(
            cache,
            [
                "show-ref",
                "--verify",
                "--quiet",
                &format!("refs/heads/{candidate}"),
            ],
        ) {
            return Ok(candidate.to_string());
        }
    }
    bail!("could not determine default branch in {}", cache.display())
}

pub fn origin_head_ref(cache: &Path) -> Result<String> {
    let branch = default_branch(cache)?;
    if git_dir_ok(
        cache,
        [
            "show-ref",
            "--verify",
            "--quiet",
            &format!("refs/remotes/origin/{branch}"),
        ],
    ) {
        return Ok(format!("refs/remotes/origin/{branch}"));
    }
    Ok(format!("refs/heads/{branch}"))
}
