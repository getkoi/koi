//! `koi update`: move koi and yokai to the same newer release, then re-sync installed skills
//! with the new koi. On a terminal it is drawn as a live screen (framework ADR-0018); otherwise
//! as plain lines.
//!
//! The newest release is read from the koi site's release list, and each binary is moved by
//! running its release installer over the install its receipt names. Neither step uses GitHub's
//! API, whose limit without a token is 60 requests an hour per IP address. When the site or an
//! installer cannot be fetched, axoupdater (dist's updater library) does the same through that
//! API, with a token when there is one (framework ADR-0020).

mod screen;

use crate::progress::{Mark, Outcome, Progress};
use crate::skills::Limits;
use crate::VERSION;
use anyhow::{bail, Context, Result};
use axoupdater::{AxoUpdater, AxoupdateError, UpdateRequest, UpdateResult};
use koi_shared::notify;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::OnceLock;

#[derive(clap::Args, Debug)]
pub struct Args {
    /// Consider prereleases (alpha, beta, rc). On by default while koi itself is a prerelease.
    #[arg(long)]
    prerelease: bool,
}

fn prerelease_install() -> bool {
    semver::Version::parse(VERSION).is_ok_and(|v| !v.pre.is_empty())
}

/// The install receipt the release installer wrote for `app`, as axoupdater reads it.
fn receipt(app: &str) -> Result<AxoUpdater> {
    let mut updater = AxoUpdater::new_for(app);
    updater.load_receipt().with_context(|| {
        format!("no install receipt for {app}; it was not installed by the koi release installer")
    })?;
    updater.disable_installer_output();
    Ok(updater)
}

/// Bounds for the release list and for an installer script.
const DOCUMENT_LIMITS: Limits = Limits {
    max_bytes: 4 * 1024 * 1024,
    max_secs: 30,
};

/// Downloads a URL to a file. Production: [`curl`]; tests: a local fake.
type Fetch<'a> = &'a dyn Fn(&str, &Path) -> Result<()>;

fn curl(url: &str, dest: &Path) -> Result<()> {
    crate::skills::curl(url, dest, Some(DOCUMENT_LIMITS))
}

/// The newest release above this koi in the release list at `url`, or `None` when this koi is
/// the newest. An error means the list could not be fetched or read.
fn newest(fetch: Fetch, url: &str, prerelease: bool) -> Result<Option<String>> {
    let staging = tempfile::tempdir()?;
    let list = staging.path().join("releases.json");
    fetch(url, &list)?;
    let bytes = std::fs::read(&list).with_context(|| format!("reading the list from {url}"))?;
    notify::newest_above(&bytes, VERSION, prerelease).map_err(anyhow::Error::msg)
}

/// The release installer of `app` for `version`, downloaded into `dir`. It is a release asset,
/// served without GitHub's API.
fn fetch_installer(fetch: Fetch, app: &str, version: &str, dir: &Path) -> Result<PathBuf> {
    let name = format!("{app}-installer.sh");
    let script = dir.join(&name);
    fetch(&koi_shared::release_asset_url(version, &name), &script)?;
    Ok(script)
}

/// Runs a release installer over the install at `prefix`, as axoupdater does: the installer
/// downloads the release's archive for this machine, checks it and replaces the binaries.
fn run_installer(script: &Path, app: &str, prefix: &Path) -> Result<()> {
    let var = axoupdater::app_name_to_env_var(app);
    let out = Command::new("sh")
        .arg(script)
        // Install to exactly the folder the receipt names, however the installer is configured.
        .env("CARGO_DIST_FORCE_INSTALL_DIR", prefix)
        .env(format!("{var}_INSTALL_DIR"), prefix)
        // The first install already decided about PATH; an update leaves shell profiles alone.
        .env(format!("{var}_NO_MODIFY_PATH"), "1")
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("could not run {}", script.display()))?;
    if !out.status.success() {
        let mut printed = out.stdout;
        printed.extend(&out.stderr);
        bail!(
            "the {app} installer failed\n{}",
            crate::setup::last_lines(&printed, 8)
        );
    }
    Ok(())
}

/// The fallback: axoupdater looks the release up through GitHub's API and runs its installer.
fn through_github(
    mut updater: AxoUpdater,
    request: UpdateRequest,
    always: bool,
) -> Result<Option<UpdateResult>> {
    if let Some(token) = github_token() {
        updater.set_github_token(token);
    }
    updater.configure_version_specifier(request);
    updater.always_update(always);
    updater.run_sync().map_err(explain)
}

/// Whether the running koi is the install the receipt names. A koi from elsewhere (a build, a
/// package manager) is left alone, as axoupdater leaves it.
fn installed_here(receipt: &AxoUpdater) -> bool {
    receipt
        .check_receipt_is_for_this_executable()
        .unwrap_or(false)
}

