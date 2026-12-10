//! A tryout: koi and yokai built from a git ref, run in place of the installed release until
//! `koi try --off` (framework ADR-0021).
//!
//! `koi try <ref>` builds the binaries into the tryout folder and records the tryout there. The
//! installed koi and yokai stay where they are: each one, when it starts, finds the record and
//! runs the tryout's binary instead. Ending a tryout is deleting the record, so no build, however
//! broken, can keep the installed release from coming back.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Names another tryout folder (tests).
pub const DIR_ENV: &str = "KOI_TRYOUT_DIR";
const RECORD: &str = "tryout.json";

/// The tryout folder: `$KOI_TRYOUT_DIR`, else `$XDG_DATA_HOME/koi/tryout`, else
/// `~/.local/share/koi/tryout`. It holds the record, `bin/`, the ref's skills as an archive, the
/// replaced skills (`skills/`) and the checkout with its build cache (`src/`).
pub fn dir() -> Option<PathBuf> {
    let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty());
    if let Some(dir) = var(DIR_ENV) {
        return Some(PathBuf::from(dir));
    }
    if let Some(dir) = var("XDG_DATA_HOME") {
        return Some(PathBuf::from(dir).join("koi/tryout"));
    }
    Some(PathBuf::from(var("HOME")?).join(".local/share/koi/tryout"))
}

/// Where the tryout's build of `program` is.
pub fn bin(dir: &Path, program: &str) -> PathBuf {
    dir.join("bin").join(program)
}

/// The tried ref's skills, packed like a release's skills archive. A tryout's `koi setup` copies
/// from it: the release of the same version has the skills of another commit, or does not exist.
pub fn skills_archive(dir: &Path) -> PathBuf {
    dir.join(crate::SKILLS_ARCHIVE)
}

/// A skill copy the tryout replaced, and the folder under `<tryout>/skills/` that keeps the
/// copy that was there.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ReplacedSkill {
    pub path: PathBuf,
    pub backup: String,
}

/// The active tryout, as `<tryout>/tryout.json` records it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Tryout {
    /// What was asked for: a branch, a tag, a commit or a pull request number.
    pub reference: String,
    /// The commit that was built.
    pub commit: String,
    /// The repository it was fetched from, a path or URL.
    pub source: String,
    /// The version the built koi reports.
    pub version: String,
    #[serde(default)]
    pub skills: Vec<ReplacedSkill>,
}

