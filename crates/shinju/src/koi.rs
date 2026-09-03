//! Attach a per-worktree koi run via the `koi` binary.

use crate::home::Home;
use crate::status;
use crate::worktree;
use anyhow::{bail, Context, Result};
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
            run_koi(
                &wt,
                &[
                    "setup",
                    "--yes",
                    "--repo",
                    &wt.to_string_lossy(),
                    "--project-home",
                    &wt.join(".koi").to_string_lossy(),
                ],
            )?;
            run_koi(
                &wt,
                &[
                    "init",
                    "--yes",
                    "--repo",
                    &wt.to_string_lossy(),
                    "--working-folder",
                    &wt.join(".koi").join("run").to_string_lossy(),
                ],
            )?;
            Ok(KoiNeeded::SetupThenInit)
        }
        KoiNeeded::InitOnly => {
            run_koi(
                &wt,
                &[
                    "init",
                    "--yes",
                    "--repo",
                    &wt.to_string_lossy(),
                    "--working-folder",
                    &wt.join(".koi").join("run").to_string_lossy(),
                ],
            )?;
            Ok(KoiNeeded::InitOnly)
        }
    }
}

fn run_koi(worktree: &Path, args: &[&str]) -> Result<()> {
    let bin = std::env::var("SHINJU_KOI").unwrap_or_else(|_| "koi".to_string());
    let out = Command::new(&bin)
        .args(args)
        .current_dir(worktree)
        .output()
        .with_context(|| format!("{bin} not found on PATH — install with ./install.sh"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        bail!("{bin} {} failed: {}{}", args[0], err.trim(), stdout.trim());
    }
    Ok(())
}
