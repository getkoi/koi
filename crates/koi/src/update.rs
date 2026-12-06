//! `koi update`: move koi and yokai to the same newer release with axoupdater (dist's updater
//! library and the installers' receipts), then re-sync installed skills with the new koi.
//! On a terminal it is drawn as a live screen (framework ADR-0018); otherwise as plain lines.

mod screen;

use crate::progress::{Mark, Outcome, Progress};
use crate::VERSION;
use anyhow::{bail, Context, Result};
use axoupdater::{AxoUpdater, UpdateRequest};
use std::io::IsTerminal;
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

/// One thing the update moves, in the order it moves them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Koi,
    Yokai,
    Skills,
}

const STEPS: [Step; 3] = [Step::Koi, Step::Yokai, Step::Skills];

impl Step {
    fn name(self) -> &'static str {
        match self {
            Step::Koi => "koi",
            Step::Yokai => "yokai",
            Step::Skills => "skills",
        }
    }

    /// What the step is doing, said while it runs.
    fn doing(self) -> &'static str {
        match self {
            Step::Koi => "checking for a newer release",
            Step::Yokai => "following koi to the same release",
            Step::Skills => "re-copying what koi setup installed",
        }
    }
}

/// The update across its steps: each one needs what the one before it found.
struct Run {
    prerelease: bool,
    /// Capture what the new koi prints while it re-copies the skills, and report it in a line.
    quiet: bool,
    /// The release koi is at once the first step ran.
    version: String,
    /// Where the new koi was installed, when it was updated.
    prefix: Option<PathBuf>,
}

impl Run {
    fn new(prerelease: bool, quiet: bool) -> Self {
        Self {
            prerelease,
            quiet,
            version: VERSION.to_string(),
            prefix: None,
        }
    }

    /// Runs one step. The outcome's text follows the step's name: "koi" + "1.0.0 → 1.1.0".
    fn step(&mut self, step: Step) -> Result<Outcome> {
        match step {
            Step::Koi => self.koi(),
            Step::Yokai => self.yokai(),
            Step::Skills => self.skills(),
        }
    }

    fn koi(&mut self) -> Result<Outcome> {
        let mut koi = updater("koi")?;
        koi.configure_version_specifier(if self.prerelease {
            UpdateRequest::LatestMaybePrerelease
        } else {
            UpdateRequest::Latest
        });
        Ok(match koi.run_sync()? {
            Some(result) => {
                self.version = result.new_version.to_string();
                self.prefix = Some(PathBuf::from(result.install_prefix.as_str()));
                // The receipt's version is what the installer last put on disk.
                let old = result.old_version.map(|v| v.to_string());
                said(
                    Mark::Done,
                    true,
                    format!("{} → {}", old.as_deref().unwrap_or(VERSION), self.version),
                )
            }
            None => said(
                Mark::Done,
                false,
                format!("{VERSION} is the newest release"),
            ),
        })
    }

    /// yokai follows koi to exactly the same release.
    fn yokai(&mut self) -> Result<Outcome> {
        let version = &self.version;
        let current = crate::yokai::find().and_then(|p| crate::yokai::version(&p));
        if current.as_ref() == Some(version) {
            return Ok(said(Mark::Done, false, format!("{version} matches")));
        }
        Ok(match updater("yokai") {
            Ok(mut yokai) => {
                yokai
                    .configure_version_specifier(UpdateRequest::SpecificTag(format!("v{version}")));
                yokai.always_update(current.is_none());
                match yokai.run_sync()? {
                    Some(result) => said(
                        Mark::Done,
                        true,
                        format!(
                            "{} → {}",
                            current.as_deref().unwrap_or("?"),
                            result.new_version
                        ),
                    ),
                    None => said(Mark::Done, false, format!("{version} is already installed")),
                }
            }
            Err(_) if current.is_none() => said(
                Mark::Skipped,
                false,
                "is not installed; `koi setup` can install it".into(),
            ),
            Err(e) => said(
                Mark::Warned,
                false,
                format!("{}: {e:#}", current.unwrap_or_default()),
            ),
        })
    }