impl Tryout {
    pub fn load(dir: &Path) -> Option<Self> {
        serde_json::from_slice(&std::fs::read(dir.join(RECORD)).ok()?).ok()
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let staged = dir.join(format!(".{RECORD}.new"));
        std::fs::write(&staged, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(staged, dir.join(RECORD))
    }

    /// Ends the tryout: with no record, the installed binaries run themselves again.
    pub fn clear(dir: &Path) -> std::io::Result<()> {
        match std::fs::remove_file(dir.join(RECORD)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// The commit, shortened.
    pub fn short(&self) -> &str {
        self.commit.get(..9).unwrap_or(&self.commit)
    }

    /// `<ref> @ <commit>`.
    pub fn label(&self) -> String {
        format!("{} @ {}", self.reference, self.short())
    }
}

/// Whether `exe` is a binary in the tryout folder `dir`.
fn inside(dir: &Path, exe: &Path) -> bool {
    let real = |p: &Path| p.canonicalize().ok();
    match (real(&dir.join("bin")), exe.parent().and_then(real)) {
        (Some(bin), Some(parent)) => bin == parent,
        _ => false,
    }
}

/// The tryout this process is a build of, if it runs from the tryout folder.
pub fn running() -> Option<Tryout> {
    let dir = dir()?;
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    inside(&dir, &exe).then(|| Tryout::load(&dir)).flatten()
}

/// The tryout's build of `program`, when a tryout is active and `exe` is not already it.
fn target(dir: &Path, program: &str, exe: Option<&Path>) -> Option<(Tryout, PathBuf)> {
    let tryout = Tryout::load(dir)?;
    let bin = bin(dir, program);
    if !bin.is_file() || exe.is_some_and(|exe| inside(dir, exe)) {
        return None;
    }
    Some((tryout, bin))
}

/// While a tryout is active, becomes its build of `program` with this process's arguments, and
/// does not return. Returns when no tryout is active, when this process already is the tryout,
/// or when the tryout's binary cannot start (said on stderr; the installed binary carries on).
/// `notice` says on stderr which build is about to run.
pub fn redirect(program: &str, notice: bool) {
    let Some(dir) = dir() else { return };
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.canonicalize().ok());
    let Some((tryout, bin)) = target(&dir, program, exe.as_deref()) else {
        return;
    };
    if notice {
        eprintln!(
            "· tryout {}: `koi try --off` returns to the installed release",
            tryout.label()
        );
    }
    let error = become_command(command(&dir, &bin, std::env::args_os().skip(1)));
    eprintln!(
        "⚠ the tryout's {program} did not start ({error}); running the installed {program}. \
         `koi try --off` ends the tryout."
    );
}

/// The tryout's `bin` with `args`. Its skills archive is named in the environment, which every
/// koi reads, so the setup of a build older than this one also installs the ref's skills. An
/// archive the user named stays.
fn command(dir: &Path, bin: &Path, args: impl Iterator<Item = std::ffi::OsString>) -> Command {
    let mut command = Command::new(bin);
    command.args(args);
    let archive = skills_archive(dir);
    let named = std::env::var_os(crate::SKILLS_ARCHIVE_ENV).is_some_and(|v| !v.is_empty());
    if !named && archive.is_file() {
        command.env(crate::SKILLS_ARCHIVE_ENV, archive);
    }
    command
}

#[cfg(unix)]
fn become_command(mut command: Command) -> std::io::Error {
    use std::os::unix::process::CommandExt;
    command.exec()
}

#[cfg(not(unix))]
fn become_command(mut command: Command) -> std::io::Error {
    match command.status() {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(error) => error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tryout() -> Tryout {
        Tryout {
            reference: "my-branch".into(),
            commit: "0123456789abcdef0123456789abcdef01234567".into(),
            source: "/work/koi".into(),
            version: "1.0.0".into(),
            skills: vec![ReplacedSkill {
                path: "/home/me/.claude/skills/junji".into(),
                backup: "0-junji".into(),
            }],
        }
    }

    #[test]
    fn the_record_is_what_makes_a_tryout_active() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("tryout");
        assert_eq!(Tryout::load(&dir), None);
        tryout().save(&dir).unwrap();
        assert_eq!(Tryout::load(&dir), Some(tryout()));
        assert_eq!(tryout().label(), "my-branch @ 012345678");
        Tryout::clear(&dir).unwrap();
        assert_eq!(Tryout::load(&dir), None);
        Tryout::clear(&dir).unwrap();
    }

    #[test]
    fn only_an_installed_binary_is_redirected_and_only_to_a_built_one() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("tryout");
        let installed = tmp.path().join("installed/koi");
        std::fs::create_dir_all(installed.parent().unwrap()).unwrap();
        std::fs::write(&installed, "").unwrap();

        // No record: nothing to run instead.
        assert!(target(&dir, "koi", Some(&installed)).is_none());

        // A record without the binary (a build that was never placed) redirects nothing.
        tryout().save(&dir).unwrap();
        assert!(target(&dir, "koi", Some(&installed)).is_none());

        std::fs::create_dir_all(dir.join("bin")).unwrap();
        std::fs::write(bin(&dir, "koi"), "").unwrap();
        let (found, to) = target(&dir, "koi", Some(&installed)).unwrap();
        assert_eq!((found, to), (tryout(), bin(&dir, "koi")));
        assert!(target(&dir, "yokai", Some(&installed)).is_none());

        // The tryout's own binary is never sent to itself.
        assert!(target(&dir, "koi", Some(&bin(&dir, "koi"))).is_none());

        // The redirected koi is told where the ref's skills are, once they are packed.
        let archive_of = |command: &Command| {
            command
                .get_envs()
                .find(|(name, _)| *name == crate::SKILLS_ARCHIVE_ENV)
                .and_then(|(_, value)| value.map(PathBuf::from))
        };
        if std::env::var_os(crate::SKILLS_ARCHIVE_ENV).is_none() {
            let to = bin(&dir, "koi");
            let args = || vec!["setup".into()].into_iter();
            assert_eq!(archive_of(&command(&dir, &to, args())), None);
            std::fs::write(skills_archive(&dir), "").unwrap();
            assert_eq!(
                archive_of(&command(&dir, &to, args())),
                Some(skills_archive(&dir))
            );
        }
    }
}
