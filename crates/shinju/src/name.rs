//! Slug rules for cache names (`owner/repo`) and tasks.

use anyhow::{bail, Result};
use std::path::Path;

/// Task (and one cache-name segment): ASCII alphanumerics plus `.` `_` `-`.
pub fn validate_slug(s: &str, what: &str) -> Result<()> {
    if s.is_empty() {
        bail!("{what} is empty");
    }
    if s.contains('/') || s.contains('\\') || s.contains('\0') {
        bail!("{what} must not contain path separators");
    }
    if s.starts_with('.') || s.starts_with('-') {
        bail!("{what} must not start with '.' or '-'");
    }
    if !s
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        bail!("{what} must be alphanumeric plus . _ -");
    }
    Ok(())
}

/// Cache identity: a slug (`koi`) or GitHub-style `owner/repo` (`getkoi/koi`).
pub fn validate_cache_name(s: &str) -> Result<()> {
    let s = normalize_trim(s);
    if s.contains('\\') || s.contains('\0') {
        bail!("cache name must not contain '\\'");
    }
    let mut parts = s.split('/');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(one), None, None) => validate_slug(one, "cache name"),
        (Some(owner), Some(repo), None) => {
            validate_slug(owner, "owner")?;
            validate_slug(repo, "repo")?;
            Ok(())
        }
        _ => bail!("cache name must be a slug or owner/repo (like gh)"),
    }
}

/// Strip trailing slashes and an optional `.git` suffix.
pub fn normalize_cache_name(s: &str) -> Result<String> {
    let s = normalize_trim(s);
    validate_cache_name(&s)?;
    Ok(s)
}

fn normalize_trim(s: &str) -> String {
    let s = s.trim().trim_end_matches('/');
    s.strip_suffix(".git").unwrap_or(s).to_string()
}

pub fn is_owner_repo(s: &str) -> bool {
    validate_cache_name(s).is_ok() && normalize_trim(s).contains('/')
}

/// Infer `owner/repo` from a GitHub/Git URL, or a single slug from a local path.
pub fn inferred_name(source: &str) -> Result<String> {
    let raw = source.trim();
    if Path::new(raw).exists() {
        return basename_name(raw);
    }
    let s = normalize_trim(raw);
    if is_owner_repo(&s) {
        return Ok(s);
    }
    if let Some(path) = ssh_repo_path(&s) {
        return owner_repo_from_path(path);
    }
    if let Some(idx) = s.find("://") {
        let after_host = s[idx + 3..]
            .split_once('/')
            .map(|(_, path)| path)
            .unwrap_or("");
        return owner_repo_from_path(after_host);
    }
    basename_name(&s)
}

/// `owner/repo` with no local path is cloned with `gh`, not a hardcoded github.com URL.
pub fn uses_gh_clone(source: &str) -> bool {
    let raw = source.trim();
    if Path::new(raw).exists() {
        return false;
    }
    is_owner_repo(raw)
}

fn ssh_repo_path(s: &str) -> Option<&str> {
    // git@github.com:getkoi/koi
    let after_at = s.split_once('@')?.1;
    after_at.split_once(':').map(|(_, path)| path)
}

fn owner_repo_from_path(path: &str) -> Result<String> {
    let path = normalize_trim(path);
    let mut last = None;
    let mut second = None;
    for part in path.split('/').filter(|p| !p.is_empty()) {
        second = last;
        last = Some(part);
    }
    match (second, last) {
        (Some(owner), Some(repo)) => {
            validate_slug(owner, "owner")?;
            validate_slug(repo, "repo")?;
            Ok(format!("{owner}/{repo}"))
        }
        (None, Some(one)) => {
            validate_slug(one, "cache name")?;
            Ok(one.to_string())
        }
        _ => bail!("could not infer owner/repo from {path}"),
    }
}

fn basename_name(source: &str) -> Result<String> {
    let s = normalize_trim(source);
    let name = Path::new(&s)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(s.as_str());
    let name = name.strip_suffix(".git").unwrap_or(name);
    validate_slug(name, "cache name")?;
    Ok(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inferred_name_should_take_owner_repo_from_https_url() {
        assert_eq!(
            inferred_name("https://github.com/getkoi/koi.git").unwrap(),
            "getkoi/koi"
        );
    }

    #[test]
    fn inferred_name_should_take_owner_repo_from_ssh_url() {
        assert_eq!(
            inferred_name("git@github.com:getkoi/koi.git").unwrap(),
            "getkoi/koi"
        );
    }

    #[test]
    fn inferred_name_should_keep_owner_repo_shorthand() {
        assert_eq!(inferred_name("getkoi/koi").unwrap(), "getkoi/koi");
    }

    #[test]
    fn uses_gh_clone_should_be_true_for_owner_repo_shorthand() {
        assert!(uses_gh_clone("getkoi/koi"));
    }

    #[test]
    fn uses_gh_clone_should_be_false_for_https_url() {
        assert!(!uses_gh_clone("https://github.com/getkoi/koi.git"));
    }

    #[test]
    fn uses_gh_clone_should_be_false_for_ssh_url() {
        assert!(!uses_gh_clone("git@github.com:getkoi/koi.git"));
    }

    #[test]
    fn validate_slug_should_reject_path_separators() {
        assert!(validate_slug("foo/bar", "task").is_err());
    }

    #[test]
    fn validate_cache_name_should_allow_owner_repo() {
        assert!(validate_cache_name("getkoi/koi").is_ok());
    }

    #[test]
    fn validate_cache_name_should_reject_three_segments() {
        assert!(validate_cache_name("a/b/c").is_err());
    }
}
