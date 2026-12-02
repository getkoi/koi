//! Skills from the release's `koi-skills.tar.gz`, copied into agents' skill folders.
//!
//! The archive is published with the binaries of the same release, so the skills a koi installs
//! always match its version. `--skills-archive` (or `KOI_SKILLS_ARCHIVE`) points at a local
//! file or another URL, for offline installs and tests.

use crate::VERSION;
use anyhow::{bail, ensure, Context, Result};
use koi_shared::agents::{self, Skill};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const ARCHIVE_ENV: &str = "KOI_SKILLS_ARCHIVE";

/// Unpacked skills, removed when dropped.
pub struct Unpacked {
    dir: tempfile::TempDir,
}

impl Unpacked {
    /// The unpacked folder for `skill` (`<archive>/<name>/SKILL.md`).
    pub fn path(&self, skill: &Skill) -> PathBuf {
        self.dir.path().join(skill.name)
    }
}

/// Where the archive comes from: an explicit path or URL, else this version's release asset.
pub fn archive_location(explicit: Option<&str>) -> String {
    explicit
        .map(str::to_string)
        .or_else(|| std::env::var(ARCHIVE_ENV).ok().filter(|v| !v.is_empty()))
        .unwrap_or_else(|| koi_shared::release_asset_url(VERSION, koi_shared::SKILLS_ARCHIVE))
}

fn is_url(location: &str) -> bool {
    location.contains("://")
}

