//! Attach a per-worktree koi run via the `koi` binary.

use crate::home::Home;
use crate::status;
use crate::worktree;
use anyhow::{bail, Context, Result};
use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KoiNeeded {
    None,
    InitOnly,
    SetupThenInit,
}

pub fn needed(worktree: &Path) -> KoiNeeded {
    if !status::has_koi(worktree) {
        KoiNeeded::SetupThenInit
    } else if !status::has_koi_run(worktree) {
        KoiNeeded::InitOnly
    } else {
        KoiNeeded::None
    }
}

/// Shell out to `koi setup --yes` / `koi init --yes` as required.
pub fn attach(home: &Home, repo: &str, task: &str) -> Result<KoiNeeded> {
    let wt = worktree::require(home, repo, task)?;
    let steps = needed(&wt);
    match steps {
        KoiNeeded::None => {
            eprintln!("already attached at {}", wt.join(".koi").display());
            Ok(KoiNeeded::None)
        }
        KoiNeeded::SetupThenInit => {
            let project_home = wt.join(".koi");
            let working = project_home.join("run");
            run_koi(
                &wt,
                "setup",
                [
                    OsStr::new("--yes"),
                    OsStr::new("--repo"),
                    wt.as_os_str(),
                    OsStr::new("--project-home"),
                    project_home.as_os_str(),
                ],
            )?;
            run_koi(
                &wt,
                "init",
                [
                    OsStr::new("--yes"),
                    OsStr::new("--repo"),
                    wt.as_os_str(),
                    OsStr::new("--working-folder"),
                    working.as_os_str(),
                ],
            )?;
            Ok(KoiNeeded::SetupThenInit)
        }
        KoiNeeded::InitOnly => {
            let working = wt.join(".koi").join("run");
            run_koi(
                &wt,
                "init",
                [
                    OsStr::new("--yes"),
                    OsStr::new("--repo"),
                    wt.as_os_str(),
                    OsStr::new("--working-folder"),
                    working.as_os_str(),
                ],
            )?;
            Ok(KoiNeeded::InitOnly)
        }
    }
}

fn run_koi(
    worktree: &Path,
    verb: &str,
    args: impl IntoIterator<Item = impl AsRef<OsStr>>,
) -> Result<()> {
    let bin = std::env::var("SHINJU_KOI").unwrap_or_else(|_| "koi".to_string());
    let out = Command::new(&bin)
        .arg(verb)
        .args(args)
        .current_dir(worktree)
        .output()
        .with_context(|| format!("{bin} not found on PATH — install with ./install.sh"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        bail!("{bin} {verb} failed: {}{}", err.trim(), stdout.trim());
    }
    Ok(())
}