/// The token for GitHub's release API. Without one GitHub allows 60 requests an hour per IP
/// address, which a shared address (an office, a VPN, a carrier NAT) uses up for everyone on it.
fn github_token() -> Option<&'static str> {
    static TOKEN: OnceLock<Option<String>> = OnceLock::new();
    TOKEN
        .get_or_init(|| token_from(|name| std::env::var(name).ok(), gh_token))
        .as_deref()
}

/// `GITHUB_TOKEN`, else `GH_TOKEN`, else the token the GitHub CLI is logged in with.
fn token_from(
    env: impl Fn(&str) -> Option<String>,
    gh: impl FnOnce() -> Option<String>,
) -> Option<String> {
    let set = |token: Option<String>| {
        token
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
    };
    ["GITHUB_TOKEN", "GH_TOKEN"]
        .into_iter()
        .find_map(|name| set(env(name)))
        .or_else(|| set(gh()))
}

/// What `gh auth token` prints for github.com; `None` without gh or without a login.
fn gh_token() -> Option<String> {
    let output = Command::new("gh")
        .args(["auth", "token", "--hostname", "github.com"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Says what to do when GitHub refused the release lookup for its rate limit.
fn explain(error: AxoupdateError) -> anyhow::Error {
    let limited = matches!(
        &error,
        AxoupdateError::Reqwest(e) if e.status().is_some_and(|s| matches!(s.as_u16(), 403 | 429))
    );
    let error = anyhow::Error::new(error);
    if !limited {
        return error;
    }
    error.context(if github_token().is_some() {
        "GitHub refused the release lookup; its API rate limit for this token is used up. \
         Try again later"
    } else {
        "GitHub refused the release lookup: without a token its API allows 60 requests an hour \
         per IP address. Log in with `gh auth login` or set GITHUB_TOKEN, then run `koi update` \
         again"
    })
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
    /// The release list to read: the koi site's, or the one `KOI_RELEASES_URL` names.
    list: String,
}

impl Run {
    fn new(prerelease: bool, quiet: bool) -> Self {
        Self {
            prerelease,
            quiet,
            version: VERSION.to_string(),
            prefix: None,
            list: notify::release_lists().swap_remove(0),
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
        let koi = receipt("koi")?;
        let up_to_date = || {
            said(
                Mark::Done,
                false,
                format!("{VERSION} is the newest release"),
            )
        };
        // The koi site first; GitHub's API only when the site or the installer cannot be had.
        let staging = tempfile::tempdir()?;
        let found = newest(&curl, &self.list, self.prerelease).and_then(|found| match found {
            Some(version) if installed_here(&koi) => {
                let script = fetch_installer(&curl, "koi", &version, staging.path())?;
                Ok(Some((version, script)))
            }
            _ => Ok(None),
        });
        match found {
            Ok(None) => Ok(up_to_date()),
            Ok(Some((version, script))) => {
                let prefix = koi.install_prefix_root()?.into_std_path_buf();
                run_installer(&script, "koi", &prefix)?;
                let outcome = said(Mark::Done, true, format!("{VERSION} → {version}"));
                self.version = version;
                self.prefix = Some(prefix);
                Ok(outcome)
            }
            Err(_) => {
                let request = if self.prerelease {
                    UpdateRequest::LatestMaybePrerelease
                } else {
                    UpdateRequest::Latest
                };
                Ok(match through_github(koi, request, false)? {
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
                    None => up_to_date(),
                })
            }
        }
    }

    /// yokai follows koi to exactly the same release.
    fn yokai(&mut self) -> Result<Outcome> {
        let version = &self.version;
        let current = crate::yokai::find().and_then(|p| crate::yokai::version(&p));
        if current.as_ref() == Some(version) {
            return Ok(said(Mark::Done, false, format!("{version} matches")));
        }
        let moved = || {
            said(
                Mark::Done,
                true,
                format!("{} → {version}", current.as_deref().unwrap_or("?")),
            )
        };
        Ok(match receipt("yokai") {
            // A yokai found on this machine is moved only when it is the receipt's install.
            Ok(yokai) if current.is_some() && !installed_here(&yokai) => {
                said(Mark::Done, false, format!("{version} is already installed"))
            }
            Ok(yokai) => {
                // The release is known, so its installer needs no lookup at all.
                let staging = tempfile::tempdir()?;
                match fetch_installer(&curl, "yokai", version, staging.path()) {
                    Ok(script) => {
                        let prefix = yokai.install_prefix_root()?.into_std_path_buf();
                        run_installer(&script, "yokai", &prefix)?;
                        moved()
                    }
                    Err(_) => {
                        let request = UpdateRequest::SpecificTag(format!("v{version}"));
                        match through_github(yokai, request, current.is_none())? {
                            Some(_) => moved(),
                            None => {
                                said(Mark::Done, false, format!("{version} is already installed"))
                            }
                        }
                    }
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
    // A tryout runs in place of the install an update would move (framework ADR-0021).
    if let Some(tryout) =
        koi_shared::tryout::dir().and_then(|d| koi_shared::tryout::Tryout::load(&d))
    {
        bail!(
            "a tryout of {} is active; end it with `koi try --off`, then run `koi update`",
            tryout.label()
        );
    }
    if let Err(e) = receipt("koi") {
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
    fn the_token_comes_from_the_environment_before_gh() {
        let env = |set: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                set.iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| v.to_string())
            }
        };
        let gh = || Some("from-gh\n".to_string());
        assert_eq!(
            token_from(env(&[("GITHUB_TOKEN", "a"), ("GH_TOKEN", "b")]), gh).as_deref(),
            Some("a")
        );
        assert_eq!(
            token_from(env(&[("GITHUB_TOKEN", " "), ("GH_TOKEN", "b")]), gh).as_deref(),
            Some("b")
        );
        assert_eq!(token_from(env(&[]), gh).as_deref(), Some("from-gh"));
        assert_eq!(token_from(env(&[]), || None), None);
        assert_eq!(token_from(env(&[]), || Some("\n".into())), None);
    }

    const LIST: &str = r#"[
        {"tag_name": "v999.0.0-alpha.1", "prerelease": true,
         "assets": [{"name": "koi-installer.sh"}, {"name": "dist-manifest.json"}]},
        {"tag_name": "v998.0.0", "assets": [{"name": "dist-manifest.json"}]}
    ]"#;

    #[test]
    fn the_newest_release_comes_from_the_list_at_the_url() {
        let asked = std::cell::RefCell::new(Vec::new());
        let serve = |body: &'static str| {
            let asked = &asked;
            move |url: &str, dest: &Path| {
                asked.borrow_mut().push(url.to_string());
                std::fs::write(dest, body).map_err(Into::into)
            }
        };
        let url = "https://example.test/releases.json";
        assert_eq!(
            newest(&serve(LIST), url, true).unwrap().as_deref(),
            Some("999.0.0-alpha.1")
        );
        assert_eq!(
            newest(&serve(LIST), url, false).unwrap().as_deref(),
            Some("998.0.0")
        );
        assert_eq!(newest(&serve("[]"), url, true).unwrap(), None);
        // A list that cannot be read is an error, so the update falls back to GitHub's API.
        assert!(newest(&serve(r#"{"error": "GitHub answered 403"}"#), url, true).is_err());
        let offline = |_: &str, _: &Path| -> Result<()> { bail!("offline") };
        assert!(newest(&offline, url, true).is_err());
        assert!(asked.borrow().iter().all(|asked| asked == url));
    }

    #[test]
    fn the_release_installer_runs_over_the_receipts_install() {
        let dir = tempfile::tempdir().unwrap();
        let prefix = dir.path().join("prefix");
        let asked = std::cell::RefCell::new(String::new());
        // An installer that records where it was told to install.
        let serve = |url: &str, dest: &Path| -> Result<()> {
            *asked.borrow_mut() = url.to_string();
            let script = "printf '%s\\n' \"$CARGO_DIST_FORCE_INSTALL_DIR\" \"$YOKAI_INSTALL_DIR\" \
                          \"$YOKAI_NO_MODIFY_PATH\" > \"$YOKAI_INSTALL_DIR.said\"\n";
            std::fs::write(dest, script).map_err(Into::into)
        };
        let script = fetch_installer(&serve, "yokai", "1.2.3", dir.path()).unwrap();
        assert_eq!(
            *asked.borrow(),
            "https://github.com/getkoi/koi/releases/download/v1.2.3/yokai-installer.sh"
        );
        run_installer(&script, "yokai", &prefix).unwrap();
        let said = std::fs::read_to_string(dir.path().join("prefix.said")).unwrap();
        let prefix = prefix.display();
        assert_eq!(said, format!("{prefix}\n{prefix}\n1\n"));

        let failing = dir.path().join("failing.sh");
        std::fs::write(&failing, "echo 'no archive for this machine' >&2\nexit 1\n").unwrap();
        let error = run_installer(&failing, "koi", dir.path()).unwrap_err();
        let error = format!("{error:#}");
        assert!(error.contains("the koi installer failed"), "{error}");
        assert!(error.contains("no archive for this machine"), "{error}");
    }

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
