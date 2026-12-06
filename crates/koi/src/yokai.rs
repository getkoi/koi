//! The yokai driver: find it, read its version, and install it from the same release.
//!
//! koi installs yokai by running the release's own `yokai-installer.sh` for koi's exact version,
//! so yokai lands in the same dist layout (next to koi, with its install receipt) and
//! `koi update` can later move both binaries together.

use crate::{skills, VERSION};
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const INSTALLER: &str = "yokai-installer.sh";
/// A local path or URL that replaces the release's yokai installer (offline installs, tests).
pub const INSTALLER_ENV: &str = "KOI_YOKAI_INSTALLER";

/// The yokai koi would run: next to koi first, else the first one on PATH.
pub fn find() -> Option<PathBuf> {
    let beside = crate::exe_dir().map(|d| d.join("yokai"));
    beside
        .filter(|p| p.is_file())
        .or_else(|| koi_shared::agents::which("yokai", std::env::var_os("PATH").as_deref()))
}

/// `yokai --version` → `1.2.3`.
pub fn version(path: &Path) -> Option<String> {
    let out = Command::new(path).arg("--version").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.split_whitespace().nth(1).map(str::to_string)
}

/// The installer command `koi setup` shows and runs.
pub fn installer_url() -> String {
    std::env::var(INSTALLER_ENV)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| koi_shared::release_asset_url(VERSION, INSTALLER))
}

/// Download and run the yokai installer for this koi's version. `quiet` captures what the
/// installer prints (the setup wizard owns the screen) and shows its last lines on failure.
pub fn install(quiet: bool) -> Result<()> {
    let location = installer_url();
    let staging = tempfile::tempdir()?;
    let script = if location.contains("://") {
        let file = staging.path().join(INSTALLER);
        skills::download(&location, &file)?;
        file
    } else {
        PathBuf::from(&location)
    };
    let mut cmd = Command::new("sh");
    cmd.arg(&script);
    let (status, said) = if quiet {
        let out = cmd
            .stdin(std::process::Stdio::null())
            .output()
            .with_context(|| format!("could not run {}", script.display()))?;
        let mut said = out.stdout;
        said.extend(out.stderr);
        (
            out.status,
            format!("\n{}", crate::setup::last_lines(&said, 12)),
        )
    } else {
        let status = cmd
            .status()
            .with_context(|| format!("could not run {}", script.display()))?;
        (status, String::new())
    };
    if !status.success() {
        bail!("the yokai installer failed ({status}); rerun `koi setup` or install it with:\n  curl --proto '=https' --tlsv1.2 -LsSf {location} | sh{said}");
    }
    Ok(())
}
