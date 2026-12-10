//! `koi try`: for contributors, build koi and yokai from a git ref and run them in place of the
//! installed release, with that ref's skills, until `koi try --off` (framework ADR-0021).
//!
//! Nothing of the installed release is replaced but the koi-installed skill copies, which are
//! kept aside and put back by `--off`. The binaries are built in the tryout folder; the
//! installed koi and yokai run them while the tryout's record exists (`koi_shared::tryout`).

use crate::panel::{Mark, Row};
use crate::setup::tilde;
use crate::{skills, VERSION};
use anyhow::{bail, ensure, Context, Result};
use koi_shared::agents::Homes;
use koi_shared::tryout::{self, ReplacedSkill, Tryout};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

#[derive(clap::Args, Debug)]
pub struct Args {
    /// What to build: a branch, a tag, a commit or a pull request number. Omit it to see the
    /// active tryout.
    #[arg(value_name = "REF", conflicts_with = "off")]
    reference: Option<String>,
    /// End the tryout: the installed release runs again and the skills it replaced come back.
    #[arg(long)]
    off: bool,
    /// With --off: also delete the checkout and its build cache.
    #[arg(long, requires = "off")]
    purge: bool,
    /// Repository to fetch REF from, a path or URL [default: the koi checkout you are in, else
    /// GitHub]. A pull request number is always fetched from GitHub.
    #[arg(long, value_name = "PATH|URL", conflicts_with = "off")]
    repo: Option<String>,
}

const PROGRAMS: [&str; 2] = ["koi", "yokai"];

pub fn run(args: &Args) -> Result<ExitCode> {
    let dir = tryout::dir().context("HOME is not set")?;
    let homes = crate::homes()?;
    if args.off {
        off(&dir, &homes, args.purge)?;
    } else if let Some(reference) = &args.reference {
        on(&dir, &homes, reference, args.repo.as_deref())?;
    } else {
        show(&dir, &homes);
    }
    Ok(ExitCode::SUCCESS)
}

/// The row `koi doctor` and the bare `koi` panel show when they are a tryout's build.
pub fn row(tryout: &Tryout) -> Row {
    Row::new(
        Mark::Warn,
        "tryout",
        tryout.short(),
        tryout.reference.clone(),
        "not a release · koi try --off returns to it",
    )
}

fn show(dir: &Path, homes: &Homes) {
    let Some(tryout) = Tryout::load(dir) else {
        println!("· no tryout is active; `koi try <branch>` builds one");
        return;
    };
    println!(
        "✓ tryout {}: koi {} from {}",
        tryout.label(),
        tryout.version,
        tryout.source
    );
    println!("  binaries  {}", tilde(&dir.join("bin"), homes));
    for skill in &tryout.skills {
        println!("  skill     {}", tilde(&skill.path, homes));
    }
    println!("  koi try --off returns to the installed release");
}

fn on(dir: &Path, homes: &Homes, reference: &str, repo: Option<&str>) -> Result<()> {
    for program in ["git", "cargo"] {
        ensure!(
            koi_shared::agents::which(program, std::env::var_os("PATH").as_deref()).is_some(),
            "`koi try` builds from source and needs {program} on PATH"
        );
    }
    let source = Source::pick(repo, &std::env::current_dir()?);
    let (repository, wanted) = fetch_target(&source, reference)?;
    let src = dir.join("src");

    println!("▸ fetching {reference} from {repository}");
    let commit = fetch(&src, &repository, &wanted)?;
    let short = commit.get(..9).unwrap_or(&commit);
    println!("▸ building koi and yokai at {short} (cargo build --release)");
    build(&src)?;
    place(&src, dir)?;
    pack_skills(&src, dir)?;

    let version = crate::yokai::version(&tryout::bin(dir, "koi"))
        .context("the built koi does not report a version")?;
    // The skills an earlier tryout replaced are still the ones to put back.
    let mut tryout = Tryout {
        reference: reference.to_string(),
        commit,
        source: repository,
        version,
        skills: Tryout::load(dir).map(|t| t.skills).unwrap_or_default(),
    };
    tryout.save(dir)?;
    println!("✓ koi {} built from {}", tryout.version, tryout.label());

    let replaced = replace_skills(&src, dir, homes, &mut tryout)?;
    for path in &replaced {
        println!("✓ skill {}", tilde(path, homes));
    }
    if replaced.is_empty() {
        println!(
            "· no koi-installed skill copies to replace; skills that are symlinks into a \
             checkout or come from a plugin stay as they are"
        );
    }

    println!(
        "\nThe tryout is active: `koi` and `yokai` now run this build.\n  \
         koi try --off   back to the installed koi {VERSION}\n  \
         koi try         what is active\n\
         Sandbox mode still downloads the released Linux yokai of the build's version; \
         YOKAI_LINUX_BINARY names another."
    );
    Ok(())
}