    /// The new koi carries the new skills archive's version: let it re-sync the skills.
    fn skills(&mut self) -> Result<Outcome> {
        let new_koi = self
            .prefix
            .as_ref()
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
        let mut sync = Command::new(&new_koi);
        sync.args(["setup", "--sync"]);
        let running = || format!("running {} setup --sync", new_koi.display());
        if !self.quiet {
            // The new koi says what it refreshed, on this terminal.
            if !sync.status().with_context(running)?.success() {
                bail!("skills were not re-synced; run `koi setup --sync`");
            }
            return Ok(Outcome::default());
        }
        let output = sync.output().with_context(running)?;
        let mut printed = output.stdout;
        printed.extend(&output.stderr);
        if !output.status.success() {
            bail!(
                "skills were not re-synced; run `koi setup --sync`\n{}",
                crate::setup::last_lines(&printed, 8)
            );
        }
        Ok(synced(&String::from_utf8_lossy(&printed), &self.version))
    }
}

fn said(mark: Mark, changed: bool, text: String) -> Outcome {
    Outcome {
        text: Some(text),
        mark,
        changed,
    }
}

/// What `koi setup --sync` printed, in one line.
fn synced(printed: &str, version: &str) -> Outcome {
    let refreshed = printed
        .lines()
        .filter(|line| line.starts_with("✓ refreshed"))
        .count();
    if refreshed > 0 {
        let copies = if refreshed == 1 { "copy" } else { "copies" };
        return said(
            Mark::Done,
            true,
            format!("{refreshed} {copies} refreshed to {version}"),
        );
    }
    if printed.contains("already match") {
        return said(Mark::Done, false, format!("already match koi {version}"));
    }
    if printed.contains("no koi skills are installed") {
        return said(
            Mark::Skipped,
            false,
            "none installed; `koi setup` installs them".into(),
        );
    }
    if printed.contains("managed outside koi") {
        return said(
            Mark::Skipped,
            false,
            "managed outside koi; update them there".into(),
        );
    }
    // A koi newer than this one may word it differently: pass its first line on.
    let line = printed.lines().find(|line| !line.trim().is_empty());
    let line = line.unwrap_or("re-synced").trim();
    said(
        Mark::Done,
        false,
        line.trim_start_matches(['✓', '·', '⚠', ' ']).to_string(),
    )
}

pub fn run(args: &Args) -> Result<ExitCode> {
    if let Err(e) = updater("koi") {
        bail!(
            "{e:#}.\nReinstall with:\n  curl --proto '=https' --tlsv1.2 -LsSf {} | sh",
            koi_shared::release_asset_url(VERSION, "koi-installer.sh")
        );
    }
    let prerelease = args.prerelease || prerelease_install();
    if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
        return screen::run(move || {
            let labels = STEPS
                .iter()
                .map(|step| (step.name().to_string(), step.doing().to_string()))
                .collect();
            let mut run = Run::new(prerelease, true);
            Progress::start(labels, move |i| run.step(STEPS[i]))
        });
    }

    let mut run = Run::new(prerelease, false);
    for step in STEPS {
        if step == Step::Koi {
            println!("▸ checking for a newer koi release …");
        }
        let outcome = run.step(step)?;
        if let Some(text) = outcome.text {
            println!("{} {} {text}", outcome.mark.glyph(), step.name());
        }
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sync_report_becomes_one_line() {
        let two = "✓ refreshed ~/.claude/skills/junji to 1.1.0\n✓ refreshed ~/.agents/skills/junji to 1.1.0\n";
        assert_eq!(
            synced(two, "1.1.0"),
            said(Mark::Done, true, "2 copies refreshed to 1.1.0".into())
        );
        assert_eq!(
            synced("✓ refreshed ~/.claude/skills/junji to 1.1.0\n", "1.1.0")
                .text
                .unwrap(),
            "1 copy refreshed to 1.1.0"
        );
        assert_eq!(
            synced("✓ installed koi skills already match koi 1.1.0\n", "1.1.0"),
            said(Mark::Done, false, "already match koi 1.1.0".into())
        );
        let none = "· no koi skills are installed — run `koi setup` to install them\n";
        assert_eq!(synced(none, "1.1.0").mark, Mark::Skipped);
        let outside = "· no koi-installed skill copies to re-sync; ~/.claude/skills/junji is managed outside koi (a symlink)\n";
        let outcome = synced(outside, "1.1.0");
        assert_eq!(outcome.mark, Mark::Skipped);
        assert!(outcome.text.unwrap().contains("managed outside koi"));
        assert_eq!(
            synced("\n✓ skills are at 2.0.0\n", "2.0.0").text.unwrap(),
            "skills are at 2.0.0"
        );
    }
}
