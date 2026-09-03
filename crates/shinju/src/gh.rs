//! `gh` for GitHub `owner/repo` clones only.

use anyhow::{bail, Context, Result};
use std::path::Path;
use std::process::{Command, Stdio};

pub fn bin() -> String {
    std::env::var("SHINJU_GH").unwrap_or_else(|_| "gh".to_string())
}

/// `gh repo clone <nwo> <dest> -- --bare`
pub fn clone_argv<'a>(nwo: &'a str, dest: &'a str) -> Vec<&'a str> {
    vec!["repo", "clone", nwo, dest, "--", "--bare"]
}

pub fn clone_bare(nwo: &str, dest: &Path) -> Result<()> {
    let bin = bin();
    let dest_s = dest.to_string_lossy();
    let args = clone_argv(nwo, dest_s.as_ref());
    let out = Command::new(&bin)
        .args(&args)
        .stdin(Stdio::null())
        .output()
        .with_context(|| {
            format!(
                "{bin} not found on PATH — install GitHub CLI (`brew install gh`) and run `gh auth login`"
            )
        })?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        bail!(
            "{bin} repo clone {nwo} failed: {}{}",
            err.trim(),
            stdout.trim()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clone_argv_should_pass_bare_to_git() {
        assert_eq!(
            clone_argv("getkoi/koi", "/tmp/koi.git"),
            [
                "repo",
                "clone",
                "getkoi/koi",
                "/tmp/koi.git",
                "--",
                "--bare"
            ]
        );
    }
}