fn off(dir: &Path, homes: &Homes, purge: bool) -> Result<()> {
    match Tryout::load(dir) {
        Some(tryout) => {
            for skill in &tryout.skills {
                let backup = dir.join("skills").join(&skill.backup);
                let (Some(parent), Some(name)) = (
                    skill.path.parent(),
                    skill.path.file_name().and_then(|n| n.to_str()),
                ) else {
                    continue;
                };
                if backup.is_dir() {
                    skills::install(&backup, parent, name)?;
                    println!("✓ restored {}", tilde(&skill.path, homes));
                }
            }
            Tryout::clear(dir)?;
            println!("✓ the tryout of {} is over", tryout.label());
        }
        None => println!("· no tryout is active"),
    }
    for folder in ["bin", "skills"] {
        remove(&dir.join(folder))?;
    }
    let _ = fs::remove_file(tryout::skills_archive(dir));
    if purge {
        remove(&dir.join("src"))?;
        println!("✓ deleted the checkout and its build cache");
    } else if dir.join("src").is_dir() {
        println!(
            "· the checkout and its build cache stay in {} for the next tryout; \
             `koi try --off --purge` deletes them",
            tilde(&dir.join("src"), homes)
        );
    }
    Ok(())
}

fn remove(path: &Path) -> Result<()> {
    match fs::remove_dir_all(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(e).with_context(|| format!("deleting {}", path.display()))
        }
        _ => Ok(()),
    }
}

/// Where a ref is fetched from.
#[derive(Debug, PartialEq, Eq)]
enum Source {
    /// A checkout on this machine: its branches, including the ones never pushed.
    Checkout(PathBuf),
    Remote(String),
}

fn github() -> String {
    format!("https://github.com/{}.git", koi_shared::REPO)
}

impl Source {
    /// `--repo`, else the koi checkout holding `cwd`, else GitHub.
    fn pick(explicit: Option<&str>, cwd: &Path) -> Self {
        match explicit {
            Some(url) if url.contains("://") || url.starts_with("git@") => {
                Source::Remote(url.to_string())
            }
            Some(path) => Source::Checkout(PathBuf::from(path)),
            None => match koi_checkout(cwd) {
                Some(path) => Source::Checkout(path),
                None => Source::Remote(github()),
            },
        }
    }
}

/// The koi checkout `cwd` is in, if it is in one.
fn koi_checkout(cwd: &Path) -> Option<PathBuf> {
    let top = PathBuf::from(git_says(cwd, &["rev-parse", "--show-toplevel"]).ok()?);
    PROGRAMS
        .iter()
        .all(|p| top.join("crates").join(p).join("Cargo.toml").is_file())
        .then_some(top)
}

/// `123` or `#123`: a pull request number, not a branch.
fn pull_request(reference: &str) -> Option<&str> {
    let number = reference.strip_prefix('#').unwrap_or(reference);
    let digits = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
    (digits && number.len() <= 6).then_some(number)
}