/// Download `url` to `dest` with curl (HTTPS only for release assets).
pub fn download(url: &str, dest: &Path) -> Result<()> {
    let mut cmd = Command::new("curl");
    if url.starts_with("https://") {
        cmd.args(["--proto", "=https", "--tlsv1.2"]);
    }
    let out = cmd
        .args(["-fsSL", "-o"])
        .arg(dest)
        .arg(url)
        .output()
        .context("could not run curl")?;
    if !out.status.success() {
        bail!(
            "downloading {url} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}

/// Fetch (when remote) and unpack the skills archive; check it carries this version's skills.
pub fn unpack(location: &str) -> Result<Unpacked> {
    let staging = tempfile::tempdir()?;
    let archive = if is_url(location) {
        let file = staging.path().join(koi_shared::SKILLS_ARCHIVE);
        download(location, &file)?;
        file
    } else {
        PathBuf::from(location)
    };
    let dir = tempfile::tempdir()?;
    let file =
        fs::File::open(&archive).with_context(|| format!("opening {}", archive.display()))?;
    tar::Archive::new(flate2::read::GzDecoder::new(file))
        .unpack(dir.path())
        .with_context(|| format!("unpacking {}", archive.display()))?;
    let unpacked = Unpacked { dir };
    for skill in agents::ALL {
        let path = unpacked.path(&skill);
        let version = agents::skill_version(&path)
            .with_context(|| format!("{location} has no {} skill", skill.name))?;
        ensure!(
            version == VERSION,
            "{location} carries {} {version}, but this koi is {VERSION}",
            skill.name
        );
    }
    Ok(unpacked)
}

/// Copy `source` to `<dir>/<name>`, replacing an existing copy or symlink only after the new
/// copy is complete.
pub fn install(source: &Path, dir: &Path, name: &str) -> Result<PathBuf> {
    fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let dest = dir.join(name);
    let pid = std::process::id();
    let staging = dir.join(format!(".{name}.koi-new-{pid}"));
    let old = dir.join(format!(".{name}.koi-old-{pid}"));
    let _ = fs::remove_dir_all(&staging);
    copy_dir(source, &staging).with_context(|| format!("copying into {}", staging.display()))?;
    match dest.symlink_metadata() {
        Ok(meta) if meta.file_type().is_symlink() || meta.is_file() => fs::remove_file(&dest)?,
        Ok(_) => fs::rename(&dest, &old)?,
        Err(_) => {}
    }
    fs::rename(&staging, &dest)?;
    let _ = fs::remove_dir_all(&old);
    Ok(dest)
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// A skill copy `koi update` may refresh: a real folder (not a symlink into a checkout or an
/// `npx skills` store) in an agent's koi install folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub agent: &'static str,
    pub skill: Skill,
    pub path: PathBuf,
    pub version: Option<String>,
}

/// Every koi-managed skill copy under the agents' install folders, deduplicated by path.
pub fn installed_copies(homes: &agents::Homes) -> Vec<Installed> {
    let mut found: Vec<Installed> = Vec::new();
    for agent in agents::AGENTS {
        for skill in agents::ALL {
            let path = agent.install_dir(homes).join(skill.name);
            let real_dir = path
                .symlink_metadata()
                .is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink());
            if real_dir && path.join("SKILL.md").is_file() && !found.iter().any(|f| f.path == path)
            {
                found.push(Installed {
                    agent: agent.id,
                    skill,
                    version: agents::skill_version(&path),
                    path,
                });
            }
        }
    }
    found
}

/// Re-copy every koi-managed skill whose version differs from this koi. Returns the refreshed
/// paths.
pub fn sync(homes: &agents::Homes, location: &str) -> Result<Vec<PathBuf>> {
    let stale: Vec<Installed> = installed_copies(homes)
        .into_iter()
        .filter(|i| i.version.as_deref() != Some(VERSION))
        .collect();
    if stale.is_empty() {
        return Ok(Vec::new());
    }
    let unpacked = unpack(location)?;
    stale
        .iter()
        .map(|i| {
            let dir = i.path.parent().context("skill folder has no parent")?;
            install(&unpacked.path(&i.skill), dir, i.skill.name)
        })
        .collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Build a skills archive like `scripts/package-skills.sh`, from this repository's skills.
    pub fn archive(dir: &Path) -> PathBuf {
        let path = dir.join("koi-skills.tar.gz");
        let file = fs::File::create(&path).unwrap();
        let gz = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
        let mut tar = tar::Builder::new(gz);
        let skills = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills");
        for skill in agents::ALL {
            tar.append_dir_all(skill.name, skills.join(skill.name))
                .unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap();
        path
    }

    #[test]
    fn installs_replace_old_copies_and_symlinks_atomically() {
        let tmp = tempfile::tempdir().unwrap();
        let unpacked = unpack(archive(tmp.path()).to_str().unwrap()).unwrap();
        let dir = tmp.path().join("skills");
        fs::create_dir_all(dir.join("junji")).unwrap();
        fs::write(dir.join("junji/SKILL.md"), "---\nversion: \"0.1.0\"\n---\n").unwrap();
        fs::write(dir.join("junji/stale.md"), "old").unwrap();
        let dest = install(&unpacked.path(&agents::JUNJI), &dir, "junji").unwrap();
        assert_eq!(agents::skill_version(&dest).as_deref(), Some(VERSION));
        assert!(!dest.join("stale.md").exists());
        assert!(dest.join("verbs/next.md").is_file());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&dest, dir.join("yokai")).unwrap();
            install(&unpacked.path(&agents::YOKAI_HELPER), &dir, "yokai").unwrap();
            assert!(!dir
                .join("yokai")
                .symlink_metadata()
                .unwrap()
                .file_type()
                .is_symlink());
            assert!(
                dest.join("verbs").is_dir(),
                "the symlink target is left alone"
            );
        }
        let names: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n.starts_with('.'))
            .collect();
        assert!(names.is_empty(), "no staging leftovers: {names:?}");
    }

    #[test]
    fn archives_of_another_version_are_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("koi-skills.tar.gz");
        let file = fs::File::create(&path).unwrap();
        let gz = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
        let mut tar = tar::Builder::new(gz);
        let src = tmp.path().join("src");
        for skill in agents::ALL {
            fs::create_dir_all(src.join(skill.name)).unwrap();
            fs::write(
                src.join(skill.name).join("SKILL.md"),
                "---\nversion: \"0.0.1\"\n---\n",
            )
            .unwrap();
            tar.append_dir_all(skill.name, src.join(skill.name))
                .unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap();
        let err = unpack(path.to_str().unwrap()).err().unwrap().to_string();
        assert!(err.contains("0.0.1"), "{err}");
    }

    #[test]
    fn sync_refreshes_only_stale_real_copies() {
        let tmp = tempfile::tempdir().unwrap();
        let archive = archive(tmp.path());
        let home = tmp.path().join("home");
        let homes = agents::Homes::at(&home);
        let claude = home.join(".claude/skills/junji");
        fs::create_dir_all(&claude).unwrap();
        fs::write(claude.join("SKILL.md"), "---\nversion: \"0.1.0\"\n---\n").unwrap();
        let refreshed = sync(&homes, archive.to_str().unwrap()).unwrap();
        assert_eq!(refreshed, vec![claude.clone()]);
        assert_eq!(agents::skill_version(&claude).as_deref(), Some(VERSION));
        assert!(sync(&homes, "/nonexistent.tar.gz").unwrap().is_empty());
    }
}
