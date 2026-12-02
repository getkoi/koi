//! `koi update`: move koi and yokai to the same newer release with axoupdater (dist's updater
//! library and the installers' receipts), then re-sync installed skills with the new koi.

use crate::VERSION;
use anyhow::{bail, Context, Result};
use axoupdater::{AxoUpdater, UpdateRequest};
use std::path::PathBuf;
use std::process::{Command, ExitCode};

#[derive(clap::Args, Debug)]
pub struct Args {
    /// Consider prereleases (alpha, beta, rc). On by default while koi itself is a prerelease.
    #[arg(long)]
    prerelease: bool,
}

fn prerelease_install() -> bool {
    semver::Version::parse(VERSION).is_ok_and(|v| !v.pre.is_empty())
}

fn updater(app: &str) -> Result<AxoUpdater> {
    let mut updater = AxoUpdater::new_for(app);
    updater.load_receipt().with_context(|| {
        format!("no install receipt for {app}; it was not installed by the koi release installer")
    })?;
    if let Ok(token) = std::env::var("GITHUB_TOKEN") {
        updater.set_github_token(&token);
    }
    updater.disable_installer_output();
    Ok(updater)
}

pub fn run(args: &Args) -> Result<ExitCode> {
    let request = if args.prerelease || prerelease_install() {
        UpdateRequest::LatestMaybePrerelease
    } else {
        UpdateRequest::Latest
    };
    let mut koi = match updater("koi") {
        Ok(updater) => updater,
        Err(e) => bail!(
            "{e:#}.\nReinstall with:\n  curl --proto '=https' --tlsv1.2 -LsSf {} | sh",
            koi_shared::release_asset_url(VERSION, "koi-installer.sh")
        ),
    };
    koi.configure_version_specifier(request);
    println!("▸ checking for a newer koi release …");
    let (version, prefix) = match koi.run_sync()? {
        Some(result) => {
            println!("✓ koi {VERSION} → {}", result.new_version);
            (
                result.new_version.to_string(),
                Some(PathBuf::from(result.install_prefix.as_str())),
            )
        }
        None => {
            println!("✓ koi {VERSION} is the newest release");
            (VERSION.to_string(), None)
        }
    };

    // yokai follows koi to exactly the same release.
    match crate::yokai::find().and_then(|p| crate::yokai::version(&p)) {
        Some(current) if current == version => println!("✓ yokai {current} matches"),
        current => match updater("yokai") {
            Ok(mut yokai) => {
                yokai
                    .configure_version_specifier(UpdateRequest::SpecificTag(format!("v{version}")));
                yokai.always_update(current.is_none());
                if let Some(result) = yokai.run_sync()? {
                    println!(
                        "✓ yokai {} → {}",
                        current.as_deref().unwrap_or("?"),
                        result.new_version
                    );
                }
            }
            Err(_) if current.is_none() => {
                println!("· yokai is not installed; `koi setup` can install it")
            }
            Err(e) => println!("⚠ yokai {}: {e:#}", current.unwrap_or_default()),
        },
    }

    // The new koi carries the new skills archive's version: let it re-sync the skills.
    let new_koi = prefix
        .map(|p| {
            let bin = p.join("bin/koi");
            if bin.is_file() {
                bin
            } else {
                p.join("koi")
            }
        })
        .filter(|p| p.is_file())
        .or_else(|| std::env::current_exe().ok())
        .context("cannot locate koi")?;
    let status = Command::new(&new_koi)
        .args(["setup", "--sync"])
        .status()
        .with_context(|| format!("running {} setup --sync", new_koi.display()))?;
    if !status.success() {
        bail!("skills were not re-synced; run `koi setup --sync`");
    }
    Ok(ExitCode::SUCCESS)
}