/// The repository and the ref to hand `git fetch` for `reference`.
fn fetch_target(source: &Source, reference: &str) -> Result<(String, String)> {
    ensure!(
        !reference.starts_with('-'),
        "`{reference}` is not a branch, tag, commit or pull request number"
    );
    if let Some(number) = pull_request(reference) {
        let url = match source {
            Source::Remote(url) => url.clone(),
            Source::Checkout(_) => github(),
        };
        return Ok((url, format!("pull/{number}/head")));
    }
    match source {
        Source::Remote(url) => Ok((url.clone(), reference.to_string())),
        Source::Checkout(path) => {
            ensure!(
                !path.as_os_str().to_string_lossy().starts_with('-'),
                "`{}` is not a repository path",
                path.display()
            );
            // The checkout's own branch first, then the one it last fetched from origin.
            let commit = [reference.to_string(), format!("origin/{reference}")]
                .iter()
                .find_map(|name| {
                    let name = format!("{name}^{{commit}}");
                    git_says(path, &["rev-parse", "--verify", "--quiet", &name]).ok()
                })
                .with_context(|| {
                    format!(
                        "{} has no branch, tag or commit `{reference}`",
                        path.display()
                    )
                })?;
            Ok((path.display().to_string(), commit))
        }
    }
}

fn git(cwd: &Path, args: &[&str]) -> Command {
    let mut command = Command::new("git");
    command.arg("-C").arg(cwd).args(args);
    command
}

