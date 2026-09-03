//! Sync `git` subprocess helpers.

use anyhow::{bail, Context, Result};
use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::{Command, Output, Stdio};

pub fn git<I, S>(args: I, cwd: Option<&Path>) -> Result<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let out = git_output(args, cwd)?;
    if !out.status.success() {
        bail!("{}", stderr_trim(&out));
    }
    Ok(stdout_trim(&out))
}

pub fn git_ok<I, S>(args: I, cwd: Option<&Path>) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    git_output(args, cwd)
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn git_output<I, S>(args: I, cwd: Option<&Path>) -> Result<Output>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut cmd = Command::new("git");
    cmd.args(args).stdin(Stdio::null());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    cmd.output().context("running git")
}

fn with_git_dir<I, S>(git_dir: &Path, args: I) -> Vec<OsString>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut argv = vec![OsString::from("--git-dir"), git_dir.as_os_str().to_owned()];
    argv.extend(args.into_iter().map(|a| a.as_ref().to_owned()));
    argv
}

pub fn git_dir<I, S>(git_dir: &Path, args: I) -> Result<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    git(with_git_dir(git_dir, args), None)
}

pub fn git_dir_ok<I, S>(git_dir: &Path, args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    git_ok(with_git_dir(git_dir, args), None)
}

pub fn stdout_trim(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

pub fn stderr_trim(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).trim().to_string()
}
