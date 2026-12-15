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

pub const ARCHIVE_ENV: &str = koi_shared::SKILLS_ARCHIVE_ENV;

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
    curl(url, dest, None)
}

/// Size and time limits for a download (`curl --max-filesize`, `--max-time`).
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_bytes: u64,
    pub max_secs: u64,
}

/// The one HTTP client koi uses for files: `curl`, HTTPS-only (also across redirects) for
/// `https://` URLs, failing on HTTP errors, optionally bounded in size and time.
pub fn curl(url: &str, dest: &Path, limits: Option<Limits>) -> Result<()> {
    let mut cmd = Command::new("curl");
    if url.starts_with("https://") {
        cmd.args(["--proto", "=https", "--proto-redir", "=https", "--tlsv1.2"]);
    }
    if let Some(l) = limits {
        cmd.args(["--connect-timeout", "20", "--max-time"])
            .arg(l.max_secs.to_string())
            .arg("--max-filesize")
            .arg(l.max_bytes.to_string());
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

/// Downloads a URL to a local file. Production uses curl; tests use a stub.
pub trait Fetch {
    fn fetch(&self, url: &str, dest: &Path) -> Result<()>;
}

/// The production fetcher: `curl`, HTTPS-only for `https://` URLs.
pub struct Curl;

impl Fetch for Curl {
    fn fetch(&self, url: &str, dest: &Path) -> Result<()> {
        download(url, dest)
    }
}

/// Lowercase hex sha256 of a file.
pub fn sha256_file(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    use std::io::Read;
    let mut file = fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Check `archive` against a `<hash>  <name>` checksum file (the format `sha256sum` and
/// `scripts/package-skills.sh` write). Fails closed on a malformed file or a mismatch.
fn verify(archive: &Path, checksum: &Path, location: &str) -> Result<()> {
    let text = fs::read_to_string(checksum)
        .with_context(|| format!("reading the checksum for {location}"))?;
    let expected = text
        .split_whitespace()
        .next()
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .with_context(|| format!("{location}.sha256 is not a sha256 checksum"))?
        .to_ascii_lowercase();
    let actual = sha256_file(archive)?;
    ensure!(
        actual == expected,
        "checksum mismatch for {location}: expected {expected}, got {actual}; nothing was installed"
    );
    Ok(())
}

/// Fetch (when remote), verify and unpack the skills archive; check it carries this version's
/// skills. A remote archive must come with `<url>.sha256`; a local one is checked against a
/// sibling `.sha256` file when there is one.
pub fn unpack(location: &str) -> Result<Unpacked> {
    unpack_with(location, &Curl)
}

pub fn unpack_with(location: &str, fetcher: &dyn Fetch) -> Result<Unpacked> {
    let staging = tempfile::tempdir()?;
    let archive = if is_url(location) {
        let file = staging.path().join(koi_shared::SKILLS_ARCHIVE);
        let checksum = staging
            .path()
            .join(format!("{}.sha256", koi_shared::SKILLS_ARCHIVE));
        fetcher.fetch(location, &file)?;
        fetcher
            .fetch(&format!("{location}.sha256"), &checksum)
            .with_context(|| {
                format!("{location}.sha256 is missing; refusing an unverified archive")
            })?;
        verify(&file, &checksum, location)?;
        file
    } else {
        let file = PathBuf::from(location);
        let checksum = PathBuf::from(format!("{location}.sha256"));
        if checksum.is_file() {
            verify(&file, &checksum, location)?;
        }
        file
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

/// Re-copy every koi-managed skill whose version differs from this koi, and add the entry
/// skill beside a koi-managed junji that has none: an install older than the entry skill gets
/// it on its next `koi update`. Returns the written paths.
pub fn sync(homes: &agents::Homes, location: &str) -> Result<Vec<PathBuf>> {
    let copies = installed_copies(homes);
    let mut wanted: Vec<(Skill, PathBuf)> = Vec::new();
    for copy in &copies {
        let dir = copy.path.parent().context("skill folder has no parent")?;
        if copy.version.as_deref() != Some(VERSION) {
            wanted.push((copy.skill, dir.to_path_buf()));
        }
        let entry = dir.join(agents::KOI.name);
        if copy.skill == agents::JUNJI && entry.symlink_metadata().is_err() {
            wanted.push((agents::KOI, dir.to_path_buf()));
        }
    }
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    let unpacked = unpack(location)?;
    wanted
        .iter()
        .map(|(skill, dir)| install(&unpacked.path(skill), dir, skill.name))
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

    /// Serves files from a map of URL to local path, like a release.
    struct Stub(std::collections::HashMap<String, PathBuf>);

    impl Fetch for Stub {
        fn fetch(&self, url: &str, dest: &Path) -> Result<()> {
            let src = self.0.get(url).with_context(|| format!("404 {url}"))?;
            fs::copy(src, dest)?;
            Ok(())
        }
    }

    const URL: &str = "https://example.test/v1/koi-skills.tar.gz";

    fn release(archive: &Path, checksum: Option<&str>) -> Stub {
        let mut files = std::collections::HashMap::new();
        files.insert(URL.to_string(), archive.to_path_buf());
        if let Some(text) = checksum {
            let sum = archive.with_file_name("served.sha256");
            fs::write(&sum, text).unwrap();
            files.insert(format!("{URL}.sha256"), sum);
        }
        Stub(files)
    }

    #[test]
    fn remote_archives_are_verified_before_unpacking() {
        let tmp = tempfile::tempdir().unwrap();
        let archive = archive(tmp.path());
        let good = format!("{}  koi-skills.tar.gz\n", sha256_file(&archive).unwrap());
        let unpacked = unpack_with(URL, &release(&archive, Some(&good))).unwrap();
        assert!(unpacked.path(&agents::JUNJI).join("SKILL.md").is_file());

        let bad = format!("{}  koi-skills.tar.gz\n", "0".repeat(64));
        let err = format!(
            "{:#}",
            unpack_with(URL, &release(&archive, Some(&bad)))
                .err()
                .unwrap()
        );
        assert!(err.contains("checksum mismatch"), "{err}");

        let err = format!(
            "{:#}",
            unpack_with(URL, &release(&archive, None)).err().unwrap()
        );
        assert!(err.contains("refusing an unverified archive"), "{err}");

        let err = format!(
            "{:#}",
            unpack_with(URL, &release(&archive, Some("not a hash")))
                .err()
                .unwrap()
        );
        assert!(err.contains("not a sha256 checksum"), "{err}");
    }

    #[test]
    fn local_archives_with_a_checksum_file_are_verified() {
        let tmp = tempfile::tempdir().unwrap();
        let archive = archive(tmp.path());
        let location = archive.to_str().unwrap().to_string();
        fs::write(
            format!("{location}.sha256"),
            format!("{}  x\n", "a".repeat(64)),
        )
        .unwrap();
        assert!(unpack(&location).is_err());
        fs::write(
            format!("{location}.sha256"),
            format!("{}  x\n", sha256_file(&archive).unwrap()),
        )
        .unwrap();
        unpack(&location).unwrap();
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
        // The stale junji is refreshed, and the entry skill it predates arrives beside it.
        let entry = home.join(".claude/skills/koi");
        assert_eq!(refreshed, vec![claude.clone(), entry.clone()]);
        assert_eq!(agents::skill_version(&entry).as_deref(), Some(VERSION));
        assert_eq!(agents::skill_version(&claude).as_deref(), Some(VERSION));
        assert!(sync(&homes, "/nonexistent.tar.gz").unwrap().is_empty());
    }
}