/// What a git command prints, trimmed; its stderr when it fails.
fn git_says(cwd: &Path, args: &[&str]) -> Result<String> {
    let out = git(cwd, args).output().context("could not run git")?;
    if !out.status.success() {
        bail!(
            "git {} failed\n{}",
            args.join(" "),
            crate::setup::last_lines(&out.stderr, 8)
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Checks `wanted` of `repository` out in `src`, the tryout's own clone, and returns its commit.
/// The clone is kept between tryouts, so cargo rebuilds only what changed.
fn fetch(src: &Path, repository: &str, wanted: &str) -> Result<String> {
    if !src.join(".git").exists() {
        fs::create_dir_all(src).with_context(|| format!("creating {}", src.display()))?;
        git_says(src, &["init", "--quiet"])?;
    }
    git_says(
        src,
        &["fetch", "--quiet", "--depth", "1", repository, wanted],
    )?;
    git_says(
        src,
        &["checkout", "--quiet", "--force", "--detach", "FETCH_HEAD"],
    )?;
    git_says(src, &["rev-parse", "HEAD"])
}

fn build(src: &Path) -> Result<()> {
    let status = Command::new("cargo")
        .args(["build", "--release", "--locked", "-p", "koi", "-p", "yokai"])
        .current_dir(src)
        // Wherever the contributor's own builds go, this one stays in the tryout folder.
        .env("CARGO_TARGET_DIR", src.join("target"))
        .status()
        .context("could not run cargo")?;
    ensure!(
        status.success(),
        "the build failed ({status}); the tryout that was active, if any, is unchanged"
    );
    Ok(())
}

/// Copies the built binaries into `<tryout>/bin`, each one replaced in a single rename.
fn place(src: &Path, dir: &Path) -> Result<()> {
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).with_context(|| format!("creating {}", bin.display()))?;
    for program in PROGRAMS {
        let built = src.join("target/release").join(program);
        let staged = bin.join(format!(".{program}.new"));
        fs::copy(&built, &staged).with_context(|| format!("copying {}", built.display()))?;
        fs::rename(&staged, tryout::bin(dir, program))?;
    }
    Ok(())
}

/// Packs the checkout's skills as `<tryout>/koi-skills.tar.gz`, shaped like a release's archive,
/// for the tryout's `koi setup` (which the installed koi points at it). Every skill folder of the
/// checkout goes in: the ref may have skills this koi does not know.
fn pack_skills(src: &Path, dir: &Path) -> Result<()> {
    let archive = tryout::skills_archive(dir);
    let staged = dir.join(format!(".{}.new", koi_shared::SKILLS_ARCHIVE));
    let file =
        fs::File::create(&staged).with_context(|| format!("creating {}", staged.display()))?;
    let gz = flate2::write::GzEncoder::new(file, flate2::Compression::default());
    let mut tar = tar::Builder::new(gz);
    let skills = src.join("skills");
    let mut names: Vec<_> = fs::read_dir(&skills)
        .with_context(|| format!("reading {}", skills.display()))?
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().join("SKILL.md").is_file())
        .map(|entry| entry.file_name())
        .collect();
    names.sort();
    for name in names {
        tar.append_dir_all(&name, skills.join(&name))
            .with_context(|| format!("packing the {} skill", name.to_string_lossy()))?;
    }
    tar.into_inner()?.finish()?;
    fs::rename(&staged, &archive)?;
    Ok(())
}

/// Replaces every koi-installed skill copy with the checkout's, keeping the copy that was there
/// under `<tryout>/skills/` the first time. The record names each kept copy before its skill is
/// replaced, so an interrupted run can still be undone. Returns the replaced paths.
fn replace_skills(
    src: &Path,
    dir: &Path,
    homes: &Homes,
    tryout: &mut Tryout,
) -> Result<Vec<PathBuf>> {
    let mut replaced = Vec::new();
    for copy in skills::installed_copies(homes) {
        let from = src.join("skills").join(copy.skill.name);
        if !from.join("SKILL.md").is_file() {
            continue;
        }
        if !tryout.skills.iter().any(|s| s.path == copy.path) {
            let backup = format!("{}-{}", tryout.skills.len(), copy.skill.name);
            skills::install(&copy.path, &dir.join("skills"), &backup)?;
            tryout.skills.push(ReplacedSkill {
                path: copy.path.clone(),
                backup,
            });
            tryout.save(dir)?;
        }
        let parent = copy.path.parent().context("skill folder has no parent")?;
        replaced.push(skills::install(&from, parent, copy.skill.name)?);
    }
    Ok(replaced)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git_in(dir: &Path, args: &[&str]) -> String {
        let out = git(dir, args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// A repository shaped like koi's, with one commit on `main` and one more on `topic`.
    fn checkout(root: &Path) -> PathBuf {
        let repo = root.join("koi");
        for program in PROGRAMS {
            let krate = repo.join("crates").join(program);
            fs::create_dir_all(&krate).unwrap();
            fs::write(krate.join("Cargo.toml"), "").unwrap();
        }
        git_in(&repo, &["init", "--quiet", "--initial-branch", "main"]);
        let commit = |message: &str| {
            git_in(&repo, &["add", "--all"]);
            git_in(
                &repo,
                &[
                    "-c",
                    "user.name=t",
                    "-c",
                    "user.email=t@example.test",
                    "commit",
                    "--quiet",
                    "--message",
                    message,
                ],
            );
        };
        commit("one");
        git_in(&repo, &["checkout", "--quiet", "-b", "topic"]);
        fs::write(repo.join("topic.txt"), "topic").unwrap();
        commit("two");
        git_in(&repo, &["checkout", "--quiet", "main"]);
        repo
    }

    #[test]
    fn a_ref_comes_from_the_checkout_you_are_in_and_a_pull_request_from_github() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = checkout(tmp.path()).canonicalize().unwrap();
        let inside = repo.join("crates/koi");
        assert_eq!(
            Source::pick(None, &inside),
            Source::Checkout(repo.clone()),
            "a koi checkout is found from any folder in it"
        );
        assert_eq!(
            Source::pick(None, tmp.path()),
            Source::Remote(github()),
            "outside a koi checkout the ref comes from GitHub"
        );
        assert_eq!(
            Source::pick(Some("git@github.com:me/koi.git"), &inside),
            Source::Remote("git@github.com:me/koi.git".into())
        );

        let source = Source::Checkout(repo.clone());
        let topic = git_in(&repo, &["rev-parse", "topic"]);
        assert_eq!(
            fetch_target(&source, "topic").unwrap(),
            (repo.display().to_string(), topic.clone()),
            "a branch that was never pushed is built from the checkout"
        );
        let err = fetch_target(&source, "nowhere").unwrap_err().to_string();
        assert!(err.contains("no branch, tag or commit `nowhere`"), "{err}");

        for number in ["164", "#164"] {
            assert_eq!(
                fetch_target(&source, number).unwrap(),
                (github(), "pull/164/head".to_string())
            );
        }
        assert_eq!(pull_request("7dc0948"), None, "a commit is not a number");
        assert_eq!(pull_request("1234567"), None, "nor is a long run of digits");
        assert!(fetch_target(&source, "--upload-pack=x").is_err());

        // The tryout's own clone ends up on that commit, and moves when asked for another.
        let src = tmp.path().join("tryout/src");
        assert_eq!(
            fetch(&src, &repo.display().to_string(), &topic).unwrap(),
            topic
        );
        assert!(src.join("topic.txt").is_file());
        let main = git_in(&repo, &["rev-parse", "main"]);
        assert_eq!(
            fetch(&src, &repo.display().to_string(), &main).unwrap(),
            main
        );
        assert!(!src.join("topic.txt").exists());
    }

    fn skill(dir: &Path, body: &str) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("SKILL.md"), body).unwrap();
    }

    /// A skill of the checkout, at the version this koi accepts from an archive.
    const SKILL: &str = concat!(
        "---\nversion: \"",
        env!("CARGO_PKG_VERSION"),
        "\"\n---\nfrom the branch\n"
    );

    fn tryout_of(reference: &str) -> Tryout {
        Tryout {
            reference: reference.into(),
            commit: "0123456789abcdef".into(),
            source: "/work/koi".into(),
            version: VERSION.into(),
            skills: Vec::new(),
        }
    }

    #[test]
    fn a_tryout_replaces_installed_skills_and_off_puts_them_back() {
        let tmp = tempfile::tempdir().unwrap();
        let homes = Homes::at(&tmp.path().join("home"));
        let dir = tmp.path().join("tryout");
        let src = dir.join("src");
        let installed = homes.home.join(".claude/skills/junji");
        skill(&installed, "released");
        fs::write(installed.join("only-in-release.md"), "").unwrap();
        for known in koi_shared::agents::ALL {
            skill(&src.join("skills").join(known.name), SKILL);
        }
        skill(&src.join("skills/only-on-the-branch"), SKILL);
        for program in PROGRAMS {
            let built = src.join("target/release").join(program);
            fs::create_dir_all(built.parent().unwrap()).unwrap();
            fs::write(built, program).unwrap();
        }

        place(&src, &dir).unwrap();
        pack_skills(&src, &dir).unwrap();
        let packed = skills::unpack(tryout::skills_archive(&dir).to_str().unwrap()).unwrap();
        assert_eq!(
            fs::read_to_string(packed.path(&koi_shared::agents::JUNJI).join("SKILL.md")).unwrap(),
            SKILL,
            "the tryout's setup copies the ref's skills, not a release's"
        );
        let mut first = tryout_of("one");
        first.save(&dir).unwrap();
        let replaced = replace_skills(&src, &dir, &homes, &mut first).unwrap();
        assert_eq!(replaced, vec![installed.clone()]);
        assert_eq!(
            fs::read_to_string(installed.join("SKILL.md")).unwrap(),
            SKILL
        );
        assert!(
            !homes.home.join(".claude/skills/yokai").exists(),
            "a skill that was not installed is not added"
        );

        // A second tryout over the first keeps the release's copy as the one to restore.
        skill(&src.join("skills/junji"), "from another branch");
        let mut second = tryout_of("two");
        second.skills = Tryout::load(&dir).unwrap().skills;
        replace_skills(&src, &dir, &homes, &mut second).unwrap();
        second.save(&dir).unwrap();
        assert_eq!(second.skills.len(), 1);

        off(&dir, &homes, false).unwrap();
        assert_eq!(
            fs::read_to_string(installed.join("SKILL.md")).unwrap(),
            "released"
        );
        assert!(installed.join("only-in-release.md").is_file());
        assert_eq!(Tryout::load(&dir), None);
        assert!(!dir.join("bin").exists() && !dir.join("skills").exists());
        assert!(!tryout::skills_archive(&dir).exists());
        assert!(src.is_dir(), "the build cache is kept");

        off(&dir, &homes, true).unwrap();
        assert!(!src.exists(), "--purge deletes it");
    }
}
